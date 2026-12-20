use aion_core::{
    Game,
    replay::Tape,
    world::{Catalog, Scene},
};
use aion_player::{Entry, Presenter};
use aion_scene::{Assets, Batch, Event, Frame, Hud, Input, Sprite, Texture, Tone, Viewport};
use aion_session::Controls;
use anyhow::Result;
use serde::Serialize;
use std::{env, io, process::ExitCode};

#[derive(Serialize)]
struct Orbit {
    silent: bool,
}

impl Game for Orbit {
    const RULES: &'static str = "orbit/1";
    const TICK_HZ: u32 = 120;
    type State = (u64, i64);
    type Command = i8;
    type Event = bool;

    fn step(&self, state: &mut Self::State, commands: &[i8], events: &mut Vec<bool>) {
        state.0 += 1;
        for &n in commands {
            state.1 += i64::from(n);
        }
        if matches!(state.0, 1 | 120) && !self.silent {
            events.push(true);
        }
        if matches!(state.0, 10 | 89) {
            events.push(false);
        }
    }
}

impl Controls for Orbit {
    const PENDING: usize = 32;
    fn rest(_: &Self::State, _: &[i8], _: &mut Vec<i8>) {}
}

struct Sky {
    tick: u64,
    offset: i64,
    white: Vec<u8>,
    sprites: Vec<Sprite>,
    effect: String,
}

impl Sky {
    fn new(effect: &str) -> Result<Self> {
        let mut white = vec![];
        let mut encoder = png::Encoder::new(&mut white, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&[255; 4])?;
        writer.finish()?;
        Ok(Self {
            tick: 0,
            offset: 0,
            white,
            sprites: Vec::new(),
            effect: effect.into(),
        })
    }
}

struct Keys;
impl aion_session::Mapper for Keys {
    type Command = i8;
    type Change = Input;
    fn map(&mut self, _: Input, out: &mut aion_session::Commands<'_, i8>) -> aion_session::Flow {
        out.push(1);
        aion_session::Flow::Continue
    }
    fn clear(&mut self) {}
}
impl aion_player::Bindings for Keys {}
impl Presenter<Orbit> for Sky {
    type Bindings = Keys;
    fn bindings(&self) -> Keys {
        Keys
    }
    fn assets(&self) -> Assets<'_> {
        Assets {
            title: "Orbit",
            controls: &[],
            textures: vec![Texture::Png(&self.white)],
            meshes: &[],
        }
    }
    fn appearance(&self) -> &[u8] {
        match self.effect.as_str() {
            "paint" => b"rust",
            "ramp" => b"ramp",
            _ => b"blue",
        }
    }
    fn committed(&mut self, tick: u64, state: &(u64, i64), _: &[bool]) {
        self.tick = tick;
        self.offset = state.1;
    }
    fn describe(&self, tick: u64, bell: &bool) -> Event {
        Event {
            tick,
            name: if *bell { "Bell" } else { "Apex" },
            target: None,
            tones: if *bell {
                vec![Tone {
                    hz: 440.,
                    end_hz: 650.,
                    delay_ms: 0,
                    ms: 420,
                    gain: 0.6,
                }]
            } else {
                vec![]
            },
        }
    }
    fn outcome(&self) -> Option<bool> {
        match self.effect.as_str() {
            "outcome" => Some(false),
            "unknown" => None,
            _ => Some(true),
        }
    }
    fn frame(&mut self, _: Viewport) -> Frame<'_> {
        self.sprites.clear();
        if self.effect == "ramp" {
            for (i, c) in [0., 0.73, 1., 8.].into_iter().enumerate() {
                self.sprites.push([
                    -1. + i as f32 * 0.5,
                    -1.,
                    0.5,
                    2.,
                    0.,
                    0.,
                    1.,
                    1.,
                    c,
                    c,
                    c,
                    1.,
                ]);
            }
        } else {
            let angle = std::f64::consts::TAU * (self.tick as f64 + self.offset as f64) / 120.;
            let x = libm::cos(angle) as f32 * 0.60;
            let y = libm::sin(angle) as f32 * 0.60;
            self.sprites.extend([
                [
                    -1.,
                    -1.,
                    2.,
                    2.,
                    0.,
                    0.,
                    1.,
                    1.,
                    if self.effect == "paint" { 0.7 } else { 0.1 },
                    0.15,
                    0.27,
                    1.,
                ],
                [
                    x - 0.06,
                    y - 0.1,
                    0.12,
                    0.2,
                    0.,
                    0.,
                    1.,
                    1.,
                    2.,
                    1.5,
                    0.9,
                    1.,
                ],
            ]);
        }
        Frame {
            full: false,
            tick: self.tick,
            epoch: 1,
            camera: [0., 0., 1., 1.],
            before: vec![Batch {
                texture: 0,
                sprites: &self.sprites,
            }],
            models: vec![],
            after: vec![],
            hud: Hud::default(),
        }
    }
}

fn catalog(effect: &str) -> Result<Catalog<Entry>> {
    let mut catalog = Catalog::new("orbit", "orbit")?;
    for name in ["orbit", "silent", "lab/orbit"] {
        let scene = Scene::new(
            "orbit",
            name,
            Orbit {
                silent: name == "silent",
            },
        )?;
        let demo = (!name.starts_with("lab/"))
            .then(|| Tape::new(120, vec![]))
            .transpose()?;
        let effect = effect.to_owned();
        catalog.add(Entry::new(scene, name, (0, 0), demo, move |_, _| {
            Sky::new(&effect)
        }))?;
    }
    Ok(catalog)
}

pub fn play(args: Vec<String>) {
    let effect = env::var("TEST_FAULT").unwrap_or_default();
    if effect == "hang" && args[0] == "render" {
        io::copy(&mut io::stdin().lock(), &mut io::sink()).unwrap();
        return;
    }
    if aion_player::run_with(
        catalog(&effect),
        "orbit fixture",
        aion_build::dev(),
        args.into_iter().map(Into::into),
    ) != ExitCode::SUCCESS
    {
        std::process::exit(1);
    }
}
