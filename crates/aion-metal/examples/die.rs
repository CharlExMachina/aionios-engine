fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    ending::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod ending {
    use anyhow::{Context, Result};
    use std::io::{IoSlice, Read, Write};
    use std::sync::{Arc, Condvar, Mutex};

    const VOICES: usize = 4;
    const LINES: usize = 25;
    const FLOODED: usize = 4500;
    const HANDLED: &[u8] = b"a signal handler wrote this line\n";

    pub fn run() -> Result<()> {
        let mut args = std::env::args().skip(1);
        match args.next().as_deref() {
            Some("later") => {
                wait()?;
                end(args.next().as_deref())
            }
            mode => end(mode),
        }
    }

    fn ready() {
        let ready = writeln!(
            std::io::stdout(),
            "waiting at {}",
            aion_metal::window::host_time_us()
        );
        if ready.is_err() {
            std::process::exit(0);
        }
    }

    fn wait() -> Result<()> {
        ready();
        std::io::stdin().read_to_end(&mut Vec::new())?;
        Ok(())
    }

    fn go() -> Result<bool> {
        ready();
        let mut byte = [0];
        Ok(std::io::stdin().read(&mut byte)? == 1 && byte == *b"g")
    }

    fn chorus() {
        let turn = Arc::new((Mutex::new(0), Condvar::new()));
        let voices: Vec<_> = (0..VOICES)
            .map(|voice| {
                let turn = Arc::clone(&turn);
                std::thread::spawn(move || {
                    let (next, changed) = &*turn;
                    for line in 0..LINES {
                        let mut at = changed
                            .wait_while(next.lock().unwrap(), |at| *at % VOICES != voice)
                            .unwrap();
                        eprintln!("voice {voice} line {line}");
                        *at += 1;
                        changed.notify_all();
                    }
                })
            })
            .collect();
        for voice in voices {
            let _ = voice.join();
        }
        let _ = std::io::stderr().write_vectored(&[
            IoSlice::new(b""),
            IoSlice::new(b"a vectored "),
            IoSlice::new(b"line\n"),
        ]);
        unsafe {
            libc::signal(
                libc::SIGUSR1,
                handler as extern "C" fn(libc::c_int) as libc::sighandler_t,
            );
            libc::raise(libc::SIGUSR1);
        }
    }

    extern "C" fn handler(_: libc::c_int) {
        unsafe { libc::write(libc::STDERR_FILENO, HANDLED.as_ptr().cast(), HANDLED.len()) };
    }

    fn flood() {
        for line in 0..FLOODED {
            let _ = writeln!(std::io::stderr(), "flood {line:06} {}", "~".repeat(80));
        }
    }

    fn end(mode: Option<&str>) -> Result<()> {
        match mode {
            Some("error") => {
                std::fs::read("assets/missing.png").context("could not load assets/missing.png")?;
            }
            Some("panic") => panic!("the game panicked"),
            Some("caught") => {
                let Err(_) = std::panic::catch_unwind(|| panic!("a panic caught on main"));
            }
            Some("joined") => {
                let Err(_) = std::thread::spawn(|| panic!("a panic on a joined worker")).join();
            }
            Some("resumed") => {
                let Err(payload) =
                    std::thread::spawn(|| panic!("a panic resumed from a worker")).join();
                std::panic::resume_unwind(payload);
            }
            Some("printed") => {
                let _ = writeln!(
                    std::io::stderr(),
                    "Error: printed by a game that then returns Ok"
                );
            }
            Some("exit") => std::process::exit(3),
            Some("marker") => {
                let marked = ["AIONIOS_FATAL_WATCHER", "AIONIOS_FATAL_ALERT"]
                    .iter()
                    .any(|name| std::env::var_os(name).is_some());
                println!("{}", if marked { "present" } else { "absent" });
                std::process::exit(3);
            }
            Some("leave") => {
                eprintln!("Error: {}", "x".repeat(300_000));
                let _descendant = std::process::Command::new("/bin/sh")
                    .args([
                        "-c",
                        "read _; head -c 300000 /dev/zero | tr '\\0' y >&2; echo done >&0",
                    ])
                    .stdout(std::process::Stdio::null())
                    .spawn()?;
                std::process::exit(3);
            }
            Some("wait") => wait()?,
            Some("chorus") => {
                if go()? {
                    chorus();
                    end(Some("error"))?;
                }
            }
            Some("flood") => {
                flood();
                wait()?;
                let _ = writeln!(std::io::stderr(), "Error: printed after a flood");
            }
            _ => {}
        }
        Ok(())
    }
}
