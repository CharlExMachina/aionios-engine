use super::Mixer;
use aion_capture::{
    protocol::AUDIO_SIGNAL_FLOOR,
    take::{Action, DrawLog, Take},
    timeline::{Schedule, sample_boundary},
};
use aion_scene::Tone;
use anyhow::{Context, Result, ensure};
use std::io::Write;

struct Sink<W> {
    file: W,
    first: u64,
    cursor: u64,
    end: u64,
    audible: bool,
}

impl<W: Write> Sink<W> {
    fn until(&mut self, mixer: &mut Mixer, target: u64) -> Result<()> {
        let mut block = [0.; 4096];
        let mut bytes = [0; 16384];
        while self.cursor < target.min(self.end) {
            let n = (target.min(self.end) - self.cursor).min(block.len() as u64) as usize;
            mixer.mix(&mut block[..n]);
            let first = self.first.saturating_sub(self.cursor).min(n as u64) as usize;
            for (out, &v) in bytes
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(&block[first..n])
            {
                self.audible |= v.abs() > AUDIO_SIGNAL_FLOOR;
                out.copy_from_slice(&v.to_le_bytes());
            }
            self.file.write_all(&bytes[..4 * (n - first)])?;
            self.cursor += n as u64;
        }
        Ok(())
    }
}

fn boundary(take: &Take, log: Option<&DrawLog>, tick: u64) -> Result<u64> {
    let Some(log) = log else {
        return sample_boundary(tick - 1, take.hz());
    };
    let next = log.points.partition_point(|&(t, _)| t < tick);
    let (b, y) = log
        .points
        .get(next)
        .copied()
        .unwrap_or((take.end(), log.duration_us));
    let time = if next == 0 || tick == b {
        y
    } else {
        let (a, x) = log.points[next - 1];
        x + u64::try_from(u128::from(tick - a) * u128::from(y - x) / u128::from(b - a))?
    };
    sample_boundary(time, 1_000_000)
}

pub fn render(take: &Take, s: &Schedule, log: Option<&DrawLog>, file: impl Write) -> Result<bool> {
    let first = boundary(take, log, s.first)?;
    let mut sink = Sink {
        file,
        first,
        cursor: 0,
        end: first
            .checked_add(s.samples)
            .context("audio interval overflow")?,
        audible: false,
    };
    for (i, part) in take.segments().iter().enumerate() {
        let from = take
            .absolute(i, part.first())
            .context("missing scene start")?;
        if from >= s.end {
            break;
        }
        let until = if let Some(next) = take.segments().get(i + 1) {
            take.absolute(i + 1, next.first())
                .context("missing scene cut")?
        } else {
            take.end()
        };
        let limit = boundary(take, log, until.min(s.end))?.min(sink.end);
        if limit <= sink.first {
            sink.cursor = limit;
            continue;
        }
        let mut mixer = Mixer::default();
        let mut warm = Sink {
            file: std::io::sink(),
            first: 0,
            cursor: 0,
            end: sample_boundary(
                part.first() - part.anchor() - 1,
                u64::from(part.identity().hz),
            )?,
            audible: false,
        };
        let mut group = 0;
        for marker in &part.history().markers {
            let Action::Audio { cue } = &marker.action else {
                continue;
            };
            if marker.tick >= part.end() {
                break;
            }
            if marker.tick < part.first() {
                let tick = marker.tick.saturating_sub(part.anchor() + 1);
                warm.until(
                    &mut mixer,
                    sample_boundary(tick, u64::from(part.identity().hz))?,
                )?;
            } else {
                warm.until(&mut mixer, warm.end)?;
                let tick = take
                    .absolute(i, marker.tick)
                    .context("sound outside take")?;
                if tick >= s.end {
                    break;
                }
                sink.until(&mut mixer, boundary(take, log, tick)?)?;
            }
            let tones: Vec<Tone> = serde_json::from_value(cue.clone())?;
            mixer.start(group, &tones)?;
            group += 1;
        }
        warm.until(&mut mixer, warm.end)?;
        sink.until(&mut mixer, limit)?;
    }
    ensure!(sink.cursor == sink.end, "incomplete audio history");
    sink.file.flush()?;
    Ok(sink.audible)
}
