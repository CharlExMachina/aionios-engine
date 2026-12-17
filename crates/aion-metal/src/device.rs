use crate::encode::{Completion, Encoder};
use crate::format::Format;
use anyhow::{Context, Result, bail, ensure};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::{NSRange, NSString};
use objc2_metal::{
    MTLBlendFactor, MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder,
    MTLCommandQueue, MTLCompareFunction, MTLComputePipelineState, MTLCounterSamplingPoint,
    MTLCreateSystemDefaultDevice, MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice,
    MTLFunction, MTLLibrary, MTLLoadAction, MTLOrigin, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions, MTLSamplerAddressMode,
    MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerMipFilter, MTLSamplerState, MTLSize,
    MTLStorageMode, MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureType,
    MTLTextureUsage,
};
use std::cell::RefCell;
use std::ptr::NonNull;

pub(crate) type Raw<T> = Retained<ProtocolObject<T>>;

#[derive(Clone, Debug)]
pub struct Info {
    pub name: String,
    pub registry_id: u64,
    pub unified_memory: bool,
    pub low_power: bool,
    pub removable: bool,
}

#[derive(Clone)]
pub struct Buffer {
    pub(crate) raw: Raw<dyn MTLBuffer>,
    size: u64,
}
impl Buffer {
    pub fn size(&self) -> u64 {
        self.size
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureDesc {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    pub mips: u32,
    pub samples: u32,
}

#[derive(Clone)]
pub struct Texture {
    pub(crate) raw: Raw<dyn MTLTexture>,
    desc: TextureDesc,
}
impl Texture {
    pub(crate) fn wrap(raw: Raw<dyn MTLTexture>, format: Format) -> Self {
        let desc = TextureDesc {
            width: raw.width() as u32,
            height: raw.height() as u32,
            format,
            mips: raw.mipmapLevelCount() as u32,
            samples: raw.sampleCount() as u32,
        };
        Self { raw, desc }
    }
    pub fn width(&self) -> u32 {
        self.desc.width
    }
    pub fn height(&self) -> u32 {
        self.desc.height
    }
    pub fn format(&self) -> Format {
        self.desc.format
    }
    pub fn samples(&self) -> u32 {
        self.desc.samples
    }
    pub fn mips(&self) -> u32 {
        self.desc.mips
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Repeat,
    Clamp,
}

#[derive(Clone)]
pub struct Sampler {
    pub(crate) raw: Raw<dyn MTLSamplerState>,
}

pub struct Library {
    raw: Raw<dyn MTLLibrary>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Premultiplied,
}

pub struct PipelineDesc<'a> {
    pub library: &'a Library,
    pub vertex: &'a str,
    pub fragment: &'a str,
    pub format: Format,
    pub blend: Option<Blend>,
    pub depth: Option<bool>,
    pub samples: u32,
    pub cull_back: bool,
}

pub struct RenderPipeline {
    pub(crate) state: Raw<dyn MTLRenderPipelineState>,
    pub(crate) depth: Raw<dyn MTLDepthStencilState>,
    pub(crate) cull_back: bool,
}

pub struct ComputePipeline {
    pub(crate) state: Raw<dyn MTLComputePipelineState>,
}

enum Op {
    Zero(Buffer),
    Clear(Texture),
    Buffer {
        dst: Buffer,
        offset: u64,
        at: usize,
        len: usize,
    },
    Texture {
        dst: Texture,
        level: u32,
        at: usize,
    },
}

#[derive(Default)]
struct Staged {
    bytes: Vec<u8>,
    ops: Vec<Op>,
}
impl Staged {
    fn stage(&mut self, data: &[u8]) -> usize {
        let at = self.bytes.len().next_multiple_of(16);
        self.bytes.resize(at, 0);
        self.bytes.extend_from_slice(data);
        at
    }
}

pub struct Gpu {
    pub(crate) device: Raw<dyn MTLDevice>,
    pub(crate) queue: Raw<dyn MTLCommandQueue>,
    pub info: Info,
    pub timestamps: bool,
    staged: RefCell<Staged>,
}

fn staging(device: &ProtocolObject<dyn MTLDevice>, bytes: &[u8]) -> Option<Raw<dyn MTLBuffer>> {
    let at = NonNull::from(bytes).cast();
    unsafe {
        device.newBufferWithBytes_length_options(
            at,
            bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }
}

fn describe_texture(desc: &MTLTextureDescriptor, d: &TextureDesc) {
    unsafe {
        desc.setWidth(d.width as usize);
        desc.setHeight(d.height as usize);
        desc.setMipmapLevelCount(d.mips as usize);
        desc.setSampleCount(d.samples as usize);
    }
}

fn copy_buffer(
    blit: &ProtocolObject<dyn MTLBlitCommandEncoder>,
    from: &ProtocolObject<dyn MTLBuffer>,
    at: usize,
    to: &Buffer,
    offset: u64,
    len: usize,
) {
    unsafe {
        blit.copyFromBuffer_sourceOffset_toBuffer_destinationOffset_size(
            from,
            at,
            &to.raw,
            offset as usize,
            len,
        )
    }
}

fn copy_to_texture(
    blit: &ProtocolObject<dyn MTLBlitCommandEncoder>,
    from: &ProtocolObject<dyn MTLBuffer>,
    at: usize,
    to: &Texture,
    level: u32,
) {
    let (w, h) = level_size(&to.desc, level);
    let row = w as usize * to.format().bytes_per_pixel() as usize;
    let size = MTLSize {
        width: w as usize,
        height: h as usize,
        depth: 1,
    };
    let origin = MTLOrigin { x: 0, y: 0, z: 0 };
    unsafe {
        blit.copyFromBuffer_sourceOffset_sourceBytesPerRow_sourceBytesPerImage_sourceSize_toTexture_destinationSlice_destinationLevel_destinationOrigin(
            from,
            at,
            row,
            row * h as usize,
            size,
            &to.raw,
            0,
            level as usize,
            origin,
        )
    }
}

fn clear_level(
    buffer: &ProtocolObject<dyn MTLCommandBuffer>,
    texture: &Texture,
    level: u32,
) -> Result<()> {
    let desc = MTLRenderPassDescriptor::new();
    let color = crate::encode::color_attachment(&desc);
    color.setTexture(Some(&texture.raw));
    color.setLevel(level as usize);
    color.setLoadAction(MTLLoadAction::Clear);
    color.setStoreAction(MTLStoreAction::Store);
    buffer
        .renderCommandEncoderWithDescriptor(&desc)
        .context("Metal refused a clear pass")?
        .endEncoding();
    Ok(())
}

fn level_size(desc: &TextureDesc, level: u32) -> (u32, u32) {
    ((desc.width >> level).max(1), (desc.height >> level).max(1))
}

fn level_bytes(desc: &TextureDesc, level: u32) -> usize {
    let (w, h) = level_size(desc, level);
    w as usize * h as usize * desc.format.bytes_per_pixel() as usize
}

fn mip_limit(width: u32, height: u32) -> u32 {
    u32::BITS - width.max(height).leading_zeros()
}

fn checked(desc: &TextureDesc) -> Result<()> {
    ensure!(
        (1..=16384).contains(&desc.width) && (1..=16384).contains(&desc.height),
        "texture size {}x{} outside 1..=16384",
        desc.width,
        desc.height
    );
    ensure!(
        matches!(desc.samples, 1 | 4),
        "{} samples: Metal targets here use 1 or 4",
        desc.samples
    );
    ensure!(
        (1..=mip_limit(desc.width, desc.height)).contains(&desc.mips)
            && (desc.samples == 1 || desc.mips == 1),
        "{} mip levels for {}x{} at {} samples",
        desc.mips,
        desc.width,
        desc.height,
        desc.samples
    );
    Ok(())
}

pub(crate) fn error(e: &objc2_foundation::NSError) -> String {
    e.localizedDescription().to_string()
}

fn function(library: &Library, name: &str) -> Result<Raw<dyn MTLFunction>> {
    library
        .raw
        .newFunctionWithName(&NSString::from_str(name))
        .with_context(|| format!("MSL library has no function {name}"))
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let device = MTLCreateSystemDefaultDevice().context("no Metal device")?;
        let queue = device.newCommandQueue().context("no Metal command queue")?;
        let info = Info {
            name: device.name().to_string(),
            registry_id: device.registryID(),
            unified_memory: device.hasUnifiedMemory(),
            low_power: device.isLowPower(),
            removable: device.isRemovable(),
        };
        let timestamps = device.supportsCounterSampling(MTLCounterSamplingPoint::AtStageBoundary)
            && crate::timing::timestamp_set(&device).is_some();
        Ok(Self {
            device,
            queue,
            info,
            timestamps,
            staged: RefCell::default(),
        })
    }

    pub fn buffer(&self, size: u64) -> Result<Buffer> {
        ensure!(
            size > 0 && size.is_multiple_of(4),
            "buffer size {size} is not a positive multiple of 4"
        );
        let raw = self
            .device
            .newBufferWithLength_options(size as usize, MTLResourceOptions::StorageModePrivate)
            .with_context(|| format!("Metal could not allocate {size} bytes"))?;
        let buffer = Buffer { raw, size };
        self.staged.borrow_mut().ops.push(Op::Zero(buffer.clone()));
        Ok(buffer)
    }

    pub fn buffer_with(&self, bytes: &[u8]) -> Result<Buffer> {
        let buffer = self.buffer((bytes.len() as u64).next_multiple_of(4).max(4))?;
        self.stage_write(&buffer, 0, bytes);
        Ok(buffer)
    }

    pub fn write(&self, buffer: &Buffer, offset: u64, bytes: &[u8]) {
        assert!(
            offset.is_multiple_of(4)
                && (bytes.len() as u64).is_multiple_of(4)
                && offset + bytes.len() as u64 <= buffer.size,
            "write of {} bytes at {offset} into a {} byte buffer",
            bytes.len(),
            buffer.size
        );
        self.stage_write(buffer, offset, bytes);
    }

    fn stage_write(&self, buffer: &Buffer, offset: u64, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let mut staged = self.staged.borrow_mut();
        let at = staged.stage(bytes);
        staged.ops.push(Op::Buffer {
            dst: buffer.clone(),
            offset,
            at,
            len: bytes.len(),
        });
    }

    pub fn texture(&self, desc: TextureDesc) -> Result<Texture> {
        checked(&desc)?;
        let d = MTLTextureDescriptor::new();
        d.setTextureType(if desc.samples > 1 {
            MTLTextureType::Type2DMultisample
        } else {
            MTLTextureType::Type2D
        });
        d.setPixelFormat(desc.format.metal());
        describe_texture(&d, &desc);
        d.setStorageMode(MTLStorageMode::Private);
        d.setUsage(MTLTextureUsage::ShaderRead | MTLTextureUsage::RenderTarget);
        let raw = self
            .device
            .newTextureWithDescriptor(&d)
            .with_context(|| format!("Metal could not allocate a {desc:?} texture"))?;
        let texture = Texture { raw, desc };
        if !desc.format.depth() {
            self.staged
                .borrow_mut()
                .ops
                .push(Op::Clear(texture.clone()));
        }
        Ok(texture)
    }

    pub fn write_texture(&self, texture: &Texture, level: u32, bytes: &[u8]) {
        assert!(
            texture.samples() == 1
                && level < texture.mips()
                && bytes.len() == level_bytes(&texture.desc, level),
            "{} bytes do not fill level {level} of a {:?} texture",
            bytes.len(),
            texture.desc
        );
        let mut staged = self.staged.borrow_mut();
        let at = staged.stage(bytes);
        staged.ops.push(Op::Texture {
            dst: texture.clone(),
            level,
            at,
        });
    }

    pub fn sampler(&self, wrap: Wrap, anisotropy: u16) -> Result<Sampler> {
        let d = MTLSamplerDescriptor::new();
        let mode = match wrap {
            Wrap::Repeat => MTLSamplerAddressMode::Repeat,
            Wrap::Clamp => MTLSamplerAddressMode::ClampToEdge,
        };
        d.setSAddressMode(mode);
        d.setTAddressMode(mode);
        d.setMinFilter(MTLSamplerMinMagFilter::Linear);
        d.setMagFilter(MTLSamplerMinMagFilter::Linear);
        d.setMipFilter(MTLSamplerMipFilter::Linear);
        d.setLodMaxClamp(32.);
        d.setMaxAnisotropy(usize::from(anisotropy.clamp(1, 16)));
        let raw = self
            .device
            .newSamplerStateWithDescriptor(&d)
            .context("Metal refused a sampler")?;
        Ok(Sampler { raw })
    }

    pub fn library(&self, source: &str) -> Result<Library> {
        let raw = self
            .device
            .newLibraryWithSource_options_error(&NSString::from_str(source), None)
            .map_err(|e| anyhow::anyhow!("MSL rejected: {}", error(&e)))?;
        Ok(Library { raw })
    }

    pub fn render_pipeline(&self, p: &PipelineDesc) -> Result<RenderPipeline> {
        ensure!(matches!(p.samples, 1 | 4), "{} samples", p.samples);
        let d = MTLRenderPipelineDescriptor::new();
        d.setVertexFunction(Some(&*function(p.library, p.vertex)?));
        d.setFragmentFunction(Some(&*function(p.library, p.fragment)?));
        d.setRasterSampleCount(p.samples as usize);
        let color = crate::encode::pipeline_color(&d);
        color.setPixelFormat(p.format.metal());
        if let Some(blend) = p.blend {
            let source = match blend {
                Blend::Normal => MTLBlendFactor::SourceAlpha,
                Blend::Premultiplied => MTLBlendFactor::One,
            };
            color.setBlendingEnabled(true);
            color.setSourceRGBBlendFactor(source);
            color.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            color.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            color.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        }
        let ds = MTLDepthStencilDescriptor::new();
        if let Some(write) = p.depth {
            d.setDepthAttachmentPixelFormat(Format::Depth32Float.metal());
            ds.setDepthCompareFunction(MTLCompareFunction::LessEqual);
            ds.setDepthWriteEnabled(write);
        }
        let state = self
            .device
            .newRenderPipelineStateWithDescriptor_error(&d)
            .map_err(|e| {
                anyhow::anyhow!(
                    "pipeline {}/{} rejected: {}",
                    p.vertex,
                    p.fragment,
                    error(&e)
                )
            })?;
        let depth = self
            .device
            .newDepthStencilStateWithDescriptor(&ds)
            .context("Metal refused a depth state")?;
        Ok(RenderPipeline {
            state,
            depth,
            cull_back: p.cull_back,
        })
    }

    pub fn compute_pipeline(&self, library: &Library, name: &str) -> Result<ComputePipeline> {
        let f = function(library, name)?;
        let state = self
            .device
            .newComputePipelineStateWithFunction_error(&f)
            .map_err(|e| anyhow::anyhow!("kernel {name} rejected: {}", error(&e)))?;
        Ok(ComputePipeline { state })
    }

    pub fn encoder(&self) -> Result<Encoder> {
        Encoder::new(&self.queue)
    }

    fn flush(&self) -> Result<()> {
        let Staged { bytes, ops } = std::mem::take(&mut *self.staged.borrow_mut());
        if ops.is_empty() {
            return Ok(());
        }
        let source = match bytes.is_empty() {
            true => None,
            false => Some(staging(&self.device, &bytes).context("Metal refused a staging buffer")?),
        };
        objc2::rc::autoreleasepool(|_| -> Result<()> {
            let buffer = self
                .queue
                .commandBuffer()
                .context("Metal refused a command buffer")?;
            let mut blit: Option<Raw<dyn MTLBlitCommandEncoder>> = None;
            for op in &ops {
                if let Op::Clear(t) = op {
                    if let Some(b) = blit.take() {
                        b.endEncoding();
                    }
                    for level in 0..t.mips() {
                        clear_level(&buffer, t, level)?;
                    }
                    continue;
                }
                let b = match blit.take() {
                    Some(b) => b,
                    None => buffer
                        .blitCommandEncoder()
                        .context("Metal refused a blit encoder")?,
                };
                match (op, source.as_deref()) {
                    (Op::Zero(dst), _) => {
                        b.fillBuffer_range_value(&dst.raw, NSRange::new(0, dst.size as usize), 0)
                    }
                    (
                        Op::Buffer {
                            dst,
                            offset,
                            at,
                            len,
                        },
                        Some(from),
                    ) => copy_buffer(&b, from, *at, dst, *offset, *len),
                    (Op::Texture { dst, level, at }, Some(from)) => {
                        copy_to_texture(&b, from, *at, dst, *level)
                    }
                    _ => bail!("staged copy without staged bytes"),
                }
                blit = Some(b);
            }
            if let Some(b) = blit {
                b.endEncoding();
            }
            buffer.commit();
            Ok(())
        })
    }

    pub fn submit(&self, encoder: Encoder) -> Result<Completion> {
        self.flush()?;
        Ok(encoder.commit())
    }

    pub fn wait(&self) -> Result<()> {
        self.submit(self.encoder()?)?.wait()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(width: u32, height: u32, mips: u32, samples: u32) -> TextureDesc {
        TextureDesc {
            width,
            height,
            format: Format::Rgba8Unorm,
            mips,
            samples,
        }
    }

    #[test]
    fn texture_shapes_are_checked_before_metal_sees_them() {
        assert!(checked(&desc(512, 256, 10, 1)).is_ok());
        assert!(checked(&desc(512, 256, 11, 1)).is_err());
        assert!(checked(&desc(1, 1, 1, 4)).is_ok());
        assert!(checked(&desc(8, 8, 2, 4)).is_err());
        assert!(checked(&desc(8, 8, 1, 2)).is_err());
        assert!(checked(&desc(0, 8, 1, 1)).is_err());
        assert!(checked(&desc(16385, 8, 1, 1)).is_err());
        assert_eq!(level_size(&desc(512, 256, 10, 1), 9), (1, 1));
        assert_eq!(level_bytes(&desc(5, 3, 2, 1), 1), 2 * 4);
    }

    #[test]
    fn staged_bytes_start_on_sixteen_byte_boundaries() {
        let mut s = Staged::default();
        assert_eq!(s.stage(&[1; 3]), 0);
        assert_eq!(s.stage(&[2; 20]), 16);
        assert_eq!(s.stage(&[3; 1]), 48);
        assert_eq!(s.bytes.len(), 49);
        assert_eq!(&s.bytes[16..20], &[2; 4]);
    }
}
