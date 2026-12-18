#[cfg(feature = "dev")]
mod kind {
    const MARKER: &str = "aionios-build=dev";
    const SUFFIX: &str = " (debug)";
    const LABEL: &str = "Debug build";

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Dev(());

    pub fn dev() -> Option<Dev> {
        std::hint::black_box(MARKER);
        Some(Dev(()))
    }

    pub fn title(_: Dev, base: &str) -> String {
        format!("{base}{SUFFIX}")
    }

    pub fn label(_: Dev, details: &str) -> String {
        format!("{LABEL} · {details}")
    }
}

#[cfg(not(feature = "dev"))]
mod kind {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Dev {}

    pub fn dev() -> Option<Dev> {
        None
    }

    pub fn title(dev: Dev, _: &str) -> String {
        match dev {}
    }

    pub fn label(dev: Dev, _: &str) -> String {
        match dev {}
    }
}

pub use kind::{Dev, dev, label, title};
