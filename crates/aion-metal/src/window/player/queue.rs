use super::super::*;
use aion_present::display::Ticket;
use objc2::Message;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

struct Source(Retained<CAMetalLayer>);
unsafe impl Send for Source {}

struct Transfer(Raw<dyn CAMetalDrawable>);
unsafe impl Send for Transfer {}

impl Source {
    fn acquire(self) -> Result<Transfer> {
        objc2::rc::autoreleasepool(|_| self.0.nextDrawable())
            .map(Transfer)
            .ok_or_else(|| anyhow::anyhow!("Metal failed to allocate a drawable"))
    }
}

struct Answer {
    ticket: Ticket,
    drawable: Result<Transfer>,
    acquire_ns: u64,
}

pub(super) struct Queue {
    queue: DispatchRetained<DispatchQueue>,
    request: Option<Receiver<Answer>>,
    answer: Option<Answer>,
}

impl Queue {
    pub(super) fn new() -> Self {
        Self {
            queue: DispatchQueue::new("aionios.metal.acquire", None),
            request: None,
            answer: None,
        }
    }

    pub(super) fn poll(&mut self) -> Result<bool> {
        if let Some(receiver) = &self.request {
            match receiver.try_recv() {
                Ok(answer) => {
                    self.answer = Some(answer);
                    self.request = None;
                }
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => anyhow::bail!("Metal acquisition worker exited"),
            }
        }
        Ok(true)
    }

    pub(super) fn take(
        &mut self,
        ticket: Ticket,
    ) -> Result<Option<(Raw<dyn CAMetalDrawable>, u64)>> {
        if let Some(answer) = self.answer.take()
            && answer.ticket == ticket
        {
            return Ok(Some((answer.drawable?.0, answer.acquire_ns)));
        }
        Ok(None)
    }

    pub(super) fn start(&mut self, layer: &CAMetalLayer, ticket: Ticket) {
        let source = Source(layer.retain());
        let (sender, receiver) = mpsc::sync_channel(1);
        self.request = Some(receiver);
        self.queue.exec_async(move || {
            let start = Instant::now();
            let drawable = source.acquire();
            let acquire_ns = start.elapsed().as_nanos() as u64;
            if sender
                .send(Answer {
                    ticket,
                    drawable,
                    acquire_ns,
                })
                .is_ok()
            {
                DispatchQueue::main().exec_async(|| {});
            }
        });
    }
}
