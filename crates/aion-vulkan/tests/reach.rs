use std::collections::BTreeSet;

const SITES: &[(&str, &str, &str)] = &[
    ("src/render/commands.rs", "Device::barrier", "wayland_scene"),
    (
        "src/render/commands.rs",
        "Device::command_buffer",
        "offscreen_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::commands",
        "wayland_scene",
    ),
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
        "Device::release#1",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::release#2",
        "wayland_scene",
    ),
    (
        "src/render/commands.rs",
        "Device::timestamps",
        "wayland_scene",
    ),
    ("src/render/commands.rs", "Device::timing", "wayland_scene"),
    ("src/render/device.rs", "Device::fence", "wayland_scene"),
    ("src/render/device.rs", "Device::idle", "wayland_scene"),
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
    ("src/render/device.rs", "Device::reset", "wayland_scene"),
    ("src/render/device.rs", "Device::semaphore", "wayland_scene"),
    ("src/render/device.rs", "Device::wait", "wayland_scene"),
    ("src/render/device.rs", "adapter#1", "wayland_scene"),
    ("src/render/device.rs", "adapter#2", "wayland_scene"),
    ("src/render/device.rs", "adapter#3", "wayland_scene"),
    ("src/render/device.rs", "adapter#4", "wayland_scene"),
    ("src/render/device.rs", "adapter#5", "wayland_scene"),
    ("src/render/device.rs", "adapter#6", "wayland_scene"),
    ("src/render/device.rs", "adapter#7", "wayland_scene"),
    (
        "src/render/offscreen.rs",
        "Offscreen::record",
        "offscreen_scene",
    ),
    (
        "src/render/pipeline.rs",
        "Device::graphics",
        "offscreen_scene",
    ),
    (
        "src/render/pipeline.rs",
        "Device::layout",
        "offscreen_scene",
    ),
    (
        "src/render/pipeline.rs",
        "Device::module",
        "offscreen_scene",
    ),
    (
        "src/render/resources.rs",
        "Buffer::mapped",
        "offscreen_scene",
    ),
    (
        "src/render/resources.rs",
        "Buffer::write_at",
        "offscreen_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::image#1",
        "offscreen_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::image#2",
        "offscreen_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::image#3",
        "offscreen_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::mapped_buffer#1",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::mapped_buffer#2",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::mapped_buffer#3",
        "wayland_scene",
    ),
    (
        "src/render/resources.rs",
        "Device::mapped_buffer#4",
        "wayland_scene",
    ),
    ("src/render/resources.rs", "Device::memory", "wayland_scene"),
    ("src/render/resources.rs", "Device::view", "wayland_scene"),
    ("src/render/scene.rs", "Device::begin#1", "offscreen_scene"),
    ("src/render/scene.rs", "Device::begin#2", "offscreen_scene"),
    (
        "src/render/scene.rs",
        "Device::bind_image",
        "offscreen_scene",
    ),
    (
        "src/render/scene.rs",
        "Device::bind_pose",
        "offscreen_scene",
    ),
    (
        "src/render/scene.rs",
        "Device::descriptors#1",
        "offscreen_scene",
    ),
    (
        "src/render/scene.rs",
        "Device::descriptors#2",
        "offscreen_scene",
    ),
    ("src/render/scene.rs", "Device::run#1", "offscreen_scene"),
    ("src/render/scene.rs", "Device::run#2", "offscreen_scene"),
    (
        "src/render/scene.rs",
        "Device::set_layout",
        "offscreen_scene",
    ),
    ("src/render/scene.rs", "Scene::pass#1", "offscreen_scene"),
    ("src/render/scene.rs", "Scene::pass#2", "offscreen_scene"),
    ("src/render/scene.rs", "Scene::pass#3", "offscreen_scene"),
    ("src/render/scene.rs", "Scene::pass#4", "offscreen_scene"),
    ("src/render/scene.rs", "Scene::pass#5", "offscreen_scene"),
    ("src/render/scene.rs", "Scene::sprites#1", "offscreen_scene"),
    ("src/render/scene.rs", "Scene::sprites#2", "offscreen_scene"),
    (
        "src/render/scene/texture.rs",
        "Device::sampler",
        "offscreen_scene",
    ),
    (
        "src/render/scene/texture.rs",
        "Device::textures#1",
        "offscreen_scene",
    ),
    (
        "src/render/scene/texture.rs",
        "Device::textures#2",
        "offscreen_scene",
    ),
    ("src/render/stage.rs", "Stage::show", "scene_window"),
    ("src/render/swap.rs", "Chain::acquire", "wayland_scene"),
    ("src/render/swap.rs", "Chain::present", "wayland_scene"),
    ("src/render/swap.rs", "Chain::submit", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#1", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#2", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#3", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#4", "wayland_scene"),
    ("src/render/swap.rs", "Device::swap#5", "wayland_scene"),
];

#[test]
fn each_site_runs_in_a_gpu_scene() {
    let mut mapped = BTreeSet::new();
    for &(file, key, test) in SITES {
        assert!(mapped.insert((file, key)));
        let source = match test {
            "wayland_scene" => include_str!("wsi.rs"),
            "offscreen_scene" => include_str!("offscreen.rs"),
            "scene_window" => include_str!("wsi.rs"),
            _ => panic!("{test} is not a GPU scene test"),
        };
        assert!(source.contains(&format!("fn {test}()")));
        assert!(file.starts_with("src/render"));
    }
    assert!(!mapped.is_empty());
}
