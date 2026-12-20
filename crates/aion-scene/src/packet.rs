use super::*;
use serde_json::{Value, json};

pub const VERSION: u32 = 2;
pub const FRAME: u32 = 4;
pub const SUSPEND: u32 = 5;
pub const FOCUS: u32 = 6;
const VERTEX_BYTES: usize = 36;
const SKIN_BYTES: usize = 20;

pub fn serve(player: &mut impl Player, op: u32, args: &[u8], reply: &mut Vec<u8>) {
    reply.clear();
    if let Err(error) = dispatch(player, op, args, reply) {
        header(reply, json!({"error": error}));
    }
}

fn dispatch(
    player: &mut impl Player,
    op: u32,
    args: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Empty {}
    #[derive(Deserialize)]
    struct Input {
        now: u64,
        event: Sample,
    }
    #[derive(Deserialize)]
    struct Clock {
        now: u64,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Suspend {
        now: u64,
        time_us: u64,
    }
    #[derive(Deserialize)]
    struct Recovery {
        epoch: u64,
        now: u64,
    }
    #[derive(Deserialize)]
    struct Ready {
        epoch: u64,
        tick: u64,
    }
    fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
    let command = match op {
        1 => {
            let Empty {} = read(args)?;
            return assets(out, player.assets());
        }
        2 => {
            let Input { now, event } = read(args)?;
            Command::Input { now, event }
        }
        3 => Command::Advance(read::<Clock>(args)?.now),
        FRAME => {
            let v: Viewport = read(args)?;
            if v.width == 0
                || v.height == 0
                || !(0.0..=1.0).contains(&v.top)
                || !(0.0..=1.0).contains(&v.bottom)
            {
                return Err("Invalid scene viewport".into());
            }
            let f = player.frame(v);
            geometry::validate_frame(&f).map_err(str::to_owned)?;
            frame(out, f);
            return Ok(());
        }
        SUSPEND => {
            let Suspend { now, time_us } = read(args)?;
            Command::Suspend { now, time_us }
        }
        FOCUS => Command::Focus(read::<Clock>(args)?.now),
        7 => {
            let Recovery { epoch, now } = read(args)?;
            Command::Lost { now, epoch }
        }
        8 => {
            let Ready { epoch, tick } = read(args)?;
            Command::FrameReady { epoch, tick }
        }
        9 => {
            let Recovery { epoch, now } = read(args)?;
            Command::Resume { now, epoch }
        }
        10 => {
            let Empty {} = read(args)?;
            header(out, json!(player.catalog()));
            return Ok(());
        }
        11 => {
            #[derive(Deserialize)]
            struct Open {
                scene: String,
                now: u64,
            }
            let Open { scene, now } = read(args)?;
            let status = player.open(&scene, now)?;
            return write_status(out, status);
        }
        12 | 13 => {
            let Empty {} = read(args)?;
            let data = player.record(op == 12)?;
            header(out, json!({"bytes":data.len()}));
            out.extend_from_slice(&data);
            align(out);
            return Ok(());
        }
        _ => return Err(format!("Unknown scene operation {op}")),
    };
    write_status(out, player.update(command)?)
}

fn write_status(out: &mut Vec<u8>, s: Status) -> Result<(), String> {
    let path = match s.path {
        Path::Preferred => "preferred",
        Path::Reduced => "reduced",
        Path::InspectOnly => "inspectOnly",
    };
    let phase = match s.phase {
        Phase::Live => "live",
        Phase::WaitingForFrame => "waitingForFrame",
        Phase::WaitingForResume => "waitingForResume",
        Phase::InspectOnly => "inspectOnly",
    };
    header(
        out,
        json!({
            "tick":s.tick, "epoch":s.epoch, "path":path, "phase":phase,
            "paused":s.paused, "changed":s.changed, "accepted":s.accepted, "events":s.events
        }),
    );
    Ok(())
}

fn align(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}

fn header(out: &mut Vec<u8>, meta: Value) {
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    serde_json::to_writer(&mut *out, &meta).expect("JSON metadata in memory");
    let len = u32::try_from(out.len() - 8).expect("scene metadata fits in 32 bits");
    out[4..8].copy_from_slice(&len.to_le_bytes());
    align(out);
}

fn floats(out: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn vertices(out: &mut Vec<u8>, data: &[Vertex]) {
    out.reserve(data.len() * VERTEX_BYTES);
    for v in data {
        floats(out, &v.position);
        floats(out, &v.normal);
        floats(out, &v.uv);
        out.extend_from_slice(&v.tint);
    }
}

fn assets(out: &mut Vec<u8>, a: Assets<'_>) -> Result<(), String> {
    let mut payload = 0;
    let mut textures = Vec::new();
    let mut images = Vec::new();
    for texture in a.textures {
        let (mime, bytes) = match texture {
            Texture::Png(bytes) => ("image/png", bytes),
            Texture::Jpeg(bytes) => ("image/jpeg", bytes),
        };
        textures.push(json!({"mime":mime, "bytes":bytes.len()}));
        payload += bytes.len().next_multiple_of(4);
        images.push(bytes);
    }
    let mut meshes = Vec::new();
    for (i, mesh) in a.meshes.iter().enumerate() {
        let n = mesh.vertices.len();
        if mesh.texture.is_some_and(|t| t >= textures.len())
            || !mesh.indices.len().is_multiple_of(3)
            || mesh.indices.iter().any(|&v| v as usize >= n)
        {
            return Err(format!("Invalid texture or triangle in mesh {i}"));
        }
        let joints = if let Some(skin) = &mesh.skin {
            if skin.influences.len() != n
                || !(1..=256).contains(&skin.joints)
                || skin
                    .influences
                    .iter()
                    .any(|s| s.joints.iter().any(|&j| usize::from(j) >= skin.joints))
            {
                return Err(format!("Invalid skin in mesh {i}"));
            }
            skin.joints
        } else {
            0
        };
        payload += n * VERTEX_BYTES + size_of_val(mesh.indices.as_slice());
        if joints != 0 {
            payload += n * SKIN_BYTES;
        }
        meshes.push(json!({
            "texture":mesh.texture, "vertices":n, "indices":mesh.indices.len(), "joints":joints
        }));
    }
    header(
        out,
        json!({"title":a.title, "controls":a.controls, "textures":textures, "meshes":meshes}),
    );
    out.reserve_exact(payload);
    for bytes in images {
        out.extend_from_slice(bytes);
        align(out);
    }
    for mesh in a.meshes {
        vertices(out, &mesh.vertices);
        if let Some(skin) = &mesh.skin {
            for influence in &skin.influences {
                out.extend_from_slice(&influence.joints);
                floats(out, &influence.weights);
            }
        }
        for i in &mesh.indices {
            out.extend_from_slice(&i.to_le_bytes());
        }
    }
    Ok(())
}

fn frame(out: &mut Vec<u8>, f: Frame<'_>) {
    let batches = |list: &[Batch<'_>]| {
        list.iter()
            .map(|b| json!({"texture":b.texture, "count":b.sprites.len()}))
            .collect::<Vec<_>>()
    };
    let models: Vec<_> = f
        .models
        .iter()
        .map(|m| {
            let patches: Vec<_> = m
                .patches
                .iter()
                .map(|p| json!({"start":p.start, "count":p.vertices.len()}))
                .collect();
            json!({"mesh":m.mesh, "instance":m.instance, "joints":m.joints.len(), "patches":patches})
        })
        .collect();
    header(
        out,
        json!({
            "tick":f.tick, "epoch":f.epoch, "camera":f.camera, "hud":f.hud,
            "before":batches(&f.before), "after":batches(&f.after), "models":models
        }),
    );
    for batch in f.before.iter().chain(&f.after) {
        for sprite in batch.sprites {
            floats(out, sprite);
        }
    }
    for model in f.models {
        floats(out, &model.transform);
        for joint in model.joints {
            floats(out, &joint);
        }
        for patch in model.patches {
            vertices(out, patch.vertices);
        }
    }
}
