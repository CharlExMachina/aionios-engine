use crate::Error;
use aion_build::Dev;
use aion_present::display::{Pacing, Path, Plan, VSync};
use aion_present::{FrameTime, PresentTime};

#[derive(Debug)]
pub struct Readback {
    pub frame: u64,
    pub size: (u32, u32),
    pub rgba: Vec<[u8; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationInterval {
    pub from: u64,
    pub to: u64,
    pub clock_id: u32,
    pub nanoseconds: u64,
}

#[derive(Debug, Default)]
pub struct Metrics {
    pub unavailable: u64,
    pub submitted: u64,
    pub discarded: u64,
    pub displayed: u64,
    pub acquire_ns: Option<(u64, u64)>,
    pub gpu: Option<FrameTime>,
    pub feedback: Option<PresentTime>,
    pub interval: Option<PresentationInterval>,
    previous: Option<(u64, u32, u64)>,
}

impl Metrics {
    pub(crate) fn configured(&mut self) {
        self.previous = None;
        self.interval = None;
    }

    pub(crate) fn shown(&mut self, _: Dev, frame: u64, clock: Option<u32>, sample: Option<u64>) {
        let previous = self.previous.take();
        self.interval = None;
        if let Some((clock_id, now)) = clock.zip(sample) {
            if let Some((from, previous_id, then)) = previous
                && previous_id == clock_id
                && let Some(nanoseconds) = now.checked_sub(then).filter(|ns| *ns > 0)
            {
                self.interval = Some(PresentationInterval {
                    from,
                    to: frame,
                    clock_id,
                    nanoseconds,
                });
            }
            self.previous = Some((frame, clock_id, now));
        }
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Probe {
    #[default]
    Native,
    Fifo,
    CallbackFifo,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Diagnostics {
    pub dev: Option<Dev>,
    probe: Probe,
    log: bool,
}

impl Diagnostics {
    pub fn open() -> Result<Self, Error> {
        match aion_build::dev() {
            None => Ok(Self::default()),
            Some(dev) => Self::configured(
                dev,
                std::env::var("AION_VULKAN_PROBE").ok().as_deref(),
                std::env::var_os("AION_VULKAN_TRACE").is_some(),
            ),
        }
    }

    fn configured(dev: Dev, name: Option<&str>, log: bool) -> Result<Self, Error> {
        let probe = match name {
            None | Some("native") => Probe::Native,
            Some("fifo") => Probe::Fifo,
            Some("callback-fifo") => Probe::CallbackFifo,
            _ => return Err(Error::Probe(dev)),
        };
        let diagnostics = Self {
            dev: Some(dev),
            probe,
            log,
        };
        diagnostics.trace(|_| {
            eprintln!("Vulkan probe {probe:?}");
            for variable in [
                "MESA_VK_WSI_PRESENT_MODE",
                "MESA_VK_WSI_DEBUG",
                "VK_DRIVER_FILES",
                "VK_ICD_FILENAMES",
                "VK_INSTANCE_LAYERS",
                "RADV_DEBUG",
            ] {
                if let Some(value) = std::env::var_os(variable) {
                    eprintln!("{variable}={value:?}");
                }
            }
        });
        Ok(diagnostics)
    }

    pub fn trace(self, emit: impl FnOnce(Dev)) {
        if self.log
            && let Some(dev) = self.dev
        {
            emit(dev);
        }
    }

    pub fn plan(self, mut native: Plan) -> Plan {
        if self.dev.is_some() && native.requested == VSync::On && self.probe != Probe::Native {
            native.path = Path::Fifo;
            native.pacing = if self.probe == Probe::CallbackFifo {
                Pacing::DisplayCallback
            } else {
                Pacing::Backpressure
            };
            native.reason = Some("A development probe selected FIFO for this run.");
        }
        native
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_present::display::{Offers, resolve};

    #[test]
    fn intervals_never_cross_outputs_or_clock_domains() {
        let mut metrics = Metrics::default();
        let dev = aion_build::dev().unwrap();
        metrics.shown(dev, 1, Some(4), Some(12));
        metrics.shown(dev, 3, Some(4), Some(25));
        assert_eq!(
            metrics.interval,
            Some(PresentationInterval {
                from: 1,
                to: 3,
                clock_id: 4,
                nanoseconds: 13
            })
        );
        metrics.shown(dev, 4, Some(1), Some(30));
        assert!(metrics.interval.is_none());
        metrics.shown(dev, 5, Some(1), Some(28));
        assert!(metrics.interval.is_none());
        metrics.configured();
        metrics.shown(dev, 6, Some(1), Some(35));
        assert!(metrics.interval.is_none());
        metrics.shown(dev, 7, Some(1), None);
        metrics.shown(dev, 8, Some(1), Some(40));
        assert!(metrics.interval.is_none());
    }

    #[test]
    fn hardware_comparison_changes_only_the_on_path() {
        let dev = aion_build::dev().unwrap();
        let offers = Offers::Wayland {
            immediate: true,
            mailbox: true,
            callbacks: true,
        };
        let on = resolve(VSync::On, &offers);
        let off = resolve(VSync::Off, &offers);
        for (probe, path, pacing) in [
            ("native", Path::Mailbox, Pacing::DisplayCallback),
            ("fifo", Path::Fifo, Pacing::Backpressure),
            ("callback-fifo", Path::Fifo, Pacing::DisplayCallback),
        ] {
            let diagnostics = Diagnostics::configured(dev, Some(probe), false).unwrap();
            let selected = diagnostics.plan(on);
            assert_eq!((selected.path, selected.pacing), (path, pacing));
            assert_eq!(diagnostics.plan(off), off);
        }
        assert!(Diagnostics::configured(dev, Some("unknown"), false).is_err());
    }
}
