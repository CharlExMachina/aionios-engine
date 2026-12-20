#![cfg(target_os = "linux")]

use aion_present::display::{Display, DrawOutcome, Pacing, Path, VSync};
use aion_present::verify::{self, Reference};
use aion_scene::{Assets, Batch, Frame, Hud, Mesh, Model, Sprite, Texture};
use aion_vulkan::{
    Error, Host, Instance, Lighting, Material, Offscreen, Readback, SceneResources, SceneWindow,
    Vertex,
};
use image::{ImageFormat, Rgba, RgbaImage};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::process::{Pid, PidfdFlags, pidfd_open};
use std::fs;
use std::io::Cursor;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

struct Weston {
    child: Child,
    runtime: PathBuf,
}

impl Drop for Weston {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.runtime);
    }
}

fn compositor(name: &str) -> Weston {
    let runtime = std::env::temp_dir().join(format!("aion-{name}-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let notify = runtime.join("ready");
    let ready = UnixDatagram::bind(&notify).unwrap();
    let child = Command::new("weston")
        .args([
            "--backend=headless-backend.so",
            "--idle-time=0",
            "--socket=aion-wsi",
            "--width=640",
            "--height=480",
            "--no-config",
            "--modules=systemd-notify.so",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("NOTIFY_SOCKET", notify)
        .env_remove("WAYLAND_SOCKET")
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let weston = Weston { child, runtime };
    let process = pidfd_open(Pid::from_child(&weston.child), PidfdFlags::empty()).unwrap();
    let mut fds = [
        PollFd::new(&ready, PollFlags::IN),
        PollFd::new(&process, PollFlags::IN),
    ];
    poll(&mut fds, None).unwrap();
    assert!(
        fds[0].revents().contains(PollFlags::IN),
        "Weston exited during startup"
    );
    let mut packet = [0; 1024];
    let n = ready.recv(&mut packet).unwrap();
    assert!(packet[..n].windows(7).any(|part| part == b"READY=1"));
    weston
}

const IDENTITY: [f32; 16] = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
const LIGHT: Lighting = Lighting {
    sun_direction: [0., 0., 1.],
    sun_color: [1., 0., 0.],
    sun_strength: 1.,
    ground: [0.; 3],
    sky: [0.; 3],
    ambient_strength: 0.,
    fog_color: [0.; 3],
    fog_density: 0.,
    fog_strength: 0.,
};
const SCENE: Material = Material {
    projection: IDENTITY,
    depth_offset: 0.,
    depth_scale: 1.,
    lit: true,
    atmosphere: false,
};
const TRIANGLE: Instance = Instance {
    model: IDENTITY,
    color: [1.; 4],
    grid: 0.,
};

fn frame(host: &mut Host) -> Result<Readback, Error> {
    let dev = aion_build::dev().unwrap();
    let mut submitted = false;
    for _ in 0..10 {
        host.request_redraw();
    }
    loop {
        host.wait(None)?;
        if let Some(readback) = host.take_readback(dev) {
            assert!(submitted);
            let metrics = host.metrics(dev);
            assert_eq!(metrics.acquire_ns.unwrap().0, readback.frame);
            assert_eq!(metrics.gpu.as_ref().unwrap().frame, readback.frame);
            let (w, h) = readback.size;
            let pixel = |x: u32, y: u32| readback.rgba[(y * w + x) as usize];
            assert_eq!(pixel(w / 2, h / 2), [0, 255, 0, 255]);
            assert_eq!(pixel(w / 3, 2 * h / 3), [255, 0, 0, 255]);
            assert_eq!(pixel(0, 0), [0, 0, 255, 255]);
            return Ok(readback);
        }
        if !submitted {
            let outcome = host.draw_if_ready(|target| {
                target.clear([0., 0., 1.]);
                target.draw(SCENE, [TRIANGLE])?;
                let mut overlay = Instance {
                    color: [0., 1., 0., 1.],
                    ..TRIANGLE
                };
                overlay.model[0] = 0.25;
                overlay.model[5] = 0.25;
                target.draw(
                    Material {
                        lit: false,
                        depth_scale: 0.,
                        ..SCENE
                    },
                    [overlay],
                )?;
                target.readback(dev);
                Ok(())
            })?;
            submitted = outcome == DrawOutcome::Submitted;
        }
    }
}

fn settle(host: &mut Host) -> Result<(), Error> {
    let dev = aion_build::dev().unwrap();
    while {
        let m = host.metrics(dev);
        m.displayed + m.discarded < m.submitted
    } {
        host.wait(None)?;
    }
    Ok(())
}

fn exercise(probe: &str) -> Result<(), Error> {
    let dev = aion_build::dev().unwrap();
    let mesh = [[-0.9, -0.9, 0.5], [0.9, -0.9, 0.5], [0., 0.9, 0.5]]
        .into_iter()
        .map(|position| Vertex {
            position,
            normal: [0., 0., 1.],
        })
        .collect();
    let mut host = Host::open("aion-wsi", "Aionios", (320, 240), mesh, LIGHT)?;
    assert_eq!(host.status().requested, VSync::Off);
    let off = frame(&mut host)?;
    assert_eq!(off.size, (320, 240));
    assert_eq!(
        host.status().active.as_ref().unwrap().pacing,
        Pacing::OnDemand
    );
    host.set_vsync(VSync::On);
    assert!(host.status().pending);
    let on = frame(&mut host)?;
    assert_eq!(off.rgba, on.rgba);
    let plan = host.status().active.as_ref().unwrap();
    let expected = match probe {
        "native" => (Path::Mailbox, Pacing::DisplayCallback),
        "fifo" => (Path::Fifo, Pacing::Backpressure),
        "callback-fifo" => (Path::Fifo, Pacing::DisplayCallback),
        _ => panic!("unknown path {probe}"),
    };
    assert_eq!((plan.path, plan.pacing), expected);
    settle(&mut host)?;
    assert_eq!(frame(&mut host)?.rgba, on.rgba);
    settle(&mut host)?;
    host.request_redraw();
    loop {
        host.wait(None)?;
        match host.draw_if_ready(|target| target.draw(SCENE, std::iter::repeat(TRIANGLE))) {
            Err(Error::Capacity) => break,
            Ok(DrawOutcome::Deferred) => {}
            result => panic!("unexpected encode result {result:?}"),
        }
    }
    assert_eq!(frame(&mut host)?.rgba, on.rgba);
    host.set_fullscreen(true);
    while frame(&mut host)?.size != (640, 480) {}
    host.set_fullscreen(false);
    host.set_vsync(VSync::Off);
    let last = loop {
        let readback = frame(&mut host)?;
        if readback.size == off.size {
            break readback;
        }
    };
    assert_eq!(last.rgba, off.rgba);
    assert_eq!(
        host.status().active.as_ref().unwrap().pacing,
        Pacing::OnDemand
    );
    settle(&mut host)?;
    let metrics = host.metrics(dev);
    assert!(metrics.displayed > 0);
    assert_eq!(metrics.submitted, metrics.displayed + metrics.discarded);
    assert!(host.warning().is_none());
    Ok(())
}

#[test]
fn wayland_scene() {
    if let Ok(probe) = std::env::var("AION_WSI_CHILD") {
        exercise(&probe).unwrap();
        return;
    }
    let weston = compositor("wsi");
    for probe in ["native", "fifo", "callback-fifo"] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "wayland_scene", "--nocapture"])
            .env("AION_WSI_CHILD", probe)
            .env("XDG_RUNTIME_DIR", &weston.runtime)
            .env("XDG_CONFIG_HOME", &weston.runtime)
            .env("WAYLAND_DISPLAY", "aion-wsi")
            .env("VK_INSTANCE_LAYERS", "VK_LAYER_KHRONOS_validation")
            .env_remove("WAYLAND_SOCKET")
            .env("AION_VULKAN_PROBE", probe)
            .output()
            .unwrap();
        let messages = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        eprintln!("{probe} {messages}");
        assert!(output.status.success());
        assert!(!messages.contains("Validation Error") && !messages.contains("VUID-"));
    }
}

const APP: &str = "aion-scene-window";
const QUADRANTS: [[u8; 4]; 4] = [
    [200, 40, 40, 255],
    [40, 200, 40, 255],
    [40, 40, 200, 255],
    [250, 250, 250, 128],
];
const SPRITES: [Sprite; 2] = [
    [-1., 1., 1., -2., 0., 0., 1., 1., 1., 1., 1., 1.],
    [0.3, -0.45, 0.2, -0.1, 0.25, 0.25, 0., 0., 8., 8., 8., 1.],
];

fn art() -> Vec<u8> {
    let image = RgbaImage::from_fn(4, 4, |x, y| Rgba(QUADRANTS[(y / 2 * 2 + x / 2) as usize]));
    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn board() -> Vec<Mesh> {
    let vertices = [[-0.2, -0.2], [0.2, -0.2], [-0.2, 0.2], [0.2, 0.2]]
        .into_iter()
        .map(|[x, y]| aion_scene::Vertex {
            position: [x, y, 0.],
            normal: [0., 0., 1.],
            uv: [x * 2.5 + 0.5, 0.5 - y * 2.5],
            tint: [255; 4],
        })
        .collect();
    vec![Mesh {
        texture: Some(0),
        vertices,
        skin: None,
        indices: vec![0, 1, 2, 2, 1, 3],
    }]
}

fn scene(mesh: usize) -> Frame<'static> {
    Frame {
        full: false,
        tick: 0,
        epoch: 0,
        camera: [0., 0., 2., 2.],
        before: vec![Batch {
            texture: 0,
            sprites: &SPRITES[..1],
        }],
        after: vec![Batch {
            texture: 0,
            sprites: &SPRITES[1..],
        }],
        models: vec![Model {
            instance: 0,
            mesh,
            transform: [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0.5, 0.4, 1., 1.,
            ],
            joints: Vec::new(),
            patches: Vec::new(),
        }],
        hud: Hud::default(),
    }
}

fn ready(window: &mut SceneWindow) -> Result<(), Error> {
    while !window.ready() {
        window.wait(None)?;
    }
    Ok(())
}

fn shown(
    window: &mut SceneWindow,
    resources: &mut SceneResources,
    frame: &Frame<'_>,
) -> Result<Readback, Error> {
    let dev = aion_build::dev().unwrap();
    loop {
        ready(window)?;
        window.readback(dev);
        if window.present(resources, frame)?
            && let Some(readback) = window.take_readback(dev)
        {
            return Ok(readback);
        }
    }
}

fn agrees(reference: &[[f32; 4]], readback: &Readback) {
    let image: Vec<[f32; 4]> = readback
        .rgba
        .iter()
        .map(|pixel| pixel.map(|c| f32::from(c) / 255.))
        .collect();
    let signal = verify::check(&Reference::SDR, readback.size.0, reference, None, &image).unwrap();
    assert!(signal.pass, "{signal:?}");
    assert_eq!(signal.above_white, 0);
    let (bright, _) = reference
        .iter()
        .enumerate()
        .find(|(_, pixel)| pixel[0] > 1.)
        .unwrap();
    assert_eq!(readback.rgba[bright][0], 255);
}

fn live() -> Result<(), Error> {
    let dev = aion_build::dev().unwrap();
    let art = art();
    let meshes = board();
    let assets = Assets {
        title: "scene window",
        controls: &[],
        textures: vec![Texture::Png(&art)],
        meshes: &meshes,
    };
    let mut window = SceneWindow::open(APP, "Aionios", (320, 240))?;
    assert_eq!(window.size(), (320, 240));
    assert!(!window.ready());
    let mut resources = window.prepare(&assets)?;
    let frame = scene(0);
    assert!(!window.present(&mut resources, &frame)?);
    let reference = Offscreen::new(dev, &assets, 320, 240)?.draw(&frame)?;
    let first = shown(&mut window, &mut resources, &frame)?;
    assert_eq!(first.size, (320, 240));
    assert_eq!(window.size(), (320, 240));
    agrees(&reference, &first);
    let broken = Assets {
        textures: vec![Texture::Jpeg(&art)],
        ..assets
    };
    assert!(matches!(
        window.prepare(&broken),
        Err(Error::Asset(reason)) if reason.starts_with("Invalid texture 0")
    ));
    assert_eq!(shown(&mut window, &mut resources, &frame)?.rgba, first.rgba);
    ready(&mut window)?;
    assert!(matches!(
        window.present(&mut resources, &scene(1)),
        Err(Error::Frame("Missing model mesh"))
    ));
    assert!(window.ready());
    let mut fresh = window.prepare(&assets)?;
    drop(resources);
    for _ in 0..30 {
        assert_eq!(shown(&mut window, &mut fresh, &frame)?.rgba, first.rgba);
    }
    let mut presented = 0;
    while presented < 30 {
        ready(&mut window)?;
        presented += usize::from(window.present(&mut fresh, &frame)?);
    }
    assert_eq!(shown(&mut window, &mut fresh, &frame)?.rgba, first.rgba);
    Ok(())
}

#[test]
fn scene_window() {
    if std::env::var_os("AION_SCENE_WINDOW_CHILD").is_some() {
        live().unwrap();
        return;
    }
    let weston = compositor("scene-window");
    let preference = weston.runtime.join("Aionios").join(APP);
    fs::create_dir_all(&preference).unwrap();
    for (vsync, probe) in [
        ("off", "native"),
        ("on", "native"),
        ("on", "fifo"),
        ("on", "callback-fifo"),
    ] {
        fs::write(preference.join("vsync"), vsync).unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "scene_window", "--nocapture"])
            .env("AION_SCENE_WINDOW_CHILD", "1")
            .env("XDG_RUNTIME_DIR", &weston.runtime)
            .env("XDG_CONFIG_HOME", &weston.runtime)
            .env("WAYLAND_DISPLAY", "aion-wsi")
            .env("VK_INSTANCE_LAYERS", "VK_LAYER_KHRONOS_validation")
            .env("VK_KHRONOS_VALIDATION_VALIDATE_SYNC", "true")
            .env_remove("WAYLAND_SOCKET")
            .env("AION_VULKAN_PROBE", probe)
            .output()
            .unwrap();
        let messages = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        eprintln!("{vsync} {probe} {messages}");
        assert!(output.status.success());
        assert!(!messages.contains("Validation Error") && !messages.contains("VUID-"));
    }
}
