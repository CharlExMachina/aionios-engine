use anyhow::{Context, Result, bail, ensure};
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSArray;
use objc2_metal::{
    MTLBinding, MTLBindingAccess, MTLBindingType, MTLBufferBinding, MTLTextureBinding,
    MTLTextureType,
};

pub(crate) const SLOTS: usize = 31;
pub(crate) const SAMPLERS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    Vertex,
    Instance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Per {
    Vertex,
    Instance,
    Thread,
}

impl From<Rate> for Per {
    fn from(rate: Rate) -> Self {
        match rate {
            Rate::Vertex => Self::Vertex,
            Rate::Instance => Self::Instance,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Need {
    pub(crate) slot: usize,
    pub(crate) size: u64,
    pub(crate) align: u64,
    pub(crate) per: Option<Per>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stage {
    pub(crate) buffers: Vec<Need>,
    pub(crate) textures: Vec<usize>,
    pub(crate) samplers: Vec<usize>,
}

fn buffer_binding(
    binding: &ProtocolObject<dyn MTLBinding>,
) -> Option<&ProtocolObject<dyn MTLBufferBinding>> {
    (binding.r#type() == MTLBindingType::Buffer).then(|| {
        let raw: *const ProtocolObject<dyn MTLBinding> = binding;
        unsafe { &*raw.cast::<ProtocolObject<dyn MTLBufferBinding>>() }
    })
}

fn texture_binding(
    binding: &ProtocolObject<dyn MTLBinding>,
) -> Option<&ProtocolObject<dyn MTLTextureBinding>> {
    (binding.r#type() == MTLBindingType::Texture).then(|| {
        let raw: *const ProtocolObject<dyn MTLBinding> = binding;
        unsafe { &*raw.cast::<ProtocolObject<dyn MTLTextureBinding>>() }
    })
}

pub(crate) fn stage(
    bindings: &NSArray<ProtocolObject<dyn MTLBinding>>,
    streams: &[(usize, Per)],
) -> Result<Stage> {
    let mut stage = Stage::default();
    for binding in bindings.iter().filter(|b| b.isUsed()) {
        let name = binding.name();
        let slot = binding.index();
        if let Some(b) = buffer_binding(&binding) {
            ensure!(slot < SLOTS, "buffer {name} at index {slot}");
            stage.buffers.push(Need {
                slot,
                size: b.bufferDataSize() as u64,
                align: (b.bufferAlignment() as u64).max(4),
                per: streams.iter().find(|s| s.0 == slot).map(|s| s.1),
            });
        } else if let Some(t) = texture_binding(&binding) {
            ensure!(
                slot < SLOTS
                    && t.textureType() == MTLTextureType::Type2D
                    && !t.isDepthTexture()
                    && t.arrayLength() == 1
                    && t.access() == MTLBindingAccess::ReadOnly,
                "texture {name} at index {slot}: only read-only single-sample color 2D textures bind"
            );
            stage.textures.push(slot);
        } else if binding.r#type() == MTLBindingType::Sampler {
            ensure!(slot < SAMPLERS, "sampler {name} at index {slot}");
            stage.samplers.push(slot);
        } else {
            bail!("{name} at index {slot} is a binding kind this API does not bind");
        }
    }
    for (slot, _) in streams {
        ensure!(
            stage.buffers.iter().any(|b| b.slot == *slot),
            "stream slot {slot} is not a buffer the function reads"
        );
    }
    Ok(stage)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Range {
    pub(crate) offset: u64,
    pub(crate) len: u64,
}

pub(crate) struct Bound {
    pub(crate) buffers: [Option<Range>; SLOTS],
    pub(crate) textures: [bool; SLOTS],
    pub(crate) samplers: [bool; SAMPLERS],
}

impl Default for Bound {
    fn default() -> Self {
        Self {
            buffers: [None; SLOTS],
            textures: [false; SLOTS],
            samplers: [false; SAMPLERS],
        }
    }
}

pub(crate) fn range(index: usize, size: u64, offset: u64) -> Result<Range> {
    ensure!(
        index < SLOTS,
        "buffer binding {index} is past Metal's {SLOTS} slots"
    );
    ensure!(
        offset.is_multiple_of(4) && offset < size,
        "buffer binding {index} at offset {offset} of a {size} byte buffer"
    );
    Ok(Range {
        offset,
        len: size - offset,
    })
}

pub(crate) fn texture_slot(index: usize) -> Result<()> {
    ensure!(
        index < SLOTS,
        "texture binding {index} is past Metal's {SLOTS} slots"
    );
    Ok(())
}

pub(crate) fn sampler_slot(index: usize) -> Result<()> {
    ensure!(
        index < SAMPLERS,
        "sampler binding {index} is past Metal's {SAMPLERS} slots"
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) vertices: u64,
    pub(crate) instances: u64,
    pub(crate) threads: u64,
}

pub(crate) fn check(stage: &Stage, bound: &Bound, counts: Counts) -> Result<()> {
    for need in &stage.buffers {
        let range = bound.buffers[need.slot]
            .with_context(|| format!("buffer slot {} is read but not bound", need.slot))?;
        ensure!(
            range.offset.is_multiple_of(need.align),
            "buffer slot {} is bound at offset {}, not a multiple of {}",
            need.slot,
            range.offset,
            need.align
        );
        let elements = match need.per {
            None => 1,
            Some(Per::Vertex) => counts.vertices,
            Some(Per::Instance) => counts.instances,
            Some(Per::Thread) => counts.threads,
        };
        let wanted = need.size.checked_mul(elements);
        ensure!(
            wanted.is_some_and(|w| w <= range.len),
            "buffer slot {} holds {} bytes, short of {elements} elements of {} bytes",
            need.slot,
            range.len,
            need.size
        );
    }
    for &slot in &stage.textures {
        ensure!(
            bound.textures[slot],
            "texture slot {slot} is read but not bound"
        );
    }
    for &slot in &stage.samplers {
        ensure!(
            bound.samplers[slot],
            "sampler slot {slot} is read but not bound"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(slot: usize, size: u64, per: Option<Per>) -> Need {
        Need {
            slot,
            size,
            align: 4,
            per,
        }
    }

    #[test]
    fn bindings_cover_what_the_function_reads() {
        let stage = Stage {
            buffers: vec![
                need(0, 16, None),
                need(1, 12, Some(Per::Vertex)),
                need(2, 64, Some(Per::Instance)),
                Need {
                    align: 16,
                    ..need(3, 4, None)
                },
            ],
            textures: vec![4],
            samplers: vec![2],
        };
        let counts = Counts {
            vertices: 3,
            instances: 2,
            threads: 0,
        };
        let mut bound = Bound::default();
        assert!(check(&stage, &bound, counts).is_err());
        bound.buffers[0] = Some(range(0, 32, 16).unwrap());
        bound.buffers[1] = Some(range(1, 36, 0).unwrap());
        bound.buffers[2] = Some(range(2, 128, 0).unwrap());
        bound.buffers[3] = Some(range(3, 64, 32).unwrap());
        bound.textures[4] = true;
        assert!(
            check(&stage, &bound, counts)
                .unwrap_err()
                .to_string()
                .contains("sampler slot 2")
        );
        bound.samplers[2] = true;
        check(&stage, &bound, counts).unwrap();
        let more = Counts {
            vertices: 4,
            ..counts
        };
        assert!(check(&stage, &bound, more).is_err());
        let wide = Counts {
            instances: u64::MAX,
            ..counts
        };
        assert!(check(&stage, &bound, wide).is_err());
        bound.buffers[0] = Some(range(0, 32, 28).unwrap());
        assert!(check(&stage, &bound, counts).is_err());
        bound.buffers[0] = Some(range(0, 32, 16).unwrap());
        bound.buffers[3] = Some(range(3, 64, 20).unwrap());
        assert!(
            check(&stage, &bound, counts)
                .unwrap_err()
                .to_string()
                .contains("multiple of 16")
        );
    }

    #[test]
    fn ranges_start_on_a_word_inside_the_buffer() {
        assert_eq!(range(0, 16, 12).unwrap(), Range { offset: 12, len: 4 });
        assert!(range(0, 16, 16).is_err());
        assert!(range(0, 16, 2).is_err());
        assert!(range(SLOTS, 16, 0).is_err());
        assert!(range(0, 16, u64::MAX - 3).is_err());
        assert!(texture_slot(SLOTS).is_err() && texture_slot(SLOTS - 1).is_ok());
        assert!(sampler_slot(SAMPLERS).is_err() && sampler_slot(SAMPLERS - 1).is_ok());
    }
}
