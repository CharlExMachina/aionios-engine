use std::collections::BTreeSet;

const SITES: &[(&str, &str, &str)] = &[
    (
        "src/render/commands.rs",
        "Device::commands",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::timestamps",
        "wayland_scene",
    ),
    ("src/render/commands.rs", "Device::frame", "wayland_scene"),
    ("src/render/commands.rs", "Device::timing", "wayland_scene"),
    ("src/render/commands.rs", "Device::barrier", "wayland_scene"),
    (
        "src/render/commands.rs",
        "Device::record#1",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#2",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#3",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#4",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#5",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#6",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#7",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#8",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::record#9",
        "wayland_scene",
    ),
    ("src/render/device.rs", "adapter#1", "wayland_scene"),
    ("src/render/device.rs", "adapter#2", "wayland_scene"),
    ("src/render/device.rs", "adapter#3", "wayland_scene"),
    ("src/render/device.rs", "adapter#4", "wayland_scene"),
    ("src/render/device.rs", "adapter#5", "wayland_scene"),
    ("src/render/device.rs", "adapter#6", "wayland_scene"),
    ("src/render/device.rs", "adapter#7", "wayland_scene"),
    ("src/render/device.rs", "Device::open#1", "wayland_scene"),
    ("src/render/device.rs", "Device::open#2", "wayland_scene"),
    ("src/render/device.rs", "Device::open#3", "wayland_scene"),
    ("src/render/device.rs", "Device::open#4", "wayland_scene"),
    ("src/render/device.rs", "Device::open#5", "wayland_scene"),
    ("src/render/device.rs", "Device::open#6", "wayland_scene"),
    ("src/render/device.rs", "Device::open#7", "wayland_scene"),
    ("src/render/device.rs", "Device::open#8", "wayland_scene"),
    ("src/render/device.rs", "Device::open#9", "wayland_scene"),
    ("src/render/device.rs", "Device::open#10", "wayland_scene"),
    ("src/render/device.rs", "Device::open#11", "wayland_scene"),
    ("src/render/device.rs", "Device::own", "wayland_scene"),
    ("src/render/device.rs", "Device::wait", "wayland_scene"),
    ("src/render/device.rs", "Device::reset", "wayland_scene"),
    ("src/render/device.rs", "Device::idle", "wayland_scene"),
    ("src/render/device.rs", "Device::semaphore", "wayland_scene"),
    ("src/render/device.rs", "Device::fence", "wayland_scene"),
    (
        "src/render/pipeline.rs",
        "Device::pipeline#1",
        "wayland_scene",
    ),
    (
        "src/render/pipeline.rs",
        "Device::pipeline#2",
        "wayland_scene",
    ),
    (
        "src/render/pipeline.rs",
        "Device::pipeline#3",
        "wayland_scene",
    ),
    ("src/render/resources.rs", "Buffer::write", "wayland_scene"),
    ("src/render/resources.rs", "Buffer::rgba", "wayland_scene"),
    ("src/render/resources.rs", "Device::memory", "wayland_scene"),
    (
        "src/render/resources.rs",
        "Device::host_buffer#1",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::host_buffer#2",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::host_buffer#3",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::host_buffer#4",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::depth#1",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::depth#2",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::depth#3",
        "wayland_scene",
    ),
    ("src/render/resources.rs", "Device::view", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#1", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#2", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#3", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#4", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#5", "wayland_scene"),
    ("src/render.rs", "Renderer::acquire", "wayland_scene"),
    ("src/render.rs", "Renderer::submit#1", "wayland_scene"),
    ("src/render.rs", "Renderer::submit#2", "wayland_scene"),
];

#[test]
fn each_site_runs_in_the_wayland_scene() {
    let mut mapped = BTreeSet::new();
    for &(file, key, test) in SITES {
        assert!(mapped.insert((file, key)));
        assert!(include_str!("wsi.rs").contains(&format!("fn {test}()")));
        assert!(file.starts_with("src/render"));
    }
    assert!(!mapped.is_empty());
}
