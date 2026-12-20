#[cfg(all(feature = "native", target_os = "macos"))]
mod metal;
#[cfg(all(feature = "native", any(target_os = "macos", target_os = "linux")))]
mod native;
#[cfg(all(feature = "native", any(target_os = "macos", target_os = "linux")))]
pub use native::{run, run_with};
pub mod audio;
mod host;
mod interactive;
pub use interactive::{Browser, Interactive, Project};
mod runtime;
pub use host::{Activation, Host};
pub use runtime::{Entry, Mode, Running};

use aion_core::Game;
use aion_scene::{Assets, Event, Frame, Input, Viewport};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Pause,
    Resume,
    Restart,
    Next,
}

pub trait Bindings: aion_session::Mapper<Change = Input> {
    fn shortcut(&mut self) -> Option<Shortcut> {
        None
    }
    fn hint(&self) -> Option<&'static str> {
        None
    }
    fn accepts(&self, _: &Input) -> bool {
        true
    }
}

pub trait Presenter<G: Game> {
    type Bindings: Bindings<Command = G::Command>;
    fn bindings(&self) -> Self::Bindings;
    fn opened(&self) -> Option<Event> {
        None
    }
    fn assets(&self) -> Assets<'_>;
    fn appearance(&self) -> &[u8];
    fn committed(&mut self, tick: u64, state: &G::State, events: &[G::Event]);
    fn frame(&mut self, viewport: Viewport) -> Frame<'_>;
    fn describe(&self, tick: u64, event: &G::Event) -> Event;
    fn cut(&self) -> bool {
        false
    }
    fn outcome(&self) -> Option<bool> {
        None
    }
}
