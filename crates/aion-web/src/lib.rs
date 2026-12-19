use aion_present::display::{Display, DisplayStatus, DrawOutcome, Driver, Offers, VSync, resolve};
use aion_wasm::{Args, Module};

pub use aion_wasm::export;

#[cfg(not(target_family = "wasm"))]
mod package;
#[cfg(not(target_family = "wasm"))]
pub use package::run;

pub struct Browser<P> {
    player: P,
    driver: Driver,
}

impl<P: Default> Default for Browser<P> {
    fn default() -> Self {
        let mut driver = Driver::new(VSync::Off);
        driver.apply(resolve(VSync::Off, &Offers::Browser), None);
        Self {
            player: P::default(),
            driver,
        }
    }
}

impl<P> Display for Browser<P> {
    type Target = P;
    type Error = std::convert::Infallible;

    fn set_vsync(&mut self, value: VSync) {
        self.driver.set_vsync(value);
        if self.driver.status().pending {
            self.driver.apply(resolve(value, &Offers::Browser), None);
        }
    }

    fn status(&self) -> &DisplayStatus {
        self.driver.status()
    }

    fn request_redraw(&mut self) {
        self.driver.request_redraw();
    }

    fn draw_if_ready(
        &mut self,
        encode: impl FnOnce(&mut P) -> Result<(), Self::Error>,
    ) -> Result<DrawOutcome, Self::Error> {
        if !self.driver.needs_redraw() {
            return Ok(DrawOutcome::Idle);
        }
        if self.driver.begin().is_none() {
            return Ok(DrawOutcome::Deferred);
        }
        encode(&mut self.player)?;
        Ok(DrawOutcome::Submitted)
    }
}

impl<P: aion_scene::Player + Default> Module for Browser<P> {
    fn call(&mut self, op: u32, args: Args<'_>, reply: &mut Vec<u8>) {
        match op {
            255 => {
                let requested = match args.rest() {
                    [0] => VSync::Off,
                    [1] => VSync::On,
                    _ => return,
                };
                self.set_vsync(requested);
                serde_json::to_writer(reply, self.status()).expect("display status serializes");
            }
            aion_scene::FRAME => {
                self.request_redraw();
                self.driver.grant(self.driver.ticket());
                let Ok(_) = self.draw_if_ready(|player| {
                    aion_scene::serve(player, op, args.rest(), reply);
                    Ok(())
                });
            }
            _ => {
                match op {
                    aion_scene::SUSPEND => self.driver.set_visible(false),
                    aion_scene::FOCUS => self.driver.set_visible(true),
                    _ => {}
                }
                aion_scene::serve(&mut self.player, op, args.rest(), reply);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_present::display::Delivery;

    #[test]
    fn the_browser_cannot_encode_twice_or_reuse_an_opportunity_after_a_toggle() {
        let mut host = Browser::<u32>::default();
        let stale = host.driver.ticket();
        host.set_vsync(VSync::On);
        assert_eq!(
            host.status().active.as_ref().unwrap().delivery,
            Delivery::Managed
        );
        assert!(!host.driver.grant(stale));
        let count = |n: &mut u32| {
            *n += 1;
            Ok(())
        };
        assert_eq!(host.draw_if_ready(count).unwrap(), DrawOutcome::Deferred);
        host.driver.grant(host.driver.ticket());
        assert_eq!(host.draw_if_ready(count).unwrap(), DrawOutcome::Submitted);
        assert_eq!(host.draw_if_ready(count).unwrap(), DrawOutcome::Idle);
        host.request_redraw();
        assert_eq!(host.draw_if_ready(count).unwrap(), DrawOutcome::Deferred);
        assert_eq!(host.player, 1);
    }
}
