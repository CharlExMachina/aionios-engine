use crate::{Capability, CapabilityReport, Key, Want, capability::feature};
use serde::{Deserialize, Serialize};

#[cfg(not(target_family = "wasm"))]
mod settings;
#[cfg(not(target_family = "wasm"))]
pub use settings::Settings;

pub const TOGGLE_KEY: Key = Key::F8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VSync {
    #[default]
    Off,
    On,
}

impl VSync {
    pub const fn enabled(self) -> bool {
        matches!(self, Self::On)
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }
}

impl From<bool> for VSync {
    fn from(value: bool) -> Self {
        if value { Self::On } else { Self::Off }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pacing {
    OnDemand,
    DisplayCallback,
    Backpressure,
    Browser,
}

impl Pacing {
    pub const fn needs_callback(self) -> bool {
        matches!(self, Self::DisplayCallback | Self::Browser)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    MayTear,
    Synchronized,
    Managed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawOutcome {
    Submitted,
    Deferred,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offers {
    Metal {
        display_link: bool,
    },
    Wayland {
        immediate: bool,
        mailbox: bool,
        callbacks: bool,
    },
    Browser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Path {
    Immediate,
    Mailbox,
    Fifo,
    Layer,
    DisplayLink,
    Browser,
}

impl Path {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::Mailbox => "mailbox",
            Self::Fifo => "fifo",
            Self::Layer => "layer",
            Self::DisplayLink => "display_link",
            Self::Browser => "browser",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub requested: VSync,
    pub path: Path,
    pub pacing: Pacing,
    pub delivery: Delivery,
    pub reason: Option<&'static str>,
}

pub fn resolve(requested: VSync, offers: &Offers) -> Plan {
    use Delivery::{Managed, MayTear, Synchronized};
    use Pacing::{Backpressure, DisplayCallback, OnDemand};
    use Path::{DisplayLink, Fifo, Immediate, Layer, Mailbox};
    let (path, pacing, delivery, reason) = match (offers, requested) {
        (Offers::Metal { .. }, VSync::Off) => (Layer, OnDemand, MayTear, None),
        (Offers::Metal { display_link: true }, VSync::On) => {
            (DisplayLink, DisplayCallback, Synchronized, None)
        }
        (
            Offers::Metal {
                display_link: false,
            },
            VSync::On,
        ) => (
            Layer,
            Backpressure,
            Synchronized,
            Some("No display link. Using synchronized drawable availability."),
        ),
        (
            Offers::Wayland {
                immediate: true, ..
            },
            VSync::Off,
        ) => (Immediate, OnDemand, MayTear, None),
        (Offers::Wayland { mailbox: true, .. }, VSync::Off) => (
            Mailbox,
            OnDemand,
            Synchronized,
            Some("Immediate presentation is unavailable. The compositor selects the latest image."),
        ),
        (Offers::Wayland { .. }, VSync::Off) => (
            Fifo,
            Backpressure,
            Synchronized,
            Some("This surface requires queued synchronized delivery."),
        ),
        (
            Offers::Wayland {
                callbacks: true,
                mailbox: true,
                ..
            },
            VSync::On,
        ) => (Mailbox, DisplayCallback, Synchronized, None),
        (Offers::Wayland { .. }, VSync::On) => (
            Fifo,
            Backpressure,
            Synchronized,
            Some("Callback-paced Mailbox is unavailable. Using FIFO backpressure."),
        ),
        (Offers::Browser, _) => (
            Path::Browser,
            Pacing::Browser,
            Managed,
            Some("The browser controls canvas presentation."),
        ),
    };
    Plan {
        requested,
        path,
        pacing,
        delivery,
        reason,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    pub path: Path,
    pub pacing: Pacing,
    pub delivery: Delivery,
    pub refresh_ns: Option<u64>,
    pub capabilities: CapabilityReport,
}

impl Plan {
    pub fn applied(self, refresh_ns: Option<u64>) -> Applied {
        let backend = match self.path {
            Path::Layer | Path::DisplayLink => "metal",
            Path::Immediate | Path::Mailbox | Path::Fifo => "vulkan",
            Path::Browser => "browser",
        };
        let mut capabilities = CapabilityReport::new(backend);
        let want = match self.requested {
            VSync::Off => Want::Off,
            VSync::On => Want::Preferred,
        };
        let mut capability = Capability::new(feature::VSYNC, want);
        if let Some(reason) = self.reason {
            capability.reasons.push(reason.into());
            capability = capability.fallback(self.path.name());
        } else {
            capability = capability.select(self.path.name());
        }
        capabilities.record(capability);
        Applied {
            path: self.path,
            pacing: self.pacing,
            delivery: self.delivery,
            refresh_ns: refresh_ns.filter(|ns| *ns != 0),
            capabilities,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayStatus {
    pub requested: VSync,
    pub active: Option<Applied>,
    pub pending: bool,
}

pub trait Display {
    type Target;
    type Error;

    fn set_vsync(&mut self, value: VSync);
    fn status(&self) -> &DisplayStatus;
    fn request_redraw(&mut self);
    fn draw_if_ready(
        &mut self,
        encode: impl FnOnce(&mut Self::Target) -> Result<(), Self::Error>,
    ) -> Result<DrawOutcome, Self::Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameId(u64);

impl FrameId {
    pub const fn get(self) -> u64 {
        self.0
    }
}

pub struct Driver {
    status: DisplayStatus,
    visible: bool,
    dirty: bool,
    opportunity: bool,
    ticket: Ticket,
    frame: FrameId,
}

impl Driver {
    pub fn new(requested: VSync) -> Self {
        Self {
            status: DisplayStatus {
                requested,
                active: None,
                pending: true,
            },
            visible: true,
            dirty: true,
            opportunity: false,
            ticket: Ticket(0),
            frame: FrameId(0),
        }
    }

    pub fn status(&self) -> &DisplayStatus {
        &self.status
    }

    pub fn set_vsync(&mut self, value: VSync) {
        if self.status.requested != value {
            self.status.requested = value;
            self.invalidate();
        }
    }

    fn reset(&mut self) {
        self.ticket.0 = self.ticket.0.wrapping_add(1);
        self.opportunity = false;
        self.dirty = true;
    }

    pub fn invalidate(&mut self) {
        self.status.pending = true;
        self.reset();
    }

    pub fn apply(&mut self, plan: Plan, refresh_ns: Option<u64>) -> bool {
        if self.status.requested != plan.requested {
            return false;
        }
        self.reset();
        self.status.active = Some(plan.applied(refresh_ns));
        self.status.pending = false;
        true
    }

    pub fn set_visible(&mut self, visible: bool) {
        if self.visible != visible {
            self.visible = visible;
            self.reset();
        }
    }

    pub fn refresh(&mut self, refresh_ns: Option<u64>) {
        if let Some(active) = &mut self.status.active {
            active.refresh_ns = refresh_ns.filter(|ns| *ns != 0);
        }
    }

    pub fn record(&mut self, capability: Capability) {
        if let Some(active) = &mut self.status.active {
            active.capabilities.record(capability);
        }
    }

    pub fn request_redraw(&mut self) {
        self.dirty = true;
    }

    pub fn ticket(&self) -> Ticket {
        self.ticket
    }

    fn pacing(&self) -> Option<Pacing> {
        self.status.active.as_ref().map(|a| a.pacing)
    }

    pub fn grant(&mut self, ticket: Ticket) -> bool {
        if !self.visible
            || self.status.pending
            || ticket != self.ticket
            || !self.pacing().is_some_and(Pacing::needs_callback)
        {
            return false;
        }
        self.ticket.0 = self.ticket.0.wrapping_add(1);
        self.opportunity = true;
        true
    }

    pub fn needs_redraw(&self) -> bool {
        self.visible && self.dirty
    }

    pub fn ready(&self) -> bool {
        self.visible
            && self.dirty
            && !self.status.pending
            && self
                .pacing()
                .is_some_and(|p| !p.needs_callback() || self.opportunity)
    }

    pub fn begin(&mut self) -> Option<FrameId> {
        if !self.ready() {
            return None;
        }
        self.dirty = false;
        self.opportunity = false;
        self.frame.0 += 1;
        Some(self.frame)
    }

    pub fn defer(&mut self) {
        self.dirty = true;
    }
}
