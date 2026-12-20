mod drive;
mod hud;
mod live;
mod movie;
mod picture;
mod speakers;
mod surface;

use crate::{Entry, Host, Mode, Running};
use aion_build::Dev;
use aion_capture::{
    protocol::Inventory,
    take::{MAX_BYTES, Take},
    timeline::{Moment, Rate},
};
use aion_core::{replay::hex, world::Catalog};
use anyhow::{Context, Result, bail, ensure};
use pico_args::Arguments;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};
use surface::{RENDERER, Surface};

pub fn run(catalog: Result<Catalog<Entry>>, build: &str, dev: Option<Dev>) -> ExitCode {
    run_with(catalog, build, dev, std::env::args_os().skip(1))
}

pub fn run_with(
    catalog: Result<Catalog<Entry>>,
    build: &str,
    dev: Option<Dev>,
    argv: impl IntoIterator<Item = OsString>,
) -> ExitCode {
    let execute = || -> Result<()> {
        let catalog = catalog?;
        let mut args = argv.into_iter();
        let command = args.next().unwrap_or_else(|| OsString::from("play"));
        let command = command.to_str().context("unrecognized command")?;
        let mut args = Arguments::from_vec(args.collect());
        if let Some(dev) = dev {
            return development(dev, catalog, build, command, args);
        }
        ensure!(command == "play", "development command unavailable");
        let scene = args.opt_value_from_str::<_, String>("--scene")?;
        finish(args)?;
        live::play(catalog, scene.as_deref(), build, None)
    };
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = send(
                &mut io::stdout().lock(),
                &json!({"ok":false,"error":format!("{e:#}").chars().take(2048).collect::<String>()}),
            );
            ExitCode::FAILURE
        }
    }
}

fn development(
    dev: Dev,
    catalog: Catalog<Entry>,
    build: &str,
    action: &str,
    mut args: Arguments,
) -> Result<()> {
    let value = match action {
        "scenes" => {
            args.contains("--json");
            let probe = args.contains("--probe");
            finish(args)?;
            catalog.resolve(None)?;
            let reason = if probe {
                surface::probe(dev).err().map(|e| format!("{e:#}"))
            } else {
                None
            };
            let info = Inventory {
                target: catalog.target().to_string(),
                default_scene: catalog.default_id().to_string(),
                scenes: catalog.entries().iter().map(|e| e.info().clone()).collect(),
                renderer: RENDERER.into(),
                qualities: vec!["max".into()],
                hdr: reason.is_none(),
                reason,
            };
            serde_json::to_value(info)?
        }
        "play" | "record" => return drive::play(dev, catalog, build, action, args),
        "render" => {
            finish(args)?;
            return movie::render(dev, &catalog, build);
        }
        "verify" | "review" => review(dev, &catalog, action, args)?,
        "sessions" | "start" | "stop" => drive::control(action, args)?,
        _ => bail!("unknown player action {action}"),
    };
    if value["ok"] == false {
        bail!(
            "{}",
            value["error"].as_str().unwrap_or("player command failed")
        );
    }
    send(&mut io::stdout().lock(), &value)
}

fn finish(args: Arguments) -> Result<()> {
    let rest = args.finish();
    ensure!(rest.is_empty(), "unexpected arguments {rest:?}");
    Ok(())
}

fn read<R: BufRead, T: DeserializeOwned>(stream: &mut R) -> Result<T> {
    let mut bytes = Vec::new();
    stream.take(1024 * 1024 + 1).read_until(b'\n', &mut bytes)?;
    if bytes.len() > 1024 * 1024 && bytes.last() != Some(&b'\n') {
        stream.skip_until(b'\n')?;
    }
    ensure!(
        bytes.len() <= 1024 * 1024 && bytes.last() == Some(&b'\n'),
        "missing or oversized player request"
    );
    Ok(serde_json::from_slice(&bytes)?)
}

fn send(output: &mut impl Write, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()?;
    Ok(())
}

fn load(path: &Path) -> Result<Take> {
    ensure!(
        fs::metadata(path)?.len() <= MAX_BYTES as u64,
        "take exceeds byte limit"
    );
    Take::decode(&fs::read(path)?)
}

fn fresh(folder: &str, extension: &str) -> Result<PathBuf> {
    let directory = Path::new("artifacts").join(folder);
    fs::create_dir_all(&directory)?;
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    Ok(directory
        .canonicalize()?
        .join(format!("t{id:x}-{:x}.{extension}", std::process::id())))
}

fn save(take: &Take, path: &Path) -> Result<Value> {
    let bytes = take.encode()?;
    let filename = path.file_name().context("take needs a filename")?;
    let part = path.with_file_name(format!(
        ".{}.{}.part",
        filename.to_string_lossy(),
        std::process::id()
    ));
    let mut file =
        File::create_new(&part).with_context(|| format!("cannot create {}", part.display()))?;
    let publish = (|| -> Result<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::hard_link(&part, path)
            .with_context(|| format!("cannot create {}. Choose a new file", path.display()))?;
        Ok(())
    })();
    let _ = fs::remove_file(&part);
    publish?;
    let path = path.canonicalize()?;
    let scenes = take
        .segments()
        .iter()
        .map(|s| s.identity().scene.as_str())
        .collect::<Vec<_>>();
    Ok(
        json!({"ok":true,"state":"sealed","take":path,"scene":scenes[0],"scenes":scenes,"ticks":take.end()-1,
        "hz":take.hz(),"events":take.events().len(),"hash":blake3::hash(&bytes).to_hex().as_str(),
        "next":format!("aionios capture render '{}'",path.display().to_string().replace('\'',"'\\''"))}),
    )
}

fn png(pixels: &[[f32; 4]], width: u32, height: u32) -> Result<PathBuf> {
    let file = fresh("stills", "png")?;
    let mut encoder = png::Encoder::new(File::create_new(&file)?, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&aion_capture::Format::Rgba.pack(pixels, width, height)?)?;
    writer.finish()?;
    Ok(file)
}

fn review(dev: Dev, catalog: &Catalog<Entry>, action: &str, mut args: Arguments) -> Result<Value> {
    let path = args.free_from_str::<PathBuf>()?;
    let take = load(&path)?;
    let tick = if action == "review" {
        let name = args.value_from_str::<_, String>("--event")?;
        let occurrence = args
            .opt_value_from_str::<_, usize>("--occurrence")?
            .unwrap_or(1);
        ensure!(occurrence > 0, "occurrence starts at 1");
        let events = take.events();
        Some(
            events
                .iter()
                .filter(|e| e.name == name)
                .nth(occurrence - 1)
                .with_context(|| format!("{name} occurrence {occurrence} is absent"))?
                .tick,
        )
    } else {
        args.opt_value_from_str::<_, u64>("--tick")?
    };
    finish(args)?;
    if let Some(tick) = tick {
        let pos = take.position(Moment {
            tick,
            fraction: 0,
            denominator: 1,
        })?;
        let segment = &take.segments()[pos.segment];
        let entry = catalog.resolve(Some(segment.identity().scene.as_str()))?;
        let mut result = entry.seek(segment.recording(), pos.local.tick)?;
        result["ok"] = json!(true);
        result["takeTick"] = json!(tick);
        if action == "review" {
            let mut run = entry.open(Mode::Replay(segment.recording()))?;
            ensure!(
                segment.appearance().digest == run.appearance(),
                "appearance changed. Restore the recorded assets for review"
            );
            while run.tick() < pos.local.tick {
                run.step(&[])?;
            }
            let mut gpu = Surface::new(dev, run.as_ref(), 1280, 720, true, true)?;
            let mut picture = gpu.freeze(run.as_mut());
            picture.direct(segment.history());
            result["still"] = json!(png(&gpu.render(&picture, true)?, 1280, 720)?);
        }
        return Ok(result);
    }
    let mut verified = Vec::new();
    for segment in take.segments() {
        let entry = catalog.resolve(Some(segment.identity().scene.as_str()))?;
        let mut run = entry.open(Mode::Replay(segment.recording()))?;
        while run.tick() < segment.last() {
            run.step(&[])?;
        }
        ensure!(
            serde_json::to_value(&run.history().events)?
                == serde_json::to_value(&segment.history().events)?,
            "event history differs from replay"
        );
        verified.push(json!({"scene":run.identity().scene,"tick":run.tick(),"digest":hex(run.digest()),
            "appearanceMatched":segment.appearance().digest==run.appearance(),"rendererChanged":segment.appearance().renderer!=RENDERER}));
    }
    Ok(
        json!({"ok":true,"state":"verified","take":path,"segments":verified,"ticks":take.end()-1,"events":take.events()}),
    )
}
