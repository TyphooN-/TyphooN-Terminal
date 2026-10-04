//! Explicit Vulkan proofs for the wgpu 30 readback contract.
//! Run these with `cargo test -p typhoon-native readback_tests -- --ignored`.

use super::{bytemuck_cast_slice, read_mapped_f32, wgpu};

fn device() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("readback proof requires a Vulkan adapter");
    pollster::block_on(adapter.request_device(&Default::default()))
        .expect("readback proof requires a Vulkan device")
}

fn buffer(device: &wgpu::Device, mapped: bool) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback-contract-test"),
        size: 16,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: mapped,
    })
}

#[test]
#[ignore = "requires a Vulkan adapter; run explicitly during GPU dependency upgrades"]
fn mapped_readback_copies_values_and_releases_mapping() {
    let (device, queue) = device();
    let buffer = buffer(&device, true);
    let expected = [1.0_f32, -2.5, 0.0, 42.0];
    {
        let mut view = buffer
            .slice(..)
            .get_mapped_range_mut()
            .expect("mapped range");
        view.copy_from_slice(bytemuck_cast_slice(&expected));
    }
    assert_eq!(
        read_mapped_f32(&buffer, buffer.slice(..)),
        Some(expected.to_vec())
    );
    assert!(
        buffer.slice(..).get_mapped_range().is_err(),
        "mapping must be released"
    );

    // Prove the staging buffer remains reusable after the helper unmapped it.
    // Populate it via the GPU queue, as a real readback copy would, rather than
    // assuming mapped-at-creation host writes persist across a GPU remapping.
    queue.write_buffer(&buffer, 0, bytemuck_cast_slice(&expected));
    queue.submit([]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            tx.send(result).expect("mapping receiver");
        });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .expect("poll mapping");
    rx.recv()
        .expect("mapping callback")
        .expect("remapping succeeds");
    assert_eq!(
        read_mapped_f32(&buffer, buffer.slice(..)),
        Some(expected.to_vec())
    );
}

#[test]
#[ignore = "requires a Vulkan adapter; run explicitly during GPU dependency upgrades"]
fn unavailable_readback_returns_none_without_panicking() {
    let (device, _) = device();
    let buffer = buffer(&device, true);
    // The helper owns an established mapping. A misaligned range exercises
    // the new fallible-view path without violating that ownership precondition.
    assert_eq!(read_mapped_f32(&buffer, buffer.slice(4..16)), None);
    assert!(buffer.slice(..).get_mapped_range().is_err());
}
