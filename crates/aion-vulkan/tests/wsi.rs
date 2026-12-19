#![cfg(target_os = "linux")]

use aion_present::display::{Display, DrawOutcome, Pacing, Path, VSync};
use aion_vulkan::{Error, Host, Instance, Lighting, Material, Readback, Vertex};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::process::{Pid, PidfdFlags, pidfd_open};
use std::fs;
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

fn compositor() -> Weston {
    let runtime = std::env::temp_dir().join(format!("aion-wsi-{}", std::process::id()));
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
    let weston = compositor();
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
