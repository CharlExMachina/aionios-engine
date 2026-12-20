use super::{Delivery, Draw, Event, History, MAX_HISTORY, Marker, PresentTime};
use anyhow::{Result, ensure};
use serde::Serialize;

const HISTORY_BUDGET: usize = MAX_HISTORY - 4096;

#[derive(Default)]
pub struct Journal {
    history: History,
    bytes: usize,
    failure: Option<anyhow::Error>,
}

impl Journal {
    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn failure(&self) -> Option<&anyhow::Error> {
        self.failure.as_ref()
    }

    pub fn fail(&mut self, error: anyhow::Error) {
        self.failure.get_or_insert(error);
    }

    fn retain<T: Serialize>(
        &mut self,
        record: T,
        entries: impl FnOnce(&mut History) -> &mut Vec<T>,
    ) {
        if self.failure.is_some() {
            return;
        }
        let save = || -> Result<()> {
            let n = serde_json::to_vec(&record)?.len() + 1;
            ensure!(
                self.bytes.saturating_add(n) <= HISTORY_BUDGET,
                "presentation history is full"
            );
            self.bytes += n;
            entries(&mut self.history).push(record);
            Ok(())
        };
        if let Err(error) = save() {
            self.fail(error);
        }
    }

    pub fn event(&mut self, event: Event) {
        self.retain(event, |h| &mut h.events);
    }
    pub fn marker(&mut self, marker: Marker) {
        self.retain(marker, |h| &mut h.markers);
    }
    pub fn feedback(&mut self, time: PresentTime) {
        if self.failure.is_some() {
            return;
        }
        let draws = &mut self.history.draws;
        let Ok(index) = draws.binary_search_by_key(&time.frame, |d| d.frame) else {
            return;
        };
        let draw = &mut draws[index];
        if draw.delivery != Delivery::Unconfirmed {
            return;
        }
        let delivery = if time.discarded {
            Delivery::Discarded
        } else {
            Delivery::Presented {
                domain: time.domain,
                time_ns: time.first_pixel_out_ns,
            }
        };
        let mut save = || -> Result<()> {
            let base = self.bytes - serde_json::to_vec(&draw.delivery)?.len();
            let size = base + serde_json::to_vec(&delivery)?.len();
            ensure!(size <= HISTORY_BUDGET, "presentation history is full");
            self.bytes = size;
            draw.delivery = delivery;
            Ok(())
        };
        if let Err(error) = save() {
            self.fail(error);
        }
    }

    pub fn draw(&mut self, draw: Draw, through_us: u64) {
        self.retain(draw, |h| &mut h.draws);
        if self.failure.is_none() {
            self.history.through_us = Some(through_us);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::take::Action;

    #[test]
    fn the_complete_prefix_survives_exhaustion_and_growth_stops() {
        let mut log = Journal::default();
        let pause = Marker {
            tick: 3,
            action: Action::Pause { paused: true },
        };
        log.marker(pause.clone());
        log.bytes = HISTORY_BUDGET;
        log.marker(pause.clone());
        assert!(log.failure().is_some());
        log.bytes = 0;
        log.marker(pause);
        log.draw(Draw::submitted(2, 4, 200), 300);
        assert_eq!(log.history().markers.len(), 1);
        assert!(log.history().draws.is_empty());
        assert!(log.history().through_us.is_none());
    }
}
