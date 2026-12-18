fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    proof::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod proof {
    use aion_metal::device::{Gpu, TextureDesc};
    use aion_metal::display::{self, Signal};
    use aion_metal::format::Format;
    use aion_metal::present::{self, PresentPass};
    use aion_metal::window::{Acquire, Window};
    use aion_present::{Preferences, WindowEvent};
    use anyhow::{Result, bail, ensure};
    use objc2_foundation::{NSDate, NSRunLoop, ns_string};
    use std::io::BufRead;
    use std::process::Command;

    fn step(name: &str) -> Result<()> {
        println!("{name}");
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        ensure!(line == "\n", "after {name} the watcher sent {line:?}");
        Ok(())
    }

    fn drive() -> Result<()> {
        let mut run = Command::new(std::env::current_exe()?).spawn()?;
        println!("driving {}", run.id());
        ensure!(run.wait()?.success(), "the driven run failed");
        Ok(())
    }

    fn quit_on_signal() -> Result<()> {
        let mut window = Window::open("aion-metal offscreen proof", 320., 200.)?;
        println!("waiting");
        loop {
            objc2::rc::autoreleasepool(|_| {
                let _ = NSRunLoop::mainRunLoop().runMode_beforeDate(
                    ns_string!("kCFRunLoopDefaultMode"),
                    &NSDate::distantFuture(),
                );
            });
            let mut quits = 0;
            window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
            if quits > 0 {
                println!("quit {quits}");
                return Ok(());
            }
        }
    }

    pub fn run() -> Result<()> {
        match std::env::args().nth(1).as_deref() {
            Some("drive") => return drive(),
            Some("quit") => return quit_on_signal(),
            _ => {}
        }
        let mut window = Window::open("aion-metal offscreen proof", 320., 200.)?;
        step("opened")?;
        let gpu = Gpu::new()?;
        let (w, h) = window.pixels();
        let scene = gpu.texture(TextureDesc {
            width: w,
            height: h,
            format: Format::Rgba16Float,
            mips: 1,
            samples: 1,
        })?;
        let grey: Vec<u8> = (0..w * h)
            .flat_map(|_| [0x00, 0x38, 0x00, 0x38, 0x00, 0x38, 0x00, 0x3c])
            .collect();
        gpu.write_texture(&scene, 0, &grey)?;
        for (hdr, name) in [(true, "edr"), (false, "sdr")] {
            let prefs = Preferences {
                hdr,
                ..Default::default()
            };
            let out = display::negotiate(window.screen_edr(), prefs);
            ensure!(
                (out.signal == Signal::Edr) == hdr
                    && out.report().output.as_deref() == Some("offscreen"),
                "{name}: negotiated {out:?}"
            );
            window.configure(&gpu, &display::configuration(&out, w, h)?);
            let pass = PresentPass::new(&gpu, &out)?;
            let want = out.target().encode([0.5; 3]);
            for _ in 0..3 {
                let mut events = 0;
                window.poll(|_| events += 1);
                ensure!(
                    events == 0,
                    "{name}: an offscreen window reported {events} events"
                );
                window.wait_while_occluded();
                let Acquire::Ready(drawable) = window.acquire()? else {
                    bail!("{name}: an offscreen window had no frame");
                };
                let mut encoder = gpu.encoder()?;
                pass.draw(&mut encoder, drawable.target(), &scene, None, None)?;
                gpu.submit(encoder)?;
                let shown = present::read(&gpu, drawable.target())?;
                ensure!(
                    shown.iter().all(|p| (0..3)
                        .all(|c| (f64::from(p[c]) - want[c]).abs() < 2. / 255.)
                        && p[3] == 1.),
                    "{name}: presented {:?}, expected {want:?}",
                    shown[0]
                );
                drawable.present(&gpu)?;
            }
            step(name)?;
        }
        window.close();
        ensure!(!window.is_open(), "the offscreen window stayed open");
        step("closed")
    }
}
