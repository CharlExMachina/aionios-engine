use aion_recovery::{Path, Phase};
use serde::{Deserialize, Serialize};

pub mod geometry;
mod packet;
pub use packet::{FOCUS, FRAME, SUSPEND, VERSION, serve};

pub trait Player {
    fn assets(&self) -> Assets<'_>;
    fn update(&mut self, command: Command) -> Result<Status, String>;
    fn catalog(&self) -> Directory;
    fn open(&mut self, scene: &str, now: u64) -> Result<Status, String>;
    fn record(&mut self, begin: bool) -> Result<Vec<u8>, String>;
    fn frame(&mut self, viewport: Viewport) -> Frame<'_>;
}

#[derive(Serialize)]
pub struct Directory {
    pub title: String,
    pub build: Option<String>,
    pub bank: String,
    pub scenes: Vec<(String, String)>,
    pub active: String,
    pub recording: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub top: f32,
    #[serde(default)]
    pub bottom: f32,
    pub full: bool,
}

#[derive(Debug, Deserialize)]
pub struct Controller {
    pub slot: usize,
    pub x: f32,
    pub y: f32,
    pub buttons: u32,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Input {
    Key {
        code: String,
        down: bool,
        #[serde(default)]
        cancel: bool,
    },
    Connected(Controller),
    Changed(Controller),
    Disconnected {
        slot: usize,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub time_us: u64,
    #[serde(flatten)]
    pub input: Input,
}

#[derive(Debug)]
pub enum Command {
    Input { now: u64, event: Sample },
    Advance(u64),
    Suspend { now: u64, time_us: u64 },
    Focus(u64),
    Lost { now: u64, epoch: u64 },
    FrameReady { epoch: u64, tick: u64 },
    Resume { now: u64, epoch: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tone {
    pub hz: f64,
    pub end_hz: f64,
    pub ms: usize,
    pub delay_ms: usize,
    pub gain: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub tick: u64,
    pub name: &'static str,
    pub target: Option<&'static str>,
    pub tones: Vec<Tone>,
}

#[derive(Debug)]
pub struct Status {
    pub tick: u64,
    pub epoch: u64,
    pub path: Path,
    pub phase: Phase,
    pub paused: bool,
    pub changed: bool,
    pub accepted: bool,
    pub events: Vec<Event>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Left,
    Right,
    Pause,
    Restart,
    Next,
    Resume,
}

#[derive(Serialize)]
pub struct Control<'a> {
    pub label: &'a str,
    pub code: &'a str,
    pub keys: &'a [&'a str],
    pub touch: bool,
    pub role: Option<Role>,
}

pub enum Texture<'a> {
    Png(&'a [u8]),
    Jpeg(&'a [u8]),
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tint: [u8; 4],
}

pub struct Influence {
    pub joints: [u8; 4],
    pub weights: [f32; 4],
}

pub struct Skin {
    pub joints: usize,
    pub influences: Vec<Influence>,
}

pub struct Mesh {
    pub texture: Option<usize>,
    pub vertices: Vec<Vertex>,
    pub skin: Option<Skin>,
    pub indices: Vec<u32>,
}

pub struct Assets<'a> {
    pub title: &'a str,
    pub controls: &'a [Control<'a>],
    pub textures: Vec<Texture<'a>>,
    pub meshes: &'a [Mesh],
}

pub type Sprite = [f32; 12];
pub type Matrix = [f32; 16];

pub struct Batch<'a> {
    pub texture: usize,
    pub sprites: &'a [Sprite],
}

pub struct Patch<'a> {
    pub start: usize,
    pub vertices: &'a [Vertex],
}

pub struct Model<'a> {
    pub instance: u32,
    pub mesh: usize,
    pub transform: Matrix,
    pub joints: Vec<Matrix>,
    pub patches: Vec<Patch<'a>>,
}

#[derive(Clone, Default, Serialize)]
pub struct Hud {
    pub title: String,
    pub stats: String,
    pub hint: String,
    pub banner: String,
}

pub struct Frame<'a> {
    pub full: bool,
    pub tick: u64,
    pub epoch: u64,
    pub camera: [f32; 4],
    pub before: Vec<Batch<'a>>,
    pub after: Vec<Batch<'a>>,
    pub models: Vec<Model<'a>>,
    pub hud: Hud,
}
