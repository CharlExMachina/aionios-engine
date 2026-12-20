use aion_recovery::{Path, Phase};
use aion_scene::*;
use serde_json::{Value, json};

const VERTEX: Vertex = Vertex {
    position: [-1., 2., 0.25],
    normal: [0., 0., 1.],
    uv: [0.125, 0.5],
    tint: [12, 45, 78, 255],
};

struct Example {
    meshes: [Mesh; 1],
    last: Option<Command>,
}

impl Example {
    fn new() -> Self {
        Self {
            meshes: [Mesh {
                texture: Some(1),
                vertices: vec![VERTEX; 3],
                indices: vec![0, 2, 1],
                skin: Some(Skin {
                    joints: 2,
                    influences: (0..3)
                        .map(|_| Influence {
                            joints: [1, 0, 0, 0],
                            weights: [0.75, 0.25, 0., 0.],
                        })
                        .collect(),
                }),
            }],
            last: None,
        }
    }

    fn call(&mut self, op: u32, args: Value) -> (Value, Vec<u8>) {
        let mut data = vec![0xff; 8];
        serve(self, op, &serde_json::to_vec(&args).unwrap(), &mut data);
        assert_eq!(u32::from_le_bytes(data[..4].try_into().unwrap()), VERSION);
        let end = 8 + u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        let start = end.next_multiple_of(4);
        assert!(data[end..start].iter().all(|&b| b == 0));
        (
            serde_json::from_slice(&data[8..end]).unwrap(),
            data.split_off(start),
        )
    }
}

impl Player for Example {
    fn assets(&self) -> Assets<'_> {
        Assets {
            title: "星",
            controls: &[Control {
                label: "Move",
                code: "ArrowLeft",
                keys: &["ArrowLeft", "KeyA"],
                touch: true,
                role: Some(Role::Left),
            }],
            textures: vec![Texture::Png(&[1, 2, 3]), Texture::Jpeg(&[9, 8, 7, 6, 5])],
            meshes: &self.meshes,
        }
    }

    fn catalog(&self) -> Directory {
        Directory {
            bank: "1".into(),
            title: "Park".into(),
            build: None,
            scenes: vec![("park".into(), "Park".into())],
            active: "park".into(),
            recording: Some(false),
        }
    }
    fn open(&mut self, scene: &str, now: u64) -> Result<Status, String> {
        if scene != "park" {
            return Err("unknown scene".into());
        }
        self.update(Command::Advance(now))
    }
    fn record(&mut self, begin: bool) -> Result<Vec<u8>, String> {
        Ok(if begin { Vec::new() } else { vec![1, 2, 3] })
    }
    fn update(&mut self, command: Command) -> Result<Status, String> {
        self.last = Some(command);
        Ok(Status {
            tick: 101,
            epoch: 3,
            path: Path::Reduced,
            phase: Phase::WaitingForResume,
            paused: true,
            changed: false,
            accepted: true,
            events: vec![Event {
                tick: 100,
                name: "Bell",
                target: None,
                tones: vec![Tone {
                    hz: 400.,
                    end_hz: 600.,
                    ms: 100,
                    delay_ms: 25,
                    gain: 0.25,
                }],
            }],
        })
    }

    fn frame(&mut self, v: Viewport) -> Frame<'_> {
        assert_eq!((v.top, v.bottom, v.full), (0., 0.25, true));
        Frame {
            full: false,
            tick: 101,
            epoch: 3,
            camera: [1., 2., v.width as f32, v.height as f32],
            before: vec![Batch {
                texture: 0,
                sprites: &[[1.; 12]],
            }],
            after: vec![Batch {
                texture: 1,
                sprites: &[[2.; 12]],
            }],
            models: vec![Model {
                instance: 87,
                mesh: 0,
                transform: [3.; 16],
                joints: vec![[4.; 16], [5.; 16]],
                patches: vec![Patch {
                    start: 1,
                    vertices: &self.meshes[0].vertices[1..2],
                }],
            }],
            hud: Hud {
                title: "Ready".into(),
                ..Hud::default()
            },
        }
    }
}

fn float(data: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

#[test]
fn texture_alignment_skin_layout_batch_order_and_patch_stride() {
    let mut game = Example::new();
    let (meta, data) = game.call(1, json!({}));
    assert_eq!(meta["title"], "星");
    assert_eq!(meta["controls"][0]["role"], "left");
    assert_eq!(meta["textures"][1], json!({"mime":"image/jpeg","bytes":5}));
    assert_eq!(
        meta["meshes"][0],
        json!({"texture":1,"vertices":3,"indices":3,"joints":2})
    );
    assert_eq!(&data[..12], &[1, 2, 3, 0, 9, 8, 7, 6, 5, 0, 0, 0]);
    assert_eq!(data.len(), 12 + 3 * (36 + 20) + 12);
    assert_eq!(float(&data, 12), -1.);
    assert_eq!(float(&data, 12 + 24), 0.125);
    assert_eq!(&data[12 + 32..12 + 36], &VERTEX.tint);
    let skin = 12 + 36 * 3;
    assert_eq!(&data[skin..skin + 4], &[1, 0, 0, 0]);
    assert_eq!(float(&data, skin + 20 + 4), 0.75);
    assert_eq!(&data[skin + 60..], &[0, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0]);
    let (frame, bytes) = game.call(4, json!({"width":40,"height":20,"full":true,"bottom":0.25}));
    assert_eq!(VERSION, 2);
    assert_eq!(frame["models"][0]["instance"], 87);
    assert_eq!(frame["hud"]["title"], "Ready");
    assert_eq!(frame["camera"], json!([1., 2., 40., 20.]));
    assert_eq!(frame["before"][0]["texture"], 0);
    assert_eq!(frame["after"][0]["texture"], 1);
    assert_eq!(
        frame["models"][0]["patches"][0],
        json!({"start":1,"count":1})
    );
    assert_eq!(
        [0, 48, 96, 160, 224].map(|i| float(&bytes, i)),
        [1., 2., 3., 4., 5.]
    );
    assert_eq!(&bytes[288..], &data[12..48]);
}

#[test]
fn input_is_timestamped_and_status_carries_recovery_and_sound() {
    let mut game = Example::new();
    let (status, bytes) = game.call(
        2,
        json!({"now":9,"event":{"type":"key","timeUs":4,"code":"Space","down":true}}),
    );
    assert!(bytes.is_empty());
    assert!(matches!(game.last.as_ref(), Some(Command::Input {
        now: 9, event: Sample {time_us: 4, input: Input::Key {code, down:true, cancel:false}}
    }) if code == "Space"));
    assert_eq!(status["phase"], "waitingForResume");
    assert_eq!(status["path"], "reduced");
    assert_eq!(status["events"][0]["tones"][0]["delayMs"], 25);
    assert_eq!(status["events"][0]["tones"][0]["endHz"], 600.);
    game.call(2, json!({"now":12,"event":{"type":"connected","timeUs":10,"slot":3,"buttons":16,"x":-0.5,"y":1}}));
    assert!(matches!(
        game.last,
        Some(Command::Input {
            now: 12,
            event: Sample {
                time_us: 10,
                input: Input::Connected(Controller {
                    slot: 3,
                    buttons: 16,
                    x: -0.5,
                    y: 1.
                })
            }
        })
    ));
}

#[test]
fn malformed_requests_and_bad_meshes_produce_only_an_error_packet() {
    let mut game = Example::new();
    game.meshes[0].indices[0] = 3;
    for (op, args) in [
        (1, json!({})),
        (2, json!({"now":1,"event":{"type":"key"}})),
        (4, json!({"width":0,"height":99,"full":false})),
        (4, json!({"width":1,"height":1,"full":true,"top":-1})),
        (8, json!({"epoch":-1,"tick":1})),
        (500, json!({})),
    ] {
        let (error, data) = game.call(op, args);
        assert!(error["error"].is_string(), "{op}");
        assert!(data.is_empty());
        assert!(game.last.is_none());
    }
    game.meshes[0].indices[0] = 0;
    game.meshes[0].skin.as_mut().unwrap().joints = 1;
    let (error, data) = game.call(1, json!({}));
    assert!(error["error"].is_string() && data.is_empty());
}
