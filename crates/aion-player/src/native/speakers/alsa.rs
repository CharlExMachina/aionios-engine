use super::{N, SAMPLE_RATE, Sink};
use alsa::{
    Direction, ValueOr,
    pcm::{Access, Format, HwParams, PCM},
};
use anyhow::{Result, ensure};
use std::thread::{Builder, JoinHandle};

pub(super) struct Output(Option<JoinHandle<()>>);

impl Output {
    pub(super) fn open(sink: Sink) -> Result<Self> {
        let pcm = device("default")?;
        let worker = Builder::new().name("aion-speakers".into()).spawn(move || {
            if let Err(error) = play(pcm, sink) {
                eprintln!("Speaker output failed. {error:#}");
            }
        })?;
        Ok(Self(Some(worker)))
    }
}

fn device(name: &str) -> Result<PCM> {
    let pcm = PCM::new(name, Direction::Playback, false)?;
    {
        let params = HwParams::any(&pcm)?;
        params.set_access(Access::RWInterleaved)?;
        params.set_channels(2)?;
        params.set_format(Format::float())?;
        params.set_rate(SAMPLE_RATE as u32, ValueOr::Nearest)?;
        params.set_period_size_near(N as i64, ValueOr::Nearest)?;
        params.set_buffer_size_near((4 * N) as i64)?;
        pcm.hw_params(&params)?;
    }
    Ok(pcm)
}

fn play(pcm: PCM, mut sink: Sink) -> Result<()> {
    let output = pcm.io_f32()?;
    let mut samples = [0f32; 2 * N];
    loop {
        if sink.block.is_none() {
            let Ok(next) = sink.stream.recv() else {
                return Ok(());
            };
            sink.block = Some(next);
            sink.index = 0;
        }
        let count = sink.write(&mut samples);
        let mut rest = &samples[..2 * count];
        while !rest.is_empty() {
            let written = match output.writei(rest) {
                Ok(n) => n,
                Err(error) => {
                    pcm.try_recover(error, true)?;
                    output.writei(rest)?
                }
            };
            ensure!(written > 0, "audio device accepted no frames");
            rest = &rest[written * 2..];
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take() {
            let _ = worker.join();
        }
    }
}

#[test]
fn linux_output_drains_the_final_short_block_on_close() -> Result<()> {
    use super::Block;
    let (sender, stream) = std::sync::mpsc::sync_channel(2);
    for used in [N, 34] {
        sender.send(Block {
            epoch: 0,
            samples: [0.125; N],
            used,
        })?;
    }
    drop(sender);
    let sink = Sink {
        stream,
        block: None,
        index: 0,
        epoch: Default::default(),
    };
    play(device("null")?, sink)
}
