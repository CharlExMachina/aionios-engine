use aion_present::display::{Driver, Offers, VSync, resolve};
use aion_wasm::{Args, Module};

pub use aion_wasm::export;

#[cfg(not(target_family = "wasm"))]
mod package;
#[cfg(not(target_family = "wasm"))]
pub use package::run;

#[derive(Default)]
pub struct Browser<P>(P);

impl<P: aion_scene::Player + Default> Module for Browser<P> {
    fn call(&mut self, op: u32, args: Args<'_>, reply: &mut Vec<u8>) {
        if op == 255 {
            let requested = match args.rest() {
                [0] => VSync::Off,
                [1] => VSync::On,
                _ => return,
            };
            let mut driver = Driver::new(requested);
            driver.apply(resolve(requested, &Offers::Browser), None);
            serde_json::to_writer(reply, driver.status()).expect("display status serializes");
        } else {
            aion_scene::serve(&mut self.0, op, args.rest(), reply);
        }
    }
}
