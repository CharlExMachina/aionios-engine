#![cfg(not(target_family = "wasm"))]
#[cfg(target_os = "macos")]
use aion_metal::{
    device::{Buffer, ComputePipeline, Gpu, Texture},
    encode::{Encoder, Host},
    format::Format as Pixels,
};
use anyhow::{Context, Result, ensure};
#[cfg(target_os = "macos")]
use std::io::Write;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    P010,
    Rgba,
}
impl Format {
    pub fn frame_bytes(self, width: u32, height: u32) -> Result<usize> {
        ensure!(width > 0 && height > 0, "empty video frame");
        let bytes = match self {
            Self::P010 => {
                ensure!(
                    width.is_multiple_of(2) && height.is_multiple_of(2),
                    "P010 needs even dimensions"
                );
                3
            }
            Self::Rgba => 4,
        };
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(bytes))
            .filter(|&n| n <= usize::MAX - 4)
            .context("video frame exceeds address space")
    }
}

#[cfg(target_os = "macos")]
struct Kernel {
    compute: ComputePipeline,
    grid: [u32; 2],
    offset: u64,
}

#[cfg(target_os = "macos")]
pub struct Tap {
    kernels: Vec<Kernel>,
    scene: Texture,
    packed: Buffer,
    host: Host,
}

#[cfg(target_os = "macos")]
impl Tap {
    pub fn new(gpu: &Gpu, scene: &Texture, format: Format) -> Result<Self> {
        ensure!(
            scene.format() == Pixels::Rgba16Float && scene.samples() == 1 && scene.mips() == 1,
            "capture requires a resolved single-level linear RGBA16F texture"
        );
        let (w, h) = (scene.width(), scene.height());
        let size = format.frame_bytes(w, h)? as u64 + 4;
        let library = gpu
            .library(include_str!("video.metal"))
            .context("cannot create video pipeline")?;
        let plans: &[(&str, [u32; 2], u64)] = match format {
            Format::P010 => &[
                ("luma", [w / 2, h], 4),
                (
                    "chroma",
                    [w / 2, h / 2],
                    4 + u64::from(w) * u64::from(h) * 2,
                ),
            ],
            Format::Rgba => &[("rgba", [w, h], 4)],
        };
        let kernels = plans
            .iter()
            .map(|&(name, grid, offset)| {
                Ok(Kernel {
                    compute: gpu
                        .compute_pipeline(&library, name, &[0])
                        .context("cannot create video pipeline")?,
                    grid,
                    offset,
                })
            })
            .collect::<Result<_>>()?;
        let packed = gpu.buffer(size).context("cannot bind video output")?;
        let host = gpu
            .host(size as usize)
            .context("cannot allocate video readback")?;
        Ok(Self {
            kernels,
            scene: scene.clone(),
            packed,
            host,
        })
    }

    pub fn bytes(&self) -> usize {
        self.packed.size() as usize - 4
    }

    pub fn write(&mut self, gpu: &Gpu, mut sink: impl Write) -> Result<()> {
        self.read(gpu, |_| Ok(()), |data| Ok(sink.write_all(data)?))
    }

    pub fn confirmed(self) -> Result<ConfirmedTap> {
        let mut prior = Vec::new();
        prior.try_reserve_exact(self.bytes())?;
        Ok(ConfirmedTap { tap: self, prior })
    }

    fn read<T>(
        &mut self,
        gpu: &Gpu,
        draw: impl FnOnce(&mut Encoder) -> Result<()>,
        consume: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let mut enc = gpu.encoder()?;
        draw(&mut enc)?;
        enc.fill(&self.packed, 4, 0)?;
        {
            let mut pass = enc.compute()?;
            pass.texture(0, &self.scene)?;
            pass.buffer(1, &self.packed, 0)?;
            for k in &self.kernels {
                pass.pipeline(&k.compute)?;
                pass.buffer(0, &self.packed, k.offset)?;
                pass.dispatch(k.grid, [8, 8])?;
            }
        }
        let readback = enc.read_buffer(&self.packed, &mut self.host)?;
        gpu.submit(enc)?;
        let view = readback.bytes()?;
        ensure!(view[..4] == [0u8; 4], "nonfinite light in capture source");
        consume(&view[4..])
    }
}

#[cfg(target_os = "macos")]
pub struct ConfirmedTap {
    tap: Tap,
    prior: Vec<u8>,
}

#[cfg(target_os = "macos")]
impl ConfirmedTap {
    pub const MAX_DRAWS: u32 = 5;

    pub fn bytes(&self) -> usize {
        self.tap.bytes()
    }

    pub fn write(
        &mut self,
        gpu: &Gpu,
        mut draw: impl FnMut(&mut Encoder) -> Result<()>,
        mut sink: impl Write,
    ) -> Result<u32> {
        self.prior.clear();
        for n in 1..=Self::MAX_DRAWS {
            let confirmed = self.tap.read(gpu, &mut draw, |data| {
                if self.prior == data {
                    sink.write_all(data)?;
                    return Ok(true);
                }
                self.prior.clear();
                self.prior.extend_from_slice(data);
                Ok(false)
            })?;
            if confirmed {
                return Ok(n);
            }
        }
        anyhow::bail!("unstable GPU picture after {} draws", Self::MAX_DRAWS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_packed_sizes() {
        assert_eq!(Format::default(), Format::P010);
        assert_eq!(Format::P010.frame_bytes(3840, 2160).unwrap(), 24_883_200);
        assert_eq!(Format::Rgba.frame_bytes(117, 319).unwrap(), 149_292);
        assert!(Format::P010.frame_bytes(101, 10).is_err());
        assert!(Format::P010.frame_bytes(16, 0).is_err());
        assert!(Format::Rgba.frame_bytes(u32::MAX, u32::MAX).is_err());
    }
}
