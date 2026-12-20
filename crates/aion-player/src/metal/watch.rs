use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;
use std::io;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::thread;

pub(super) fn watching<T>(
    external: Option<BorrowedFd<'_>>,
    wake: impl FnOnce() + Send,
    block: impl FnOnce() -> T,
) -> io::Result<T> {
    let Some(fd) = external else {
        return Ok(block());
    };
    let (stop, stopped) = UnixStream::pair()?;
    thread::scope(|scope| {
        let watcher = thread::Builder::new()
            .name("aion-player control".into())
            .spawn_scoped(scope, move || -> io::Result<()> {
                let mut sources = [
                    PollFd::new(&fd, PollFlags::IN),
                    PollFd::new(&stopped, PollFlags::IN),
                ];
                while let Err(error) = poll(&mut sources, None) {
                    if error != Errno::INTR {
                        return Err(error.into());
                    }
                }
                if !sources[0].revents().is_empty() {
                    wake();
                }
                Ok(())
            })?;
        let value = block();
        drop(stop);
        watcher
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
        Ok(value)
    })
}

#[cfg(test)]
mod tests {
    use super::watching;
    use std::io::{Read, Write};
    use std::os::fd::AsFd;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{self, TryRecvError};

    #[test]
    fn unread_control_input_ends_every_wait_until_it_is_read() {
        let (mut control, mut watched) = UnixStream::pair().unwrap();
        for round in 0..2 {
            let (woke, heard) = mpsc::channel();
            let woken = watching(
                Some(watched.as_fd()),
                move || woke.send(()).unwrap(),
                || {
                    if round == 0 {
                        control.write_all(b"x").unwrap();
                    }
                    heard.recv().is_ok()
                },
            )
            .unwrap();
            assert!(woken, "round {round}");
        }
        let mut byte = [0];
        watched.read_exact(&mut byte).unwrap();
        let (woke, heard) = mpsc::channel();
        let value = watching(Some(watched.as_fd()), move || woke.send(()).unwrap(), || 7).unwrap();
        assert_eq!((value, byte), (7, *b"x"));
        assert_eq!(heard.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn a_wait_without_a_control_fd_only_blocks() {
        assert_eq!(
            watching(None, || panic!("nothing to watch"), || 3).unwrap(),
            3
        );
    }
}
