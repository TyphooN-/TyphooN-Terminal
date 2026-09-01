use eframe::wgpu;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GpuAdapterId {
    pub(crate) index: usize,
    pub(crate) backend: String,
    pub(crate) vendor: u32,
    pub(crate) device: u32,
    pub(crate) name: String,
}

impl GpuAdapterId {
    fn from_adapter(index: usize, adapter: &wgpu::Adapter) -> Self {
        let info = adapter.get_info();
        Self {
            index,
            backend: format!("{:?}", info.backend),
            vendor: info.vendor,
            device: info.device,
            name: info.name,
        }
    }

    fn same_hardware(&self, other: &Self) -> bool {
        self.backend == other.backend
            && self.vendor == other.vendor
            && self.device == other.device
            && self.name == other.name
    }

    pub(crate) fn label(&self) -> String {
        format!("GPU {} — {} ({})", self.index, self.name, self.backend)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GpuPreferences {
    #[serde(default)]
    pub(crate) primary: Option<GpuAdapterId>,
    #[serde(default)]
    pub(crate) backtest: Vec<GpuAdapterId>,
}

pub(crate) fn preferences_path() -> PathBuf {
    crate::dirs_home().join("gpu_preferences.json")
}

pub(crate) fn load() -> GpuPreferences {
    load_from(&preferences_path()).unwrap_or_default()
}

fn load_from(path: &Path) -> Option<GpuPreferences> {
    let data = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&data).ok()
}

pub(crate) fn save(preferences: &GpuPreferences) -> Result<(), String> {
    save_to(&preferences_path(), preferences)
}

fn save_to(path: &Path, preferences: &GpuPreferences) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_vec_pretty(preferences).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if let Err(first_error) = std::fs::rename(&tmp, path) {
        // Windows cannot atomically replace an existing destination. Preserve
        // the temp file until the old preference has been removed, then retry.
        if !path.exists() {
            return Err(first_error.to_string());
        }
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(crate) fn enumerate(adapters: &[wgpu::Adapter]) -> Vec<GpuAdapterId> {
    adapters
        .iter()
        .enumerate()
        .map(|(index, adapter)| GpuAdapterId::from_adapter(index, adapter))
        .collect()
}

fn resolve_index(preferred: &GpuAdapterId, available: &[GpuAdapterId]) -> Option<usize> {
    if available
        .get(preferred.index)
        .is_some_and(|candidate| candidate.same_hardware(preferred))
    {
        return Some(preferred.index);
    }

    let mut matches = available
        .iter()
        .enumerate()
        .filter(|(_, candidate)| candidate.same_hardware(preferred));
    let first = matches.next()?.0;
    matches.next().is_none().then_some(first)
}

pub(crate) fn resolved_ids(
    preferences: &GpuPreferences,
    available: &[GpuAdapterId],
) -> (GpuAdapterId, Vec<GpuAdapterId>, bool) {
    let primary_index = preferences
        .primary
        .as_ref()
        .and_then(|preferred| resolve_index(preferred, available))
        .unwrap_or(0);
    let primary = available[primary_index].clone();
    let primary_fell_back = preferences
        .primary
        .as_ref()
        .is_some_and(|preferred| resolve_index(preferred, available).is_none());

    let mut backtest = Vec::new();
    for preferred in &preferences.backtest {
        if let Some(index) = resolve_index(preferred, available) {
            if !backtest.iter().any(|id: &GpuAdapterId| id.index == index) {
                backtest.push(available[index].clone());
            }
        }
    }
    if backtest.is_empty() {
        backtest.push(primary.clone());
    }
    backtest.sort_by_key(|id| id.index);
    (primary, backtest, primary_fell_back)
}

pub(crate) fn select_native_adapter(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
    preferences: &GpuPreferences,
) -> Result<wgpu::Adapter, String> {
    let available = enumerate(adapters);
    if available.is_empty() {
        return Err("no GPU adapters were found".to_string());
    }

    let preferred_index = preferences
        .primary
        .as_ref()
        .and_then(|preferred| resolve_index(preferred, &available));
    let suitable = |index: usize| {
        adapters.get(index).is_some_and(|adapter| {
            adapter.get_info().device_type != wgpu::DeviceType::Cpu
                && surface.is_none_or(|surface| adapter.is_surface_supported(surface))
        })
    };

    if let Some(index) = preferred_index {
        if suitable(index) {
            return Ok(adapters[index].clone());
        }
        return Err(format!(
            "selected {} cannot present to this display",
            available[index].label()
        ));
    }

    adapters
        .iter()
        .enumerate()
        .find(|(index, _)| suitable(*index))
        .map(|(_, adapter)| adapter.clone())
        .ok_or_else(|| "no hardware GPU adapter can present to this display".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(index: usize, name: &str, device: u32) -> GpuAdapterId {
        GpuAdapterId {
            index,
            backend: "Vulkan".into(),
            vendor: 0x1002,
            device,
            name: name.into(),
        }
    }

    #[test]
    fn identical_adapters_remain_distinct_by_index() {
        let available = vec![id(0, "RX 6900 XT", 1), id(1, "RX 6900 XT", 1)];
        let preferences = GpuPreferences {
            primary: Some(available[1].clone()),
            backtest: available.clone(),
        };
        let (primary, backtest, fell_back) = resolved_ids(&preferences, &available);
        assert_eq!(primary.index, 1);
        assert_eq!(
            backtest.iter().map(|id| id.index).collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert!(!fell_back);
    }

    #[test]
    fn missing_selection_falls_back_to_gpu_zero_and_primary_backtesting() {
        let available = vec![id(0, "GPU A", 1), id(1, "GPU B", 2)];
        let preferences = GpuPreferences {
            primary: Some(id(2, "Removed GPU", 3)),
            backtest: vec![id(2, "Removed GPU", 3)],
        };
        let (primary, backtest, fell_back) = resolved_ids(&preferences, &available);
        assert_eq!(primary.index, 0);
        assert_eq!(backtest, vec![available[0].clone()]);
        assert!(fell_back);
    }

    #[test]
    fn preferences_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "typhoon-gpu-preferences-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        let path = dir.join("gpu.json");
        let preferences = GpuPreferences {
            primary: Some(id(1, "GPU B", 2)),
            backtest: vec![id(0, "GPU A", 1), id(1, "GPU B", 2)],
        };
        save_to(&path, &preferences).unwrap();
        assert_eq!(load_from(&path), Some(preferences));
        let replacement = GpuPreferences {
            primary: Some(id(0, "GPU A", 1)),
            backtest: vec![id(0, "GPU A", 1)],
        };
        save_to(&path, &replacement).unwrap();
        assert_eq!(load_from(&path), Some(replacement));
        let _ = std::fs::remove_dir_all(dir);
    }
}
