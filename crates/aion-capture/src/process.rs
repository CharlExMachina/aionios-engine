use anyhow::{Context, Result, bail, ensure};
use nix::{
    sys::signal::{Signal, kill, killpg},
    unistd::Pid,
};
use std::{
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
pub(crate) static INTERRUPT: AtomicBool = AtomicBool::new(false);
static LIVE: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn pid(id: u32) -> Pid {
    Pid::from_raw(id as i32)
}

pub(crate) fn cancel() {
    let live = LIVE.lock().unwrap();
    INTERRUPT.store(true, Ordering::Relaxed);
    for &id in live.iter() {
        let _ = killpg(pid(id), Signal::SIGKILL);
    }
}

pub(crate) fn interrupt(owner: u32) -> Result<()> {
    kill(pid(owner), Signal::SIGTERM).context("cannot signal the capture owner")
}

pub(crate) struct Worker {
    child: Child,
    pub input: Option<ChildStdin>,
    pub output: Option<ChildStdout>,
    label: String,
}
impl Worker {
    pub fn spawn(cmd: &mut Command, pipe_in: bool, pipe_out: bool) -> Result<Self> {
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
        let mut live = LIVE.lock().unwrap();
        ensure!(!INTERRUPT.load(Ordering::Relaxed), "capture cancelled");
        let mut child = cmd
            .spawn()
            .with_context(|| format!("cannot start {label}. Check the project setup and PATH"))?;
        live.push(child.id());
        drop(live);
        Ok(Self {
            input: child.stdin.take(),
            output: child.stdout.take(),
            child,
            label,
        })
    }
    fn reap(&mut self) -> Result<ExitStatus> {
        let status = self.child.wait();
        let id = self.child.id();
        LIVE.lock().unwrap().retain(|&live| live != id);
        Ok(status?)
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
impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.input.take());
        drop(self.output.take());
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = killpg(pid(self.child.id()), Signal::SIGKILL);
        }
        let _ = self.reap();
    }
}
pub(crate) fn output(cmd: &mut Command, limit: usize) -> Result<Vec<u8>> {
    let mut worker = Worker::spawn(cmd, false, true)?;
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
pub(crate) fn execute(cmd: &mut Command) -> Result<()> {
    Worker::spawn(cmd, false, false)?.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]);
        cmd
    }

    #[test]
    fn workers_report_their_exit_and_cancelling_kills_the_live_ones() {
        execute(&mut shell("exit 0")).unwrap();
        let failed = execute(&mut shell("exit 3")).unwrap_err().to_string();
        assert!(failed.contains("exit status: 3"), "{failed}");
        assert_eq!(output(&mut shell("printf ready"), 5).unwrap(), b"ready");
        assert!(output(&mut shell("printf toolong"), 5).is_err());
        assert!(LIVE.lock().unwrap().is_empty());
        let mut blocked = Worker::spawn(&mut Command::new("cat"), true, true).unwrap();
        let mut reader = blocked.output.take().unwrap();
        cancel();
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty());
        assert!(blocked.finish().is_err());
        let refused = Worker::spawn(&mut shell("exit 0"), false, false)
            .err()
            .unwrap();
        assert_eq!(refused.to_string(), "capture cancelled");
        assert!(LIVE.lock().unwrap().is_empty());
    }
}
