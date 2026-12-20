use super::super::*;
use aion_present::{PresentTime, TimeDomain, TimingSource};
use block2::RcBlock;
use objc2_metal::MTLDrawable;
use std::{ptr::NonNull, sync::Arc};

#[derive(Clone, Debug, Default)]
pub struct FrameReport {
    pub submitted: u64,
    pub last_submission: u64,
    pub presented: u64,
    pub discarded: u64,
    pub last_acquire_ns: Option<u64>,
    pub last_feedback: Option<PresentTime>,
}

#[derive(Default)]
pub(super) struct Feedback {
    report: Arc<Mutex<FrameReport>>,
}

impl Feedback {
    pub(super) fn report(&self) -> FrameReport {
        self.report
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn submitted(&self, frame: u64, acquire_ns: Option<u64>) {
        let mut report = self.report.lock().unwrap_or_else(PoisonError::into_inner);
        report.submitted += 1;
        report.last_submission = frame;
        report.last_acquire_ns = acquire_ns;
    }

    pub(super) fn observe(
        &self,
        drawable: &ProtocolObject<dyn CAMetalDrawable>,
        frame: u64,
        refresh_ns: Option<u64>,
    ) {
        let report = self.report.clone();
        let callback = RcBlock::new(move |ptr: NonNull<ProtocolObject<dyn MTLDrawable>>| {
            let when = unsafe { ptr.as_ref() }.presentedTime();
            let mut sample =
                PresentTime::new(frame, TimeDomain::MachAbsolute, TimingSource::Compositor);
            sample.refresh_ns = refresh_ns;
            let mut state = report.lock().unwrap_or_else(PoisonError::into_inner);
            if when > 0.0 {
                sample.first_pixel_out_ns = Some((when * 1e9).round() as u64);
                state.presented += 1;
            } else {
                sample.discarded = true;
                state.discarded += 1;
            }
            state.last_feedback = Some(sample);
        });
        unsafe { drawable.addPresentedHandler(RcBlock::as_ptr(&callback)) };
    }
}
