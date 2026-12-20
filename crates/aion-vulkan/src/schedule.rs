use crate::window::Callback;
use aion_present::display::{Driver, Plan, Ticket, VSync};

#[derive(Debug)]
pub(crate) enum Step {
    Configure((u32, u32), VSync),
    Acquire(Ticket, u64),
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Free,
    Configuring(Ticket),
    Acquiring { ticket: Ticket, signalled: bool },
    Waiting(Ticket),
    Acquired(Option<u64>),
    Presenting,
}

pub(crate) struct Schedule {
    pub driver: Driver,
    phase: Phase,
    attempt: u64,
    pub latest: u64,
    last_shown: u64,
}

impl Schedule {
    pub fn new(request: VSync) -> Self {
        Self {
            driver: Driver::new(request),
            phase: Phase::Free,
            attempt: 0,
            latest: 0,
            last_shown: 0,
        }
    }

    pub fn next(&mut self, size: (u32, u32)) -> Option<Step> {
        let ticket = self.driver.ticket();
        if !self.driver.needs_redraw() {
            return None;
        }
        match self.phase {
            Phase::Configuring(_) | Phase::Acquiring { .. } | Phase::Presenting => return None,
            Phase::Waiting(previous) if ticket == previous => return None,
            _ => {}
        }
        if self.driver.status().pending {
            self.phase = Phase::Configuring(ticket);
            return Some(Step::Configure(size, self.driver.status().requested));
        }
        if !self.driver.ready() || matches!(self.phase, Phase::Acquired(_)) {
            return None;
        }
        self.attempt = self.attempt.wrapping_add(1);
        self.phase = Phase::Acquiring {
            ticket,
            signalled: false,
        };
        Some(Step::Acquire(ticket, self.attempt))
    }

    pub fn configured(&mut self, plan: Plan) -> bool {
        let Phase::Configuring(ticket) = self.phase else {
            unreachable!("configuration reply")
        };
        self.phase = Phase::Free;
        if ticket != self.driver.ticket() || !self.driver.apply(plan, None) {
            return false;
        }
        self.last_shown = self.latest;
        self.driver.grant(self.driver.ticket());
        true
    }

    pub fn shown(&mut self, frame: u64, refresh_ns: Option<u64>) -> bool {
        if self.driver.status().pending || frame <= self.last_shown {
            return false;
        }
        self.last_shown = frame;
        self.driver.refresh(refresh_ns);
        self.wake_capacity();
        true
    }

    pub fn capacity(&mut self, available: bool, span: Option<u64>) {
        let Phase::Acquiring { ticket, signalled } = self.phase else {
            unreachable!("image reply")
        };
        self.phase = if ticket != self.driver.ticket() {
            Phase::Free
        } else if available {
            Phase::Acquired(span)
        } else if signalled {
            Phase::Free
        } else {
            self.driver.defer();
            Phase::Waiting(ticket)
        };
    }

    pub fn callback(&mut self, callback: Callback) {
        match callback {
            Callback::Display(ticket) => {
                self.driver.grant(ticket);
            }
            Callback::Capacity(ticket, attempt)
                if attempt == self.attempt && ticket == self.driver.ticket() =>
            {
                self.wake_capacity()
            }
            Callback::Capacity(..) => {}
        }
    }

    fn wake_capacity(&mut self) {
        match &mut self.phase {
            Phase::Acquiring { signalled, .. } => *signalled = true,
            Phase::Waiting(_) => self.phase = Phase::Free,
            _ => {}
        }
    }

    pub fn ready(&self) -> bool {
        matches!(self.phase, Phase::Acquired(_)) && self.driver.ready()
    }

    pub fn submit(&mut self) -> (u64, Option<u64>) {
        let Phase::Acquired(span) = self.phase else {
            unreachable!("reserved image")
        };
        self.latest = self.driver.begin().expect("ready opportunity").get();
        self.phase = Phase::Presenting;
        (self.latest, span)
    }

    pub fn retire(&mut self, reconfigure: bool) {
        self.phase = Phase::Free;
        if reconfigure {
            self.driver.invalidate();
        }
    }

    pub fn dormant(&mut self) {
        let Phase::Configuring(ticket) = self.phase else {
            unreachable!("extent reply")
        };
        self.phase = Phase::Waiting(ticket);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_present::display::{Offers, resolve};

    fn plan(request: VSync) -> Plan {
        resolve(
            request,
            &Offers::Wayland {
                immediate: true,
                mailbox: true,
                callbacks: true,
            },
        )
    }

    fn setup(request: VSync) -> Schedule {
        let mut s = Schedule::new(request);
        assert!(matches!(s.next((10, 10)), Some(Step::Configure(_, _))));
        assert!(s.configured(plan(request)));
        s
    }

    fn acquire(s: &mut Schedule) -> Callback {
        let Some(Step::Acquire(ticket, n)) = s.next((10, 10)) else {
            panic!("acquire")
        };
        Callback::Capacity(ticket, n)
    }

    #[test]
    fn withheld_images_wait_for_one_capacity_wake_and_encode_the_latest_scene() {
        for request in [VSync::Off, VSync::On] {
            let mut s = setup(request);
            let wake = acquire(&mut s);
            s.capacity(false, None);
            for _ in 0..10 {
                s.driver.request_redraw();
                assert!(s.next((10, 10)).is_none() && !s.ready());
            }
            s.callback(wake);
            let next = acquire(&mut s);
            s.callback(wake);
            s.capacity(false, None);
            assert!(s.next((10, 10)).is_none());
            s.callback(next);
            let early = acquire(&mut s);
            s.callback(early);
            s.capacity(false, None);
            acquire(&mut s);
            s.capacity(true, Some(12));
            assert!(s.ready());
            assert_eq!(s.submit(), (1, Some(12)));
            assert!(!s.ready());
            s.retire(false);
            assert!(s.next((10, 10)).is_none());
        }
    }

    #[test]
    fn a_presented_frame_releases_capacity_without_a_second_surface_callback() {
        for before_reply in [false, true] {
            let mut s = setup(VSync::Off);
            acquire(&mut s);
            s.capacity(true, None);
            let (frame, _) = s.submit();
            s.retire(false);
            s.driver.request_redraw();
            let stale = acquire(&mut s);
            if before_reply {
                assert!(s.shown(frame, Some(16_666_666)));
                s.capacity(false, None);
            } else {
                s.capacity(false, None);
                assert!(s.shown(frame, Some(16_666_666)));
            }
            let current = acquire(&mut s);
            s.capacity(false, None);
            s.callback(stale);
            assert!(!s.shown(frame, None));
            assert!(s.next((10, 10)).is_none());
            s.callback(current);
            acquire(&mut s);
        }
    }

    #[test]
    fn stale_acquisition_and_configuration_are_retired_before_new_work() {
        let mut s = setup(VSync::Off);
        let wake = acquire(&mut s);
        s.driver.set_vsync(VSync::On);
        s.driver.set_vsync(VSync::Off);
        s.driver.set_vsync(VSync::On);
        s.capacity(true, None);
        assert!(!s.ready());
        assert!(matches!(
            s.next((30, 20)),
            Some(Step::Configure((30, 20), VSync::On))
        ));
        s.driver.invalidate();
        assert!(!s.configured(plan(VSync::On)));
        s.callback(wake);
        assert!(matches!(
            s.next((40, 20)),
            Some(Step::Configure((40, 20), VSync::On))
        ));
        assert!(s.configured(plan(VSync::On)));
        assert!(s.driver.ready());
        acquire(&mut s);
        s.capacity(true, None);
        s.submit();
        let shown = Callback::Display(s.driver.ticket());
        s.driver.request_redraw();
        s.retire(false);
        assert!(s.next((40, 20)).is_none());
        s.callback(shown);
        acquire(&mut s);
        s.capacity(true, None);
        s.submit();
        s.retire(false);
        s.driver.request_redraw();
        s.callback(shown);
        assert!(s.next((40, 20)).is_none());
    }

    #[test]
    fn late_feedback_cannot_restore_a_previous_refresh_period() {
        let mut s = setup(VSync::Off);
        for _ in 0..3 {
            s.driver.request_redraw();
            acquire(&mut s);
            s.capacity(true, None);
            s.submit();
            s.retire(false);
        }
        assert!(s.shown(2, Some(12)));
        assert!(!s.shown(1, Some(15)));
        assert_eq!(
            s.driver.status().active.as_ref().unwrap().refresh_ns,
            Some(12)
        );
        s.driver.invalidate();
        assert!(!s.shown(3, Some(13)));
        assert!(s.next((10, 10)).is_some());
        assert!(s.configured(plan(VSync::Off)));
        assert!(!s.shown(3, Some(13)));
        assert_eq!(s.driver.status().active.as_ref().unwrap().refresh_ns, None);
    }

    #[test]
    fn hiding_and_recovery_preserve_the_request_and_require_fresh_images() {
        let mut s = setup(VSync::On);
        acquire(&mut s);
        s.capacity(true, None);
        s.submit();
        let stale = Callback::Display(s.driver.ticket());
        s.driver.set_visible(false);
        s.retire(true);
        assert!(s.next((40, 20)).is_none());
        s.driver.set_visible(true);
        assert!(matches!(
            s.next((40, 20)),
            Some(Step::Configure(_, VSync::On))
        ));
        s.dormant();
        s.callback(stale);
        assert!(s.next((40, 20)).is_none());
        s.driver.invalidate();
        assert!(s.next((40, 20)).is_some());
        s.configured(plan(VSync::On));
        acquire(&mut s);
        s.capacity(true, None);
        assert_eq!(s.submit().0, 2);
    }
}
