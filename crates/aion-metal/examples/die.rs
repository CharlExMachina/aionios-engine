fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    ending::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod ending {
    use anyhow::{Context, Result};
    use std::io::{Read, Write};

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

    fn wait() -> Result<()> {
        let ready = writeln!(
            std::io::stdout(),
            "waiting at {}",
            aion_metal::window::host_time_us()
        );
        if ready.is_err() {
            std::process::exit(0);
        }
        std::io::stdin().read_to_end(&mut Vec::new())?;
        Ok(())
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
            _ => {}
        }
        Ok(())
    }
}
