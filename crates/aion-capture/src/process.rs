use anyhow::{Context, Result, bail, ensure};
use nix::{
    errno::Errno,
    sys::signal::{Signal, kill, killpg},
    unistd::Pid,
};
use std::{
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio},
    sync::Mutex,
};

fn pid(id: u64) -> Result<Pid> {
    let raw = i32::try_from(id)
        .ok()
        .filter(|&raw| raw > 1)
        .with_context(|| format!("{id} is not a process ID that can be signalled"))?;
    Ok(Pid::from_raw(raw))
}

pub(crate) fn interrupt(owner: u64) -> Result<bool> {
    match kill(pid(owner)?, Signal::SIGTERM) {
        Ok(()) => Ok(true),
        Err(Errno::ESRCH) => Ok(false),
        Err(error) => Err(error).context("cannot signal the capture owner"),
    }
}

#[cfg(target_os = "linux")]
fn exited(child: Pid) -> Result<()> {
    use nix::sys::wait::{Id, WaitPidFlag, waitid};
    loop {
        match waitid(Id::Pid(child), WaitPidFlag::WEXITED | WaitPidFlag::WNOWAIT) {
            Err(Errno::EINTR) => {}
            done => return done.map(drop).context("cannot wait for a worker"),
        }
    }
}

#[cfg(target_os = "macos")]
fn exited(child: Pid) -> Result<()> {
    use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
    let queue = Kqueue::new().context("cannot watch a worker")?;
    let watch = KEvent::new(
        child.as_raw() as usize,
        EventFilter::EVFILT_PROC,
        EvFlags::EV_ADD | EvFlags::EV_ONESHOT,
        FilterFlag::NOTE_EXIT,
        0,
        0,
    );
    let mut fired = [watch];
    loop {
        match queue.kevent(&[watch], &mut fired, None) {
            Err(Errno::EINTR) => {}
            done => {
                done.context("cannot wait for a worker")?;
                let gone = !fired[0].flags().contains(EvFlags::EV_ERROR)
                    || fired[0].data() == Errno::ESRCH as isize;
                ensure!(
                    gone,
                    "cannot wait for a worker: {}",
                    Errno::from_raw(fired[0].data() as i32)
                );
                return Ok(());
            }
        }
    }
}

#[derive(Default)]
struct Live {
    cancelled: bool,
    pids: Vec<u32>,
}

#[derive(Default)]
pub(crate) struct Workers(Mutex<Live>);

impl Workers {
    pub(crate) fn cancel(&self) {
        let mut live = self.0.lock().unwrap();
        live.cancelled = true;
        for &id in &live.pids {
            if let Ok(group) = pid(id.into()) {
                let _ = killpg(group, Signal::SIGKILL);
            }
        }
    }

    pub(crate) fn cancelled(&self) -> bool {
        self.0.lock().unwrap().cancelled
    }

    fn forget(&self, id: u32) {
        self.0.lock().unwrap().pids.retain(|&live| live != id);
    }

    pub(crate) fn spawn(
        &self,
        cmd: &mut Command,
        pipe_in: bool,
        pipe_out: bool,
    ) -> Result<Worker<'_>> {
        let label = cmd.get_program().to_string_lossy().into_owned();
        cmd.process_group(0)
            .stdin(if pipe_in {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(if pipe_out {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::inherit());
        let mut live = self.0.lock().unwrap();
        ensure!(!live.cancelled, "capture cancelled");
        let mut child = cmd
            .spawn()
            .with_context(|| format!("cannot start {label}. Check the project setup and PATH"))?;
        live.pids.push(child.id());
        drop(live);
        Ok(Worker {
            workers: self,
            input: child.stdin.take(),
            output: child.stdout.take(),
            child,
            reaped: false,
            label,
        })
    }

    pub(crate) fn output(&self, cmd: &mut Command, limit: usize) -> Result<Vec<u8>> {
        let mut worker = self.spawn(cmd, false, true)?;
        let mut buf = Vec::new();
        worker
            .output
            .take()
            .unwrap()
            .take(limit as u64 + 1)
            .read_to_end(&mut buf)?;
        if buf.len() > limit {
            bail!(
                "{} exceeded its {}-byte response limit",
                worker.label,
                limit
            )
        }
        worker.finish()?;
        Ok(buf)
    }

    pub(crate) fn execute(&self, cmd: &mut Command) -> Result<()> {
        self.spawn(cmd, false, false)?.finish()
    }
}

pub(crate) struct Worker<'a> {
    workers: &'a Workers,
    child: Child,
    reaped: bool,
    pub input: Option<ChildStdin>,
    pub output: Option<ChildStdout>,
    label: String,
}
impl Worker<'_> {
    fn reap(&mut self) -> Result<ExitStatus> {
        let id = self.child.id();
        exited(pid(id.into())?)?;
        self.workers.forget(id);
        self.reaped = true;
        Ok(self.child.wait()?)
    }
    pub fn finish(&mut self) -> Result<()> {
        drop(self.input.take());
        drop(self.output.take());
        let status = self.reap()?;
        ensure!(
            status.success(),
            "{} exited with {status}. See diagnostics on stderr",
            self.label
        );
        Ok(())
    }
    pub fn send(&mut self, value: &impl serde::Serialize) -> Result<()> {
        let w = self.input.as_mut().context("closed worker input")?;
        serde_json::to_writer(&mut *w, value)?;
        w.write_all(b"\n")?;
        w.flush()?;
        Ok(())
    }
}
impl Drop for Worker<'_> {
    fn drop(&mut self) {
        drop(self.input.take());
        drop(self.output.take());
        if self.reaped {
            return;
        }
        let id = self.child.id();
        if let Ok(group) = pid(id.into()) {
            let _ = killpg(group, Signal::SIGKILL);
        }
        self.workers.forget(id);
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn shell(script: &str) -> Command {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]);
        cmd
    }

    #[test]
    fn workers_report_their_exit_and_cancelling_kills_the_live_ones() {
        let workers = Workers::default();
        workers.execute(&mut shell("exit 0")).unwrap();
        let failed = workers
            .execute(&mut shell("exit 3"))
            .unwrap_err()
            .to_string();
        assert!(failed.contains("exit status: 3"), "{failed}");
        assert_eq!(
            workers.output(&mut shell("printf ready"), 5).unwrap(),
            b"ready"
        );
        assert!(workers.output(&mut shell("printf toolong"), 5).is_err());
        assert!(workers.0.lock().unwrap().pids.is_empty());
        let mut blocked = workers.spawn(&mut Command::new("cat"), true, true).unwrap();
        let mut reader = blocked.output.take().unwrap();
        workers.cancel();
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty());
        assert!(blocked.finish().is_err());
        let refused = workers
            .spawn(&mut shell("exit 0"), false, false)
            .err()
            .unwrap();
        assert_eq!(refused.to_string(), "capture cancelled");
        assert!(workers.0.lock().unwrap().pids.is_empty());
    }

    #[test]
    fn cancelling_one_capture_leaves_another_free_to_start_workers() {
        let cancelled = Workers::default();
        cancelled.cancel();
        assert!(cancelled.cancelled());
        let running = Workers::default();
        assert!(!running.cancelled());
        running.execute(&mut shell("exit 0")).unwrap();
    }

    #[test]
    fn owner_ids_that_signal_a_group_or_init_are_refused() {
        for id in [0, 1, 4_294_967_295, u64::MAX] {
            let refused = pid(id).unwrap_err().to_string();
            assert_eq!(
                refused,
                format!("{id} is not a process ID that can be signalled")
            );
        }
        assert_eq!(pid(2).unwrap(), Pid::from_raw(2));
    }

    #[test]
    fn an_exited_worker_keeps_its_process_until_it_leaves_the_live_list() {
        let workers = Workers::default();
        let mut worker = workers
            .spawn(&mut Command::new("cat"), true, false)
            .unwrap();
        let id = worker.child.id();
        let child = pid(id.into()).unwrap();
        let live = workers.0.lock().unwrap();
        thread::scope(|scope| {
            let reaper = scope.spawn(|| worker.finish());
            exited(child).unwrap();
            let state = Command::new("ps")
                .args(["-o", "stat=", "-p", &id.to_string()])
                .output()
                .unwrap();
            let state = String::from_utf8_lossy(&state.stdout);
            assert!(live.pids.contains(&id));
            assert!(state.trim().starts_with('Z'), "{state:?}");
            drop(live);
            reaper.join().unwrap().unwrap();
        });
    }
}
