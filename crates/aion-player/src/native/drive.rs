use super::{
    Catalog, Dev, Entry, Host, Mode, RENDERER, Rate, Running, Surface, finish, fresh, png, read,
    save, send,
};
use aion_capture::{
    take::{Action, Draw, Take},
    timeline::MAX_FRAMES,
};
use anyhow::{Context, Result, bail, ensure};
use pico_args::Arguments;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    os::fd::{AsFd, BorrowedFd},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub ticks: u64,
    pub batches: Vec<Batch>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub tick: u64,
    pub commands: Vec<Value>,
}

impl Script {
    fn load(path: &Path) -> Result<Self> {
        ensure!(
            fs::metadata(path)?.len() <= 32 * 1024 * 1024,
            "command file exceeds byte limit"
        );
        let script: Self = serde_json::from_reader(File::open(path)?)
            .context("expected ticks and a list of batches with tick and commands")?;
        let mut previous = 0;
        for batch in &script.batches {
            ensure!(
                batch.tick > previous && batch.tick <= script.ticks && !batch.commands.is_empty(),
                "input ticks must increase and fit the selected duration"
            );
            previous = batch.tick;
        }
        Ok(script)
    }
}

const PREVIEW_SIZE: [u32; 2] = [640, 360];

#[derive(Serialize)]
struct Preview {
    fps: Rate,
    frames: u64,
    size: [u32; 2],
    still: PathBuf,
}

fn perform(
    dev: Dev,
    entry: &Entry,
    input: Option<&Path>,
    ticks: Option<u64>,
    preview: Option<Rate>,
    record: bool,
) -> Result<(Box<dyn Running>, Option<Preview>)> {
    let script = input.map(Script::load).transpose()?;
    let demo = entry.info().demo_ticks.filter(|_| script.is_none());
    let duration = ticks
        .or_else(|| script.as_ref().map(|s| s.ticks))
        .or(demo)
        .with_context(|| {
            format!(
                "scene {} has no demo. Use --input FILE, --drive or --ticks N",
                entry.info().identity.scene
            )
        })?;
    ensure!(
        duration > 0 && duration <= u64::from(entry.info().identity.hz) * 3600,
        "play for up to one hour"
    );
    ensure!(
        script.as_ref().is_none_or(|s| s.ticks == duration) && demo.is_none_or(|n| duration <= n),
        "requested ticks exceed the script or demo"
    );
    let mut run = entry.open(if demo.is_some() {
        Mode::Demo
    } else {
        Mode::Live
    })?;
    let mut batches = script.into_iter().flat_map(|s| s.batches).peekable();
    let [width, height] = PREVIEW_SIZE;
    let mut surface = preview
        .map(|_| Surface::new(dev, run.as_ref(), width, height, true, true))
        .transpose()?;
    let mut draws = 0;
    let mut last = None;
    let hz = u64::from(run.identity().hz);
    if let Some(fps) = preview {
        fps.frame_rate()?;
        ensure!(
            fps.numerator() <= hz * fps.denominator()
                && duration * fps.numerator() <= MAX_FRAMES * hz * fps.denominator(),
            "select a smaller preview rate or shorter capture"
        );
    }
    let timer = std::time::Instant::now();
    for tick in 1..=duration {
        let batch = batches.next_if(|b| b.tick == tick);
        run.step(batch.as_ref().map_or(&[], |b| b.commands.as_slice()))?;
        if let (Some(rate), Some(gpu)) = (preview, &mut surface)
            && 1 + draws * hz * rate.denominator() / rate.numerator() == tick
        {
            let frame = gpu.freeze(run.as_mut());
            let submitted_us = u64::try_from(timer.elapsed().as_micros())?;
            let pixels = gpu.render(&frame, false)?;
            run.draw(
                Draw::submitted(draws + 1, tick, submitted_us),
                u64::try_from(timer.elapsed().as_micros())?,
            );
            draws += 1;
            last = Some(pixels);
        }
        if record && run.truncated() {
            bail!("recording limit reached at tick {tick}. Start a fresh segment");
        }
    }
    let preview = match preview.zip(last) {
        Some((fps, pixels)) => Some(Preview {
            fps,
            frames: draws,
            size: PREVIEW_SIZE,
            still: png(&pixels, width, height)?,
        }),
        None => None,
    };
    Ok((run, preview))
}

pub fn demo(
    dev: Dev,
    catalog: &Catalog<Entry>,
    id: &str,
    input: Option<&Path>,
    build: &str,
) -> Result<Take> {
    let entry = catalog.resolve(Some(id))?;
    let (run, _) = perform(dev, entry, input, None, None, true)?;
    Take::new(vec![run.seal(RENDERER, build)?])
}

pub fn play(
    dev: Dev,
    catalog: Catalog<Entry>,
    build: &str,
    action: &str,
    mut args: Arguments,
) -> Result<()> {
    let scene = args.opt_value_from_str::<_, String>("--scene")?;
    let input = args.opt_value_from_str::<_, PathBuf>("--input")?;
    let ticks = args.opt_value_from_str::<_, u64>("--ticks")?;
    let preview = args.opt_value_from_str::<_, Rate>("--preview-fps")?;
    let out = args.opt_value_from_str::<_, PathBuf>("--out")?;
    let drive = args.contains("--drive");
    let demo = args.contains("--demo");
    let record = action == "record";
    args.contains("--json");
    finish(args)?;
    let entry = catalog.resolve(scene.as_deref())?;
    if drive {
        ensure!(
            input.is_none() && ticks.is_none() && preview.is_none(),
            "drive advances on explicit requests"
        );
        return interactive(dev, catalog, build, scene.as_deref(), demo, record, out);
    }
    if !record && input.is_none() && ticks.is_none() && preview.is_none() && !demo {
        return super::live::play(catalog, scene.as_deref(), build, Some((dev, out)));
    }
    let (mut run, preview) = perform(dev, entry, input.as_deref(), ticks, preview, record)?;
    let mut value = if record {
        let take = Take::new(vec![run.seal(RENDERER, build)?])?;
        let path = match out {
            Some(file) => file,
            None => fresh("takes", "aion")?,
        };
        save(&take, &path)?
    } else {
        let mut value = run.state()?;
        let mut gpu = Surface::new(dev, run.as_ref(), 960, 540, true, true)?;
        let picture = gpu.freeze(run.as_mut());
        value["still"] = json!(png(&gpu.render(&picture, true)?, 960, 540)?);
        value["ok"] = json!(true);
        value
    };
    if let Some(preview) = preview {
        if record && let Some(render) = value["next"].as_str() {
            let [width, height] = preview.size;
            value["next"] = json!(format!(
                "{render} --fps {} --size {width}x{height}",
                preview.fps
            ));
        }
        value["preview"] = json!(preview);
    }
    value["gameplay"] = json!(run.outcome());
    send(&mut io::stdout().lock(), &value)
}

pub(super) fn record_to<R>(host: &mut Host<R>, path: Option<PathBuf>) -> Result<Value> {
    let path = match path {
        Some(p) => p,
        None => fresh("takes", "aion")?,
    };
    ensure!(
        !path.exists(),
        "{} already exists. Choose a new file",
        path.display()
    );
    host.finish(|take| save(&take, &path))
}

fn sessions() -> Result<PathBuf> {
    let path = Path::new("artifacts").join("sessions");
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub fn control(action: &str, mut args: Arguments) -> Result<Value> {
    let id = args.opt_value_from_str::<_, String>("--session")?;
    finish(args)?;
    let dir = sessions()?;
    let mut active = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let file = entry?.path();
        if file.extension().is_some_and(|ext| ext == "sock") {
            let key = file
                .file_stem()
                .context("missing session name")?
                .to_string_lossy()
                .to_string();
            if Path::new(&dir).join(format!("{key}.lock")).is_file() {
                let lock = File::open(dir.join(format!("{key}.lock")))?;
                if matches!(lock.try_lock_shared(), Err(fs::TryLockError::WouldBlock)) {
                    active.push(key);
                }
            }
        }
    }
    active.sort();
    if action == "sessions" {
        return Ok(json!(active));
    }
    let key = match id {
        Some(id) if active.contains(&id) => id,
        None if active.len() == 1 => active.remove(0),
        _ => bail!("select an active player with --session ID. Open sessions {active:?}"),
    };
    let mut stream = UnixStream::connect(dir.join(format!("{key}.sock")))?;
    send(&mut stream, &json!({"op":action}))?;
    read(&mut BufReader::new(stream))
}

pub(super) struct Server {
    peer: Option<UnixStream>,
    packet: Vec<u8>,
    socket: PathBuf,
    listener: UnixListener,
    lock: File,
}

impl Server {
    pub(super) fn open() -> Result<Self> {
        let socket = sessions()?.join(format!("{}.sock", std::process::id()));
        let lock = File::create(socket.with_extension("lock"))?;
        lock.try_lock()?;
        if socket.exists() {
            fs::remove_file(&socket)?;
        }
        let listener = UnixListener::bind(&socket)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            peer: None,
            packet: Vec::new(),
            socket,
            listener,
            lock,
        })
    }

    pub(super) fn fd(&self) -> BorrowedFd<'_> {
        self.peer
            .as_ref()
            .map_or_else(|| self.listener.as_fd(), AsFd::as_fd)
    }

    pub(super) fn receive(&mut self) -> Result<Option<(UnixStream, Value)>> {
        let mut client = if let Some(peer) = self.peer.take() {
            peer
        } else {
            let client = match self.listener.accept() {
                Ok((client, _)) => client,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            self.packet.clear();
            client.set_nonblocking(true)?;
            client
        };
        let mut buffer = [0; 4096];
        match client.read(&mut buffer) {
            Ok(0) => return Ok(None),
            Ok(n) => self.packet.extend_from_slice(&buffer[..n]),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
        ensure!(self.packet.len() <= 4096, "control message too long");
        if self.packet.contains(&b'\n') {
            let request = serde_json::from_slice(&self.packet)?;
            Ok(Some((client, request)))
        } else {
            self.peer = Some(client);
            Ok(None)
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.socket);
        let _ = fs::remove_file(self.socket.with_extension("lock"));
        let _ = self.lock.unlock();
    }
}

fn interactive(
    dev: Dev,
    catalog: Catalog<Entry>,
    build: &str,
    scene: Option<&str>,
    demo: bool,
    record: bool,
    mut destination: Option<PathBuf>,
) -> Result<()> {
    use rustix::event::{PollFd, PollFlags, poll};
    let mut host = Host::open(
        catalog,
        scene,
        if demo { Mode::Demo } else { Mode::Live },
        RENDERER,
        build,
        |_| Ok(()),
    )?;
    let mut server = Server::open()?;
    if record {
        host.begin()?;
    }
    let mut input = BufReader::new(File::from(io::stdin().as_fd().try_clone_to_owned()?));
    let mut output = io::stdout().lock();
    eprintln!(
        "player session {} · {}",
        std::process::id(),
        host.active().identity().scene
    );
    loop {
        let control = server.fd();
        let mut sources = [
            PollFd::new(input.get_ref(), PollFlags::IN),
            PollFd::new(&control, PollFlags::IN),
        ];
        if input.buffer().is_empty() {
            poll(&mut sources, None)?;
        }
        let (stream, request) = if !sources[1].revents().is_empty() {
            match server.receive() {
                Ok(Some((stream, request))) => (Some(stream), request),
                Ok(None) => continue,
                Err(e) => {
                    eprintln!("Control connection failed. {e:#}");
                    continue;
                }
            }
        } else {
            if input.fill_buf()?.is_empty() {
                break;
            }
            match read(&mut input) {
                Ok(request) => (None, request),
                Err(error) => {
                    send(
                        &mut output,
                        &json!({"ok":false,"error":format!("{error:#}")}),
                    )?;
                    continue;
                }
            }
        };
        let result = act(dev, &mut host, &mut destination, &request);
        let result = result.unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
        if let Some(mut client) = stream {
            if let Err(e) = send(&mut client, &result) {
                eprintln!("Reply failed. {e:#}");
            }
        } else {
            send(&mut output, &result)?;
        }
        if request["op"] == "quit" || (record && request["op"] == "seal" && result["ok"] == true) {
            break;
        }
    }
    Ok(())
}

fn ready(run: &dyn Running) -> Result<Value> {
    let mut state = run.state()?;
    state["ok"] = json!(true);
    Ok(state)
}

fn act(dev: Dev, host: &mut Host<()>, out: &mut Option<PathBuf>, request: &Value) -> Result<Value> {
    match request["op"].as_str().context("missing op")? {
        kind @ ("camera" | "hud" | "speed") => {
            let action = match kind {
                "camera" => Action::Camera {
                    center: serde_json::from_value(
                        request.get("center").cloned().unwrap_or(json!([0., 0.])),
                    )?,
                    zoom: serde_json::from_value(request["zoom"].clone())?,
                },
                "hud" => Action::Hud {
                    visible: request["visible"]
                        .as_bool()
                        .context("HUD requires visible true or false")?,
                },
                _ => Action::Speed {
                    rate: serde_json::from_value(request["rate"].clone())?,
                },
            };
            action.validate()?;
            host.parts().0.mark(action);
            Ok(json!({"ok":true,"tick":host.active().tick()}))
        }
        "start" => {
            host.begin()?;
            Ok(json!({"ok":true,"state":"recording","tick":host.active().tick()}))
        }
        "stop" | "seal" => {
            let path = request
                .get("out")
                .map(|p| p.as_str().map(PathBuf::from).context("out must be a path"))
                .transpose()?;
            let value = record_to(host, path.or_else(|| out.clone()))?;
            *out = None;
            Ok(value)
        }
        "switch" | "restart" => {
            let scene = if request["op"] == "restart" {
                host.active().identity().scene.as_str()
            } else {
                request["scene"].as_str().context("missing scene")?
            }
            .to_owned();
            let mode = if request["demo"] == true {
                Mode::Demo
            } else {
                Mode::Live
            };
            host.switch(&scene, mode, |next| {
                let mut gpu = Surface::new(dev, next, 320, 180, true, false)?;
                let first = gpu.freeze(next);
                gpu.render(&first, true)?;
                Ok(())
            })?;
            ready(host.active())
        }
        "advance" | "step" => {
            let n = request["ticks"].as_u64().unwrap_or(1);
            let limit = request["maxTicks"]
                .as_u64()
                .or_else(|| {
                    request["to"]
                        .as_u64()
                        .map(|t| t.saturating_sub(host.active().tick()))
                })
                .unwrap_or(n);
            ensure!(
                (1..=1_000_000).contains(&limit),
                "choose maxTicks from 1 to 1000000"
            );
            let event = request["event"].as_str();
            let target = request["to"].as_u64().unwrap_or_else(|| {
                host.active()
                    .tick()
                    .saturating_add(if event.is_some() { limit } else { n })
            });
            ensure!(
                target > host.active().tick() && target - host.active().tick() <= limit,
                "advance exceeds maxTicks"
            );
            let run = host.parts().0;
            let first = run.history().events.len();
            let commands = match request.get("commands") {
                Some(x) => x
                    .as_array()
                    .context("commands must be an array")?
                    .as_slice(),
                None => &[],
            };
            for step in 0..target - run.tick() {
                run.step(if step == 0 { commands } else { &[] })?;
                if event.is_some_and(|name| run.events().iter().any(|e| e.name == name)) {
                    break;
                }
            }
            let mut state = run.state()?;
            state["events"] = json!(&run.history().events[first..]);
            state["ok"] = json!(true);
            state["reached"] =
                json!(event.is_none_or(|name| run.events().iter().any(|e| e.name == name)));
            Ok(state)
        }
        "state" | "quit" => ready(host.active()),
        "still" => {
            let run = host.parts().0;
            let mut surface = Surface::new(dev, run, 1280, 720, true, true)?;
            let mut picture = surface.freeze(run);
            picture.direct(run.history());
            let file = png(&surface.render(&picture, true)?, 1280, 720)?;
            Ok(json!({"ok":true,"still":file,"tick":run.tick()}))
        }
        other => bail!("unknown drive operation {other}"),
    }
}
