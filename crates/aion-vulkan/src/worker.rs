use crate::diagnostics::Diagnostics;
use crate::render::{Configuration, Renderer, Submission};
use crate::window::Endpoint;
use crate::{Error, Lighting, Target, Vertex};
use aion_present::{
    FrameTime,
    display::{Ticket, VSync},
};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

pub(crate) enum Command {
    Configure((u32, u32), VSync),
    Acquire(Ticket, u64),
    Submit(Target, u64, Ticket),
}

pub(crate) enum Reply {
    Configured(Configuration),
    Image {
        available: bool,
        span: Option<u64>,
        timing: Option<FrameTime>,
    },
    Submitted(Submission, Target),
    Lost(Error),
    Reconfigure,
    Dormant,
}

struct Backend {
    renderer: Option<Renderer>,
    endpoint: Endpoint,
    mesh: Vec<Vertex>,
    lighting: Lighting,
    diagnostics: Diagnostics,
    recovering: bool,
}

impl Backend {
    fn run(&mut self, command: Command) -> Result<Reply, Error> {
        if self.renderer.is_none() {
            self.renderer = Some(Renderer::new(
                &self.endpoint,
                &self.mesh,
                self.lighting,
                self.diagnostics,
            )?);
        }
        let renderer = self.renderer.as_mut().expect("worker owns the renderer");
        match command {
            Command::Configure(size, request) => {
                Ok(Reply::Configured(renderer.configure(size, request)?))
            }
            Command::Acquire(ticket, attempt) => {
                let (available, span, timing) = renderer.acquire()?;
                if !available {
                    self.endpoint.capacity(ticket, attempt);
                }
                Ok(Reply::Image {
                    available,
                    span,
                    timing,
                })
            }
            Command::Submit(mut target, id, ticket) => {
                let submission = renderer.submit(&self.endpoint, &target, id, ticket)?;
                target.reset();
                self.recovering = false;
                Ok(Reply::Submitted(submission, target))
            }
        }
    }

    fn handle(&mut self, command: Command) -> Result<Reply, Error> {
        let configuring = matches!(command, Command::Configure(..));
        match self.run(command) {
            Err(Error::NoExtent) => Ok(Reply::Dormant),
            Err(Error::OutOfDate) if configuring => Ok(Reply::Dormant),
            Err(Error::OutOfDate) => Ok(Reply::Reconfigure),
            Err(e @ (Error::DeviceLost | Error::SurfaceLost)) if !self.recovering => {
                self.renderer = None;
                self.recovering = true;
                Ok(Reply::Lost(e))
            }
            result => result,
        }
    }
}

pub(crate) struct Worker {
    commands: Option<Sender<Command>>,
    pub wake: UnixStream,
    replies: Receiver<Result<Reply, Error>>,
    thread: Option<JoinHandle<()>>,
    pending: bool,
}

impl Worker {
    pub fn open(
        endpoint: Endpoint,
        mesh: Vec<Vertex>,
        lighting: Lighting,
        diagnostics: Diagnostics,
    ) -> Result<Self, Error> {
        Self::spawn(move || {
            let mut backend = Backend {
                renderer: None,
                endpoint,
                mesh,
                lighting,
                diagnostics,
                recovering: false,
            };
            move |cmd| backend.handle(cmd)
        })
    }

    fn spawn<F: FnMut(Command) -> Result<Reply, Error>>(
        create: impl FnOnce() -> F + Send + 'static,
    ) -> Result<Self, Error> {
        let (commands, receive) = mpsc::channel();
        let (send, replies) = mpsc::channel();
        let (wake, mut notify) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        let thread = thread::Builder::new()
            .name("aion-vulkan".to_owned())
            .spawn(move || {
                let mut handle = create();
                for command in receive {
                    if send.send(handle(command)).is_err() || notify.write_all(&[1]).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            commands: Some(commands),
            wake,
            replies,
            thread: Some(thread),
            pending: false,
        })
    }

    pub fn send(&mut self, command: Command) -> Result<(), Error> {
        assert!(!self.pending);
        self.commands
            .as_ref()
            .expect("open worker")
            .send(command)
            .map_err(|_| Error::Worker)?;
        self.pending = true;
        Ok(())
    }

    pub fn receive(&mut self) -> Result<Option<Reply>, Error> {
        match self.wake.read(&mut [0]) {
            Ok(0) => Err(Error::Worker),
            Ok(_) => {
                self.pending = false;
                self.replies
                    .try_recv()
                    .map_err(|_| Error::Worker)?
                    .map(Some)
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.commands.take();
        if !self.pending
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_present::display::Driver;
    use rustix::event::{PollFd, PollFlags, poll};

    #[test]
    fn a_withheld_image_cannot_block_input_service_or_quit() {
        let (entered, running) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let mut worker = Worker::spawn(move || {
            move |command| {
                assert!(matches!(command, Command::Acquire(..)));
                entered.send(()).unwrap();
                blocked.recv().unwrap();
                Ok(Reply::Reconfigure)
            }
        })
        .unwrap();
        let ticket = Driver::new(VSync::Off).ticket();
        worker.send(Command::Acquire(ticket, 1)).unwrap();
        running.recv().unwrap();
        assert!(worker.receive().unwrap().is_none());
        let (input, mut keyboard) = UnixStream::pair().unwrap();
        keyboard.write_all(&[1]).unwrap();
        let mut fds = [
            PollFd::new(&worker.wake, PollFlags::IN),
            PollFd::new(&input, PollFlags::IN),
        ];
        assert_eq!(poll(&mut fds, None).unwrap(), 1);
        assert!(fds[1].revents().contains(PollFlags::IN));
        drop(worker);
        release.send(()).unwrap();
    }
}
