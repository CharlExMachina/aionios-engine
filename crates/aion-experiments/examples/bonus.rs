//! Minimal game adapter. Consecutive rings increase a combo until a miss.
use aion_core::{Game, Runtime};
use aion_experiments::{Report, Variant};
use serde_json::json;
const RINGS: [bool; 6] = [true, true, true, false, true, true];

struct Bonus;
#[derive(Default)]
struct Score {
    total: u32,
    streak: u32,
    step: u32,
}
impl Game for Bonus {
    type State = Score;
    type Command = bool;
    type Event = u32;
    const RULES: &'static str = "bonus/1";
    const TICK_HZ: u32 = 60;
    fn step(s: &mut Score, commands: &[bool], events: &mut Vec<u32>) {
        if commands == [true] {
            let points = 1 + s.streak * s.step;
            s.total += points;
            s.streak += 1;
            events.push(points)
        } else {
            s.streak = 0
        }
    }
}
fn play(id: &str) -> Variant {
    let step = match id {
        "flat" => 0,
        "streak" => 1,
        _ => panic!("unknown scoring mode"),
    };
    let mut game = Runtime::<Bonus>::new(Score {
        step,
        ..Score::default()
    });
    let mut points = vec![];
    for ring in RINGS {
        points.extend_from_slice(game.step(&[ring]));
    }
    Variant {
        id: id.into(),
        settings: json!({"step":step}),
        evidence: json!({"score":game.state().total,"awards":points}),
    }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let value = match args.next().as_deref() {
        Some("report") => json!(Report {
            rules: Bonus::RULES.into(),
            reference: "flat".into(),
            fixture: json!({"hz":Bonus::TICK_HZ,"inputs":RINGS}),
            variants: ["streak", "flat"].map(play).into(),
        }),
        Some("prove") => json!(play(&args.next().expect("expected variant ID"))),
        Some("prepare") => {
            let request: serde_json::Value = serde_json::from_reader(std::io::stdin()).unwrap();
            let reviews = request["evaluations"].as_array().unwrap();
            let mut html = String::from(
                "<!doctype html><meta charset=utf-8><title>Bonus Run</title><h1>Ring scoring</h1>",
            );
            for id in ["flat", "streak"] {
                let result = play(id);
                html.push_str(&format!(
                    "<h2>{id}</h2><p>Points for each ring: {}</p>",
                    result.evidence["awards"]
                ));
            }
            for review in reviews {
                let text = review["note"].as_str().unwrap();
                html.push_str(&format!(
                    "<p>{}</p>",
                    text.replace('&', "&amp;").replace('<', "&lt;")
                ));
            }
            std::fs::create_dir_all("artifacts").unwrap();
            let path = "artifacts/bonus.html";
            std::fs::write(path, html).unwrap();
            json!({"player":"web","session":request["session"],"path":path})
        }
        _ => panic!("expected report, prepare or prove ID"),
    };
    println!("{value}");
}
