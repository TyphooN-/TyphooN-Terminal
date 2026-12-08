use super::*;
use typhoon_engine::core::datetime::TimestampExt;

#[test]
fn merge_reload_anchor_cannot_rescale_a_regular_bar_from_overnight() {
    use typhoon_engine::core::datetime::parse_rfc3339;

    let at = |utc| parse_rfc3339(utc).unwrap();
    let mut chart = ChartState::new("AAPL", Timeframe::D1);
    chart.primary_source = "merged";
    chart.bars.push(Bar {
        ts_ms: at("2026-12-07T05:00:00Z").unix_millis(),
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.0,
        volume: 1.0,
    });
    let event = at("2026-12-08T02:15:00Z");
    assert!(!chart.apply_equity_live_quote_update(199.0, 201.0, 1.0, 1.0, event, event));
    assert_eq!(chart.fresh_live_quote_mid_at(event), Some(200.0));
    let mut log = VecDeque::new();
    chart_apply_live_tick_anchor_at(&mut chart, &mut log, event);
    assert_eq!(chart.bars[0].close, 100.0);
    assert!(log.is_empty());

    chart.timeframe = Timeframe::H1;
    chart.bars[0].ts_ms = at("2026-12-08T02:00:00Z").unix_millis();
    chart_apply_live_tick_anchor_at(&mut chart, &mut log, event);
    assert_eq!(chart.bars[0].close, 200.0);
    assert_eq!(log.len(), 1);
}

/// Run `passes` background loads of `symbol` [MN1] the way the MTF Grid fill does
/// (a fresh temp chart and a throwaway log per pass) and return the last pass's bar
/// count plus how many "No chart data found" warnings the passes built. Each
/// `LogEntry` is mirrored to tracing when it is built, so this counts the WARN lines
/// that repeated once per second while the grid was visible.
fn background_monthly_passes(cache: &SqliteCache, symbol: &str, passes: usize) -> (usize, usize) {
    let dsm = typhoon_engine::core::data_source::DataSourceManager::default();
    let key_suffix = format!(":{symbol}:1Month'");
    let mut bars = 0;
    let mut warnings = 0;
    for _ in 0..passes {
        let mut temp = ChartState::new(symbol, Timeframe::MN1);
        let mut log = VecDeque::new();
        temp.load(cache, &mut log, None, &dsm);
        bars = temp.bars.len();
        warnings += log
            .iter()
            .filter(|entry| {
                entry.msg.starts_with("No chart data found for key '")
                    && entry.msg.ends_with(&key_suffix)
            })
            .count();
    }
    (bars, warnings)
}

#[test]
fn missing_chart_data_warns_once_per_cell_until_key_changes_or_bars_load() {
    let mut warnings = MissingChartDataWarnings::new();
    let key = "kraken-equities:CC:1Month";
    assert!(warnings.should_warn("CC", "1Month", key));
    // The MTF Grid fill retries the empty cell every second while visible.
    for _ in 0..60 {
        assert!(!warnings.should_warn("CC", "1Month", key));
    }
    // Other cells still warn, and so does a changed key for the same cell.
    assert!(warnings.should_warn("CC", "1Week", "kraken-equities:CC:1Week"));
    assert!(warnings.should_warn("CC", "1Month", "alpaca:CC:1Month"));
    assert!(!warnings.should_warn("CC", "1Month", "alpaca:CC:1Month"));
    // Once the cell has loaded bars, its next miss is reported again.
    warnings.loaded("CC", "1Month");
    assert!(warnings.should_warn("CC", "1Month", "alpaca:CC:1Month"));
    assert!(!warnings.should_warn("CC", "1Week", "kraken-equities:CC:1Week"));
}

#[test]
fn missing_chart_data_warnings_stay_bounded() {
    let mut warnings = MissingChartDataWarnings::new();
    for i in 0..MISSING_CHART_DATA_WARNINGS_CAP * 3 {
        let symbol = format!("ZZ{i}");
        let key = format!("kraken-equities:{symbol}:1Month");
        assert!(warnings.should_warn(&symbol, "1Month", &key));
        assert!(warnings.0.len() <= MISSING_CHART_DATA_WARNINGS_CAP);
    }
}

#[test]
fn background_reloads_of_an_empty_cell_warn_once_until_it_loads_bars() {
    // Unique symbol: the reported-cell map is process-wide and tests run in parallel.
    const SYMBOL: &str = "ZZMISSMN";
    let temp_cache = |label: &str| {
        let path = std::env::temp_dir().join(format!(
            "typhoon-missing-chart-data-{label}-test-{}-{}.db",
            std::process::id(),
            ::time::OffsetDateTime::now_utc()
                .unix_nanos_i64()
                .unwrap_or_default()
        ));
        (SqliteCache::open(&path).unwrap(), path)
    };
    // Separate cache files per state: the merged-base memo is keyed by cache path.
    let (missing, missing_path) = temp_cache("missing");
    let (loaded, loaded_path) = temp_cache("loaded");
    // Equity monthly bars derive from daily rows (Kraken 1Month rows are rejected).
    loaded
        .put_bars(
            &format!("kraken-equities:{SYMBOL}:1Day"),
            r#"[
                {"timestamp":"2026-06-01T00:00:00+00:00","open":10.0,"high":12.0,"low":9.0,"close":11.0,"volume":100.0},
                {"timestamp":"2026-06-02T00:00:00+00:00","open":11.0,"high":12.5,"low":10.5,"close":12.0,"volume":100.0},
                {"timestamp":"2026-07-01T00:00:00+00:00","open":12.0,"high":13.0,"low":11.0,"close":12.5,"volume":100.0},
                {"timestamp":"2026-07-02T00:00:00+00:00","open":12.5,"high":13.5,"low":12.0,"close":13.0,"volume":100.0},
                {"timestamp":"2026-08-03T00:00:00+00:00","open":13.0,"high":14.0,"low":12.5,"close":13.5,"volume":100.0},
                {"timestamp":"2026-08-04T00:00:00+00:00","open":13.5,"high":14.5,"low":13.0,"close":14.0,"volume":100.0}
            ]"#,
        )
        .unwrap();

    // No monthly data (the `kraken-equities:CC:1Month` report): every pass retries the
    // cell, but only the first one warns.
    assert_eq!(background_monthly_passes(&missing, SYMBOL, 5), (0, 1));

    // Once the cell loads bars...
    let (bars, warnings) = background_monthly_passes(&loaded, SYMBOL, 1);
    assert!(
        bars > 0,
        "cell should load monthly bars derived from daily rows"
    );
    assert_eq!(warnings, 0);

    // ...a later miss is new again and warns once more.
    assert_eq!(background_monthly_passes(&missing, SYMBOL, 5), (0, 1));

    let _ = std::fs::remove_file(missing_path);
    let _ = std::fs::remove_file(loaded_path);
}
