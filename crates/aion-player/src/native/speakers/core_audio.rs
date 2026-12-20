use super::{SAMPLE_RATE, Sink};
use anyhow::Result;
use coreaudio::audio_unit::{
    AudioUnit, Element, IOType, SampleFormat, Scope, StreamFormat,
    audio_format::LinearPcmFlags,
    render_callback::{self, data},
};
use objc2_audio_toolbox::kAudioUnitProperty_StreamFormat;

pub(super) struct Output {
    _unit: AudioUnit,
}

impl Output {
    pub(super) fn open(mut sink: Sink) -> Result<Self> {
        let mut unit = AudioUnit::new_uninitialized(IOType::DefaultOutput)?;
        let format = StreamFormat {
            sample_rate: SAMPLE_RATE as f64,
            sample_format: SampleFormat::F32,
            flags: LinearPcmFlags::IS_FLOAT | LinearPcmFlags::IS_PACKED,
            channels: 2,
        };
        unit.set_property(
            kAudioUnitProperty_StreamFormat,
            Scope::Input,
            Element::Output,
            Some(&format.to_asbd()),
        )?;
        type Stereo = render_callback::Args<data::Interleaved<f32>>;
        unit.set_render_callback(move |args: Stereo| {
            sink.write(args.data.buffer);
            Ok(())
        })?;
        unit.initialize()?;
        unit.start()?;
        Ok(Self { _unit: unit })
    }
}
