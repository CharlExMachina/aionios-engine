use serde_json::{Value, json};
use std::f64::consts::TAU;
use std::io::{self, BufRead, StdinLock, StdoutLock, Write};
use std::path::Path;
use std::time::Duration;
use std::{env, fs, thread};

const TAPE: &[u8] = b"orbit/1\n120\n";
const LIVE: [(u64, u64, u16); 6] = [
    (0, 1, 573),
    (16215, 2, 509),
    (33700, 5, 723),
    (66802, 8, 425),
    (83710, 10, 313),
    (100105, 13, 620),
];

struct Link {
    input: StdinLock<'static>,
    output: StdoutLock<'static>,
}

impl Link {
    fn receive(&mut self) -> Value {
        let mut line = String::new();
        self.input.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn send(&mut self, record: Value) {
        writeln!(self.output, "{record}").unwrap();
        self.output.flush().unwrap();
    }

    fn picture(&mut self, bytes: &[u8]) {
        self.output.write_all(bytes).unwrap();
        self.output.flush().unwrap();
    }
}

fn word(code: u16) -> [u8; 2] {
    (code << 6).to_le_bytes()
}

fn disc(pixels: &mut [u8], w: usize, h: usize, tick: u64, color: &[u8]) {
    let angle = TAU * tick as f64 / 120.;
    let x = (w as f64 * (0.5 + 0.32 * libm::cos(angle))) as usize;
    let y = (h as f64 * (0.5 + 0.32 * libm::sin(angle))) as usize;
    let radius = (w.min(h) / 20).max(1);
    for row in y - radius..=y + radius {
        let r = ((radius * radius - row.abs_diff(y).pow(2)) as f64).sqrt() as usize;
        let start = (row * w + x - r) * color.len();
        let span = &mut pixels[start..start + (2 * r + 1) * color.len()];
        span.copy_from_slice(&color.repeat(2 * r + 1));
    }
}

fn p010(w: usize, h: usize, tick: u64, fault: &str) -> Vec<u8> {
    let mut pixels = if fault == "ramp" {
        let row: Vec<u8> = [64, 509, 573, 723]
            .into_iter()
            .flat_map(|code| word(code).repeat(w / 4))
            .collect();
        row.repeat(h)
    } else {
        let mut pixels = word(313).repeat(w * h);
        disc(&mut pixels, w, h, tick, &word(674));
        pixels
    };
    pixels.extend(word(512).repeat(w * h / 2));
    if fault == "format" {
        pixels[0] |= 1;
    }
    pixels
}

fn rgba(w: usize, h: usize, tick: u64) -> Vec<u8> {
    let mut pixels = [0x16, 0x25, 0x44, 0xff].repeat(w * h);
    disc(&mut pixels, w, h, tick, &[0xff, 0xbe, 0x5d, 0xff]);
    pixels
}

fn live(link: &mut Link, settings: &Value, fault: &str, w: usize, h: usize) {
    let mut frames = Vec::new();
    for (index, (pts, tick, code)) in LIVE.into_iter().enumerate() {
        let mut payload = word(code).repeat(w * h);
        payload.extend(word(512).repeat(w * h / 2));
        link.send(json!({"index": index, "tick": tick, "pts": pts, "bytes": payload.len()}));
        link.picture(&payload);
        frames.push(
            json!({"index": index, "tick": tick, "pts": pts, "pending": false, "interpolated": false}),
        );
    }
    link.send(json!({
        "schema": 1, "first": 1, "end": 14, "hz": 120, "audio": false, "identity": "fixture",
        "observed": {"frames": frames.len(), "durationUs": 116973},
    }));
    assert_eq!(link.receive()["frames"], frames.len());
    link.send(json!({
        "schema": 1, "through": 13, "digest": "fixture", "width": w, "height": h,
        "color": "pq2020", "events": [], "quality": settings["quality"],
        "presentation": {"camera": "fixed"}, "gameplay": true,
    }));
    if fault == "bad-pts" {
        frames[1]["pts"] = json!(LIVE[1].0 + 1);
    }
    link.send(json!(frames));
    link.send(json!({"through": 13, "digest": "fixture", "expectedSound": false, "details": {}}));
}

pub fn adapter() {
    let mut link = Link {
        input: io::stdin().lock(),
        output: io::stdout().lock(),
    };
    let request = link.receive();
    let job = Path::new(request["directory"].as_str().unwrap());
    let settings = &request["settings"];
    let sound = settings["scene"] != "silent";
    let fault = env::var("TEST_FAULT").unwrap();
    let hdr = settings["output"]["signal"] == "pq2020";
    if hdr {
        if fault == "unsupported" {
            return link.send(json!({"hdrUnavailable": "float attachment unavailable"}));
        }
        link.send(json!({"signal": "pq2020", "format": "p010le"}));
    }
    if let Some(replay) = request["replay"].as_str() {
        assert_eq!(fs::read(replay).unwrap(), TAPE);
    }
    fs::write(job.join("replay.aion"), TAPE).unwrap();
    let w = settings["width"].as_u64().unwrap() as usize;
    let h = settings["height"].as_u64().unwrap() as usize;
    if settings["mode"] == "live" {
        assert!(hdr && !sound && (fault == "live" || fault == "bad-pts"));
        return live(&mut link, settings, &fault, w, h);
    }
    link.send(json!({"schema": 1, "first": 1, "end": 121, "hz": 120, "audio": sound, "identity": "orbit/1"}));
    let schedule = link.receive();
    let last = schedule["end"].as_u64().unwrap() - 1;
    let digest = format!("orbit/1 through {last}");
    let events: Vec<Value> = [(1, "Bell"), (10, "Apex"), (89, "Apex"), (120, "Bell")]
        .into_iter()
        .filter(|&(tick, _)| tick <= last)
        .map(|(tick, name)| json!({"tick": tick, "name": name}))
        .collect();
    link.send(json!({
        "schema": 1, "through": last, "digest": digest,
        "width": w + usize::from(fault == "size"), "height": h,
        "color": if hdr && fault != "signal" { "pq2020" } else { "srgb" },
        "events": events, "quality": settings["quality"],
        "presentation": {"camera": "fixed"}, "gameplay": fault != "outcome",
    }));
    let first = schedule["first"].as_u64().unwrap();
    let stride = schedule["stride"].as_u64().unwrap();
    let frames = schedule["frames"].as_u64().unwrap();
    for index in 0..frames {
        if fault == "stall" {
            thread::sleep(Duration::from_secs(60));
        }
        if index == 2 && fault == "missing" {
            std::process::exit(1);
        }
        let tick = first + stride * index;
        let pixels = if hdr {
            p010(w, h, tick, &fault)
        } else {
            rgba(w, h, tick)
        };
        link.send(json!({
            "index": if fault == "repeat" { 0 } else { index },
            "tick": tick + u64::from(fault == "order"),
            "bytes": pixels.len(),
        }));
        link.picture(&pixels);
    }
    if sound {
        let samples = schedule["samples"].as_u64().unwrap();
        let audio: Vec<u8> = (0..samples)
            .flat_map(|i| {
                let wave = 0.15 * libm::sin(TAU * 440. * i as f64 / 48000.);
                let value = if fault == "silent" { 0. } else { wave };
                (value as f32).to_le_bytes()
            })
            .collect();
        fs::write(job.join("audio.f32"), audio).unwrap();
    }
    let digest = if fault == "digest" {
        "bad".into()
    } else {
        digest
    };
    link.send(json!({"through": last, "digest": digest, "expectedSound": sound, "details": {}}));
    if fault == "extra" {
        let tick = first + stride * frames;
        link.send(json!({"index": frames, "tick": tick, "bytes": 0}));
    }
}
