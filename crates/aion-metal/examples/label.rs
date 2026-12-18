fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    client::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod client {
    use aion_metal::device::{Gpu, describe};
    use aion_metal::display;
    use aion_metal::window::{Acquire, Window};
    use aion_present::Preferences;
    use anyhow::Result;

    pub fn run() -> Result<()> {
        let base = "aion-metal label example";
        let title =
            aion_build::dev().map_or_else(|| base.to_string(), |dev| aion_build::title(dev, base));
        let mut window = Window::open(&title, 320., 200.)?;
        let gpu = Gpu::new()?;
        if let Some(dev) = aion_build::dev() {
            window.show_label(dev, &describe(dev, &gpu));
            window.poll(|_| {});
            println!("{:?}", window.label(dev));
        }
        let out = display::negotiate(window.screen_edr(), Preferences::default());
        println!("{:?}", out.report());
        let (w, h) = window.pixels();
        window.configure(&gpu, &display::configuration(&out, w, h)?);
        if let Acquire::Ready(frame) = window.acquire()? {
            frame.present(&gpu)?;
        }
        window.poll(|_| {});
        println!("{:?} {:?}", window.pixels(), window.layer_state());
        window.close();
        Ok(())
    }
}
