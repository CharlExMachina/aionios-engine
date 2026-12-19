use crate::Error;
use aion_present::{
    Key, PresentFlags, PresentTime, TimeDomain, TimingSource, WindowEvent, display::Ticket,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::collections::{HashMap, HashSet};
use std::os::fd::BorrowedFd;
use wayland_backend::client::{Backend, ObjectId, WaylandError};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::pointer_constraints::zv1::client::{
    zwp_locked_pointer_v1, zwp_pointer_constraints_v1,
};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1, zwp_relative_pointer_v1,
};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostEvent {
    Window(WindowEvent),
    DisplayChanged,
    Lost(crate::Loss),
    Look { dx: f64, dy: f64 },
    Button { button: Button, down: bool },
    Wheel { steps: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Callback {
    Display(Ticket),
    Capacity(Ticket, u64),
}

pub(crate) struct Feedback {
    pub time: PresentTime,
    pub sample_ns: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Events {
    pub input: Vec<HostEvent>,
    pub changed: bool,
    pub callbacks: Vec<Callback>,
    pub feedback: Vec<Feedback>,
}

#[derive(Default)]
struct State {
    events: Events,
    size: (u32, u32),
    windowed_size: (u32, u32),
    configured: bool,
    suspended: bool,
    fullscreen: bool,
    clock: Option<u32>,
    outputs: HashMap<u32, wl_output::WlOutput>,
    entered: HashSet<u32>,
    mapped: bool,
    focused: bool,
    seat: Option<(u32, wl_seat::WlSeat)>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    relative: Option<zwp_relative_pointer_v1::ZwpRelativePointerV1>,
    relative_manager: Option<zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1>,
    constraints: Option<zwp_pointer_constraints_v1::ZwpPointerConstraintsV1>,
    enter_serial: u32,
    locked: Option<zwp_locked_pointer_v1::ZwpLockedPointerV1>,
    captured: bool,
    last_pointer: Option<(f64, f64)>,
    held: HashSet<u32>,
}

pub(crate) struct Window {
    queue: EventQueue<State>,
    state: State,
    surface: wl_surface::WlSurface,
    presentation: Option<wp_presentation::WpPresentation>,
    toplevel: xdg_toplevel::XdgToplevel,
    fullscreen: bool,
    connection: Connection,
}

pub(crate) struct Endpoint {
    backend: Backend,
    surface: wl_surface::WlSurface,
    queue: QueueHandle<State>,
    presentation: Option<wp_presentation::WpPresentation>,
}

impl Endpoint {
    pub fn display_ptr(&self) -> *mut std::ffi::c_void {
        self.backend.display_ptr().cast()
    }

    pub fn surface_ptr(&self) -> *mut std::ffi::c_void {
        self.surface.id().as_ptr().cast()
    }

    pub fn arm(&self, id: u64, callback: Option<Ticket>) -> [Option<ObjectId>; 2] {
        let next = callback.map(|ticket| {
            self.surface
                .frame(&self.queue, Callback::Display(ticket))
                .id()
        });
        let feedback = self
            .presentation
            .as_ref()
            .map(|p| p.feedback(&self.surface, &self.queue, id).id());
        [next, feedback]
    }

    pub fn cancel(&self, requests: [Option<ObjectId>; 2]) {
        for id in requests.into_iter().flatten() {
            let _ = self.backend.destroy_object(&id);
        }
    }

    pub fn capacity(&self, ticket: Ticket, attempt: u64) {
        self.surface
            .frame(&self.queue, Callback::Capacity(ticket, attempt));
        self.surface.commit();
    }
}

fn wayland(error: impl std::fmt::Display) -> Error {
    Error::Wayland(error.to_string())
}

fn blocked(error: &WaylandError) -> bool {
    matches!(error, WaylandError::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock)
}

impl Window {
    pub fn open(app_id: &str, title: &str, size: (u32, u32)) -> Result<Window, Error> {
        let connection = Connection::connect_to_env().map_err(wayland)?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(wayland)?;
        let qh = queue.handle();
        let compositor: wl_compositor::WlCompositor =
            globals.bind(&qh, 1..=6, ()).map_err(wayland)?;
        let wm_base: xdg_wm_base::XdgWmBase = globals.bind(&qh, 1..=6, ()).map_err(wayland)?;
        let mut state = State {
            size,
            windowed_size: size,
            constraints: globals.bind(&qh, 1..=1, ()).ok(),
            relative_manager: globals.bind(&qh, 1..=1, ()).ok(),
            ..Default::default()
        };
        for global in globals.contents().clone_list() {
            state.bind(
                globals.registry(),
                &qh,
                global.name,
                &global.interface,
                global.version,
            );
        }
        let presentation = globals.bind(&qh, 1..=2, ()).ok();
        let decorations: Option<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1> =
            globals.bind(&qh, 1..=1, ()).ok();
        let surface = compositor.create_surface(&qh, ());
        let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
        let toplevel = xdg_surface.get_toplevel(&qh, ());
        toplevel.set_title(title.to_owned());
        toplevel.set_app_id(app_id.to_owned());
        if let Some(manager) = decorations {
            let decoration = manager.get_toplevel_decoration(&toplevel, &qh, ());
            decoration.set_mode(zxdg_toplevel_decoration_v1::Mode::ServerSide);
        }
        surface.commit();
        while !state.configured {
            queue.blocking_dispatch(&mut state).map_err(wayland)?;
        }
        state.events.changed = false;
        Ok(Window {
            connection,
            queue,
            state,
            surface,
            presentation,
            toplevel,
            fullscreen: false,
        })
    }

    pub fn endpoint(&self) -> Endpoint {
        Endpoint {
            backend: self.connection.backend(),
            surface: self.surface.clone(),
            queue: self.queue.handle(),
            presentation: self.presentation.clone(),
        }
    }

    pub fn clock(&self) -> Option<u32> {
        self.state.clock
    }

    pub fn visible(&self) -> bool {
        self.state.visible()
    }

    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        if on {
            self.toplevel.set_fullscreen(None);
        } else {
            self.toplevel.unset_fullscreen();
        }
        self.fullscreen = on;
    }

    pub fn size(&self) -> (u32, u32) {
        self.state.size
    }

    pub fn focused(&self) -> bool {
        self.state.focused
    }

    pub fn pointer_locked(&self) -> bool {
        self.state.captured
    }

    pub fn can_lock_pointer(&self) -> bool {
        self.state.can_lock_pointer()
    }

    pub fn lock_pointer(&mut self, lock: bool) {
        if lock && self.can_lock_pointer() {
            if self.state.locked.is_none()
                && let (Some(constraints), Some(pointer)) =
                    (&self.state.constraints, &self.state.pointer)
            {
                self.state.locked = Some(constraints.lock_pointer(
                    &self.surface,
                    pointer,
                    None,
                    zwp_pointer_constraints_v1::Lifetime::Persistent,
                    &self.queue.handle(),
                    (),
                ));
            }
        } else {
            self.state.unlock();
        }
    }

    pub fn pump(
        &mut self,
        worker: BorrowedFd<'_>,
        external: Option<BorrowedFd<'_>>,
        wait: bool,
    ) -> Result<Events, Error> {
        let pending = self
            .queue
            .dispatch_pending(&mut self.state)
            .map_err(wayland)?;
        let wait = wait && pending == 0 && self.state.events.input.is_empty();
        if let Some(guard) = self.queue.prepare_read() {
            let fd = guard.connection_fd();
            let mut flags = PollFlags::IN;
            match self.queue.flush() {
                Ok(()) => {}
                Err(e) if blocked(&e) => flags |= PollFlags::OUT,
                Err(e) => return Err(wayland(e)),
            }
            let user = external.unwrap_or(worker);
            let mut fds = [
                PollFd::new(&fd, flags),
                PollFd::new(&worker, PollFlags::IN),
                PollFd::new(&user, PollFlags::IN),
            ];
            let count = if external.is_some() { 3 } else { 2 };
            let zero = Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            match poll(&mut fds[..count], (!wait).then_some(&zero)) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(wayland(e)),
            }
            if fds[0]
                .revents()
                .intersects(PollFlags::IN | PollFlags::HUP | PollFlags::ERR)
                && let Err(e) = guard.read()
                && !blocked(&e)
            {
                return Err(wayland(e));
            }
        }
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(wayland)?;
        Ok(std::mem::take(&mut self.state.events))
    }
}

impl State {
    fn bind(
        &mut self,
        registry: &wl_registry::WlRegistry,
        qh: &QueueHandle<Self>,
        name: u32,
        interface: &str,
        version: u32,
    ) {
        match interface {
            "wl_output" => {
                self.outputs
                    .insert(name, registry.bind(name, version.min(4), qh, name));
            }
            "wl_seat" if self.seat.is_none() => {
                self.seat = Some((name, registry.bind(name, version.min(7), qh, ())))
            }
            _ => {}
        }
    }

    fn visible(&self) -> bool {
        !self.suspended
            && (!self.mapped || !self.entered.is_empty())
            && self.size.0 > 0
            && self.size.1 > 0
    }

    fn can_lock_pointer(&self) -> bool {
        self.constraints.is_some() && self.relative.is_some()
    }

    fn unlock(&mut self) {
        if let Some(locked) = self.locked.take() {
            locked.destroy();
        }
        self.captured = false;
    }

    fn release_pointer(&mut self) {
        self.unlock();
        if let Some(p) = self.relative.take() {
            p.destroy();
        }
        if let Some(p) = self.pointer.take()
            && p.version() >= 3
        {
            p.release();
        }
        self.last_pointer = None;
    }

    fn release_keyboard(&mut self) {
        if let Some(k) = self.keyboard.take()
            && k.version() >= 3
        {
            k.release();
        }
        self.held.clear();
        if self.focused {
            self.focused = false;
            self.events
                .input
                .push(HostEvent::Window(WindowEvent::Focus(false)));
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => state.bind(registry, qh, name, &interface, version),
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(output) = state.outputs.remove(&name) {
                    if output.version() >= 3 {
                        output.release();
                    }
                    state.events.changed |= state.entered.remove(&name);
                }
                if state.seat.as_ref().is_some_and(|(id, _)| *id == name) {
                    state.release_pointer();
                    state.release_keyboard();
                    if let Some((_, seat)) = state.seat.take()
                        && seat.version() >= 5
                    {
                        seat.release();
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for State {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.entered.contains(name)
            && matches!(
                event,
                wl_output::Event::Mode { .. } | wl_output::Event::Scale { .. }
            )
        {
            state.events.changed = true;
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_surface::Event::Enter { output } => {
                if let Some(&name) = output.data::<u32>() {
                    state.mapped = true;
                    state.events.changed |= state.entered.insert(name);
                }
            }
            wl_surface::Event::Leave { output } => {
                if let Some(name) = output.data::<u32>() {
                    state.events.changed |= state.entered.remove(name);
                }
            }
            wl_surface::Event::PreferredBufferScale { .. }
            | wl_surface::Event::PreferredBufferTransform { .. } => state.events.changed = true,
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Callback> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        callback: &Callback,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.events.callbacks.push(*callback);
    }
}

impl Dispatch<wp_presentation::WpPresentation, ()> for State {
    fn event(
        state: &mut Self,
        _: &wp_presentation::WpPresentation,
        event: wp_presentation::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_presentation::Event::ClockId { clk_id } = event {
            state.clock = Some(clk_id);
        }
    }
}

fn present_time(
    clock: Option<u32>,
    frame: u64,
    event: wp_presentation_feedback::Event,
) -> Option<Feedback> {
    use wp_presentation_feedback::{Event, Kind};
    let mut t = PresentTime::new(frame, TimeDomain::Monotonic, TimingSource::Compositor);
    let mut sample_ns = None;
    match event {
        Event::Presented {
            tv_sec_hi,
            tv_sec_lo,
            tv_nsec,
            refresh,
            flags,
            ..
        } => {
            if clock.is_some() && tv_nsec < 1_000_000_000 {
                let secs = (u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo);
                sample_ns = secs
                    .checked_mul(1_000_000_000)
                    .and_then(|base| base.checked_add(u64::from(tv_nsec)))
                    .filter(|n| *n > 0);
                if clock == Some(1) {
                    t.first_pixel_out_ns = sample_ns;
                }
            }
            t.refresh_ns = (refresh != 0).then_some(u64::from(refresh));
            if let WEnum::Value(flags) = flags {
                t.flags = PresentFlags {
                    vsync: flags.contains(Kind::Vsync),
                    hw_clock: flags.contains(Kind::HwClock),
                    hw_completion: flags.contains(Kind::HwCompletion),
                    zero_copy: flags.contains(Kind::ZeroCopy),
                };
            }
        }
        Event::Discarded => t.discarded = true,
        _ => return None,
    }
    Some(Feedback { time: t, sample_ns })
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, u64> for State {
    fn event(
        state: &mut Self,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        frame: &u64,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(t) = present_time(state.clock, *frame, event) {
            state.events.feedback.push(t);
        }
    }
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.configured = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                let has = |s: xdg_toplevel::State| {
                    states
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|b| u32::from_ne_bytes(*b) == s as u32)
                };
                let suspended = has(xdg_toplevel::State::Suspended);
                let fullscreen = has(xdg_toplevel::State::Fullscreen);
                let fallback = if fullscreen {
                    state.size
                } else {
                    state.windowed_size
                };
                let size = (
                    u32::try_from(width)
                        .ok()
                        .filter(|w| *w != 0)
                        .unwrap_or(fallback.0),
                    u32::try_from(height)
                        .ok()
                        .filter(|h| *h != 0)
                        .unwrap_or(fallback.1),
                );
                if !fullscreen && !suspended {
                    state.windowed_size = size;
                }
                state.events.changed |= state.size != size
                    || state.suspended != suspended
                    || state.fullscreen != fullscreen;
                state.size = size;
                state.suspended = suspended;
                state.fullscreen = fullscreen;
            }
            xdg_toplevel::Event::Close => state
                .events
                .input
                .push(HostEvent::Window(WindowEvent::Quit)),
            _ => {}
        }
    }
}

mod input;

#[cfg(test)]
mod tests {
    use super::*;
    use wp_presentation_feedback::{Event, Kind};

    #[test]
    fn only_matching_clocks_supply_timestamps_and_discards_have_no_pixel() {
        let shown = || Event::Presented {
            tv_sec_hi: 0,
            tv_sec_lo: 2,
            tv_nsec: 3,
            refresh: 0,
            seq_hi: 0,
            seq_lo: 1,
            flags: WEnum::Value(Kind::Vsync | Kind::HwCompletion),
        };
        let observed = present_time(Some(1), 8, shown()).unwrap().time;
        assert_eq!(observed.first_pixel_out_ns, Some(2_000_000_003));
        assert_eq!(observed.source, TimingSource::Compositor);
        assert!(observed.flags.vsync && observed.flags.hw_completion);
        assert_eq!(observed.refresh_ns, None);
        let raw = present_time(Some(4), 8, shown()).unwrap();
        assert_eq!(raw.time.first_pixel_out_ns, None);
        assert_eq!(raw.sample_ns, Some(2_000_000_003));
        let lost = present_time(Some(1), 9, Event::Discarded).unwrap().time;
        assert!(lost.discarded && lost.first_pixel_out_ns.is_none() && lost.ordered(None));
    }

    #[test]
    fn output_changes_and_suspension_do_not_turn_focus_into_visibility() {
        let mut state = State {
            size: (320, 200),
            ..Default::default()
        };
        assert!(state.visible());
        state.mapped = true;
        assert!(!state.visible());
        state.entered.insert(1);
        assert!(state.visible());
        state.suspended = true;
        assert!(!state.visible());
        state.suspended = false;
        state.size = (0, 200);
        assert!(!state.visible());
    }
}
