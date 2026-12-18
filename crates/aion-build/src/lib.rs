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

    pub struct Slot<T>(Option<T>);

    impl<T> Default for Slot<T> {
        fn default() -> Slot<T> {
            Slot(None)
        }
    }

    impl<T> Slot<T> {
        pub fn put(&mut self, _: Dev, value: T) {
            self.0 = Some(value);
        }

        pub fn get(&self) -> Option<&T> {
            self.0.as_ref()
        }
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

    pub struct Slot<T>(std::marker::PhantomData<T>);

    impl<T> Default for Slot<T> {
        fn default() -> Slot<T> {
            Slot(std::marker::PhantomData)
        }
    }

    impl<T> Slot<T> {
        pub fn put(&mut self, dev: Dev, _: T) {
            match dev {}
        }

        pub fn get(&self) -> Option<&T> {
            None
        }
    }
}

pub use kind::{Dev, Slot, dev, label, title};

#[cfg(not(target_arch = "wasm32"))]
pub mod run;
