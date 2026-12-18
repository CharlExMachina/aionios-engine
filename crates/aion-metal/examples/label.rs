fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    client::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod client {
    use aion_metal::device::{Gpu, describe};
    use aion_metal::window::Window;
    use anyhow::Result;

    pub fn run() -> Result<()> {
        let base = "aion-metal label example";
        let title =
            aion_build::dev().map_or_else(|| base.to_string(), |dev| aion_build::title(dev, base));
        let mut window = Window::open(&title, 320., 200.)?;
        if let Some(dev) = aion_build::dev() {
            window.show_label(dev, &describe(dev, &Gpu::new()?));
            window.poll(|_| {});
            println!("{:?}", window.label(dev));
        }
        window.poll(|_| {});
        println!("{:?} {:?}", window.pixels(), window.layer_state());
        window.close();
        Ok(())
    }
}
