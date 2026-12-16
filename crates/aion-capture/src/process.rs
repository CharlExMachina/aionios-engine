//! Host processes never run in the game. A stalled child must not leave an
//! unfinished file labelled as a movie or make a job impossible to cancel.
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{Read, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
pub(crate) static INTERRUPT: AtomicBool = AtomicBool::new(false);

// A language version manager may be the direct child and keep a separate
// interpreter on the pipe. Only signal the private group created below.
fn terminate(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    #[cfg(unix)]
    {
        use nix::{
            sys::signal::{Signal, killpg},
            unistd::Pid,
        };
        if let Ok(id) = i32::try_from(child.id())
            && id > 1
            && killpg(Pid::from_raw(id), Signal::SIGKILL).is_ok()
        {
            return;
        }
    }
    let _ = child.kill();
}

pub(crate) struct Worker {
    child: Arc<Mutex<Child>>,
    stop: mpsc::Sender<()>,
    progress: Arc<Mutex<Instant>>,
    timeout: Arc<AtomicBool>,
    pub input: Option<ChildStdin>,
    pub output: Option<ChildStdout>,
    label: String,
}
impl Worker {
    pub fn spawn(cmd: &mut Command, job: &Path, pipe_in: bool, pipe_out: bool) -> Result<Self> {
        let label = cmd.get_program().to_string_lossy().into_owned();
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(cmd, 0);
        let mut child = cmd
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
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("cannot start {label}. Check the project setup and PATH"))?;
        let input = child.stdin.take();
        let output = child.stdout.take();
        let child = Arc::new(Mutex::new(child));
        let progress = Arc::new(Mutex::new(Instant::now()));
        let timeout = Arc::new(AtomicBool::new(false));
        let (stop, rx) = mpsc::channel();
        let (process, heartbeat, expired) = (child.clone(), progress.clone(), timeout.clone());
        let marker = job.join("cancel");
        // Independent of blocked pipe reads and writes. No detached child may
        // publish the result. The owner still checks exit status and media.
        thread::spawn(move || {
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                rx.recv_timeout(Duration::from_millis(100))
            {
                let stalled = heartbeat.lock().unwrap().elapsed() > Duration::from_secs(120);
                if stalled || INTERRUPT.load(Ordering::Relaxed) || marker.is_file() {
                    expired.store(stalled, Ordering::Relaxed);
                    terminate(&mut process.lock().unwrap());
                    break;
                }
            }
        });
        Ok(Self {
            child,
            stop,
            progress,
            timeout,
            input,
            output,
            label,
        })
    }
    pub fn progress(&self) {
        *self.progress.lock().unwrap() = Instant::now();
    }
    pub fn finish(&mut self) -> Result<()> {
        drop(self.input.take());
        drop(self.output.take());
        loop {
            if let Some(status) = self.child.lock().unwrap().try_wait()? {
                let _ = self.stop.send(());
                ensure!(
                    !self.timeout.load(Ordering::Relaxed),
                    "{} stalled for 120 s",
                    self.label
                );
                ensure!(
                    status.success(),
                    "{} exited with {status}. See diagnostics on stderr",
                    self.label
                );
                return Ok(());
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
    pub fn send(&mut self, value: &impl serde::Serialize) -> Result<()> {
        let w = self.input.as_mut().context("closed worker input")?;
        serde_json::to_writer(&mut *w, value)?;
        w.write_all(b"\n")?;
        w.flush()?;
        self.progress();
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        drop(self.input.take());
        drop(self.output.take());
        if let Ok(mut p) = self.child.lock() {
            terminate(&mut p);
            let _ = p.wait();
        }
    }
}
pub(crate) fn output(job: &Path, cmd: &mut Command, limit: usize) -> Result<Vec<u8>> {
    let mut worker = Worker::spawn(cmd, job, false, true)?;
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
pub(crate) fn execute(job: &Path, cmd: &mut Command) -> Result<()> {
    Worker::spawn(cmd, job, false, false)?.finish()
}
