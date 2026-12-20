pub use crate::bind::Rate;
use crate::bind::{Per, Stage};
use crate::encode::{Completion, Encoder, Host};
use crate::format::Format;
use aion_present::device::{Device, Memory, Probe};
use anyhow::{Context, Result, bail, ensure};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::{NSRange, NSString};
use objc2_metal::{
    MTLBlendFactor, MTLBlitCommandEncoder, MTLBuffer, MTLClearColor, MTLCommandBuffer,
    MTLCommandEncoder, MTLCommandQueue, MTLCompareFunction, MTLComputePipelineDescriptor,
    MTLComputePipelineState, MTLCounterSamplingPoint, MTLCreateSystemDefaultDevice,
    MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice, MTLFunction, MTLLibrary,
    MTLLoadAction, MTLOrigin, MTLPipelineOption, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions, MTLSamplerAddressMode,
    MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerMipFilter, MTLSamplerState, MTLSize,
    MTLStorageMode, MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureType,
    MTLTextureUsage,
};
use objc2_metal::{MTLCompileOptions, MTLMathMode};
use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_GPU: AtomicU64 = AtomicU64::new(1);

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
    pub(crate) owner: u64,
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
    pub(crate) owner: u64,
}
impl Texture {
    pub(crate) fn wrap(raw: Raw<dyn MTLTexture>, format: Format, owner: u64) -> Self {
        let desc = TextureDesc {
            width: raw.width() as u32,
            height: raw.height() as u32,
            format,
            mips: raw.mipmapLevelCount() as u32,
            samples: raw.sampleCount() as u32,
        };
        Self { raw, desc, owner }
    }
    pub fn desc(&self) -> TextureDesc {
        self.desc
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

pub(crate) mod sealed {
    pub trait Surface {
        fn texture(&self) -> &super::Texture;
    }
}

pub trait Surface: sealed::Surface {}

impl sealed::Surface for Texture {
    fn texture(&self) -> &Texture {
        self
    }
}
impl Surface for Texture {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Repeat,
    Clamp,
}

#[derive(Clone)]
pub struct Sampler {
    pub(crate) raw: Raw<dyn MTLSamplerState>,
    pub(crate) owner: u64,
}

pub struct Library {
    raw: Raw<dyn MTLLibrary>,
    owner: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Premultiplied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Ignore,
    Less,
    LessEqual,
}

pub struct PipelineDesc<'a> {
    pub library: &'a Library,
    pub vertex: &'a str,
    pub fragment: &'a str,
    pub format: Format,
    pub blend: Option<Blend>,
    pub depth: Option<Depth>,
    pub samples: u32,
    pub cull_back: bool,
    pub streams: &'a [(usize, Rate)],
}

pub(crate) struct Layout {
    pub(crate) format: Format,
    pub(crate) samples: u32,
    pub(crate) depth: bool,
    pub(crate) vertex: Stage,
    pub(crate) fragment: Stage,
}

pub struct RenderPipeline {
    pub(crate) state: Raw<dyn MTLRenderPipelineState>,
    pub(crate) depth: Raw<dyn MTLDepthStencilState>,
    pub(crate) cull_back: bool,
    pub(crate) owner: u64,
    pub(crate) layout: Rc<Layout>,
}

pub(crate) struct Kernel {
    pub(crate) stage: Stage,
    pub(crate) threads: u64,
}

pub struct ComputePipeline {
    pub(crate) state: Raw<dyn MTLComputePipelineState>,
    pub(crate) owner: u64,
    pub(crate) kernel: Rc<Kernel>,
}

#[derive(Clone)]
pub struct IndexBuffer {
    pub(crate) buffer: Buffer,
    count: u32,
    vertices: u32,
}
impl IndexBuffer {
    pub fn count(&self) -> u32 {
        self.count
    }
    pub fn vertices(&self) -> u32 {
        self.vertices
    }
}

fn indexed(indices: &[u32], vertices: u32) -> Result<u32> {
    let count = u32::try_from(indices.len()).context("more than u32::MAX indices")?;
    ensure!(count > 0, "an index buffer holds at least one index");
    if let Some((at, i)) = indices.iter().enumerate().find(|(_, i)| **i >= vertices) {
        bail!("index {i} at {at} is not below the {vertices} vertices it draws");
    }
    Ok(count)
}

enum Copy {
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
    zero: Vec<Buffer>,
    clear: Vec<Texture>,
    copies: Vec<Copy>,
}
impl Staged {
    fn is_empty(&self) -> bool {
        self.zero.is_empty() && self.clear.is_empty() && self.copies.is_empty()
    }

    fn stage(&mut self, data: &[u8], limit: u64) -> Result<usize> {
        let at = self.bytes.len().next_multiple_of(16);
        let end = at.checked_add(data.len());
        ensure!(
            end.is_some_and(|end| end as u64 <= limit),
            "staging {} more bytes after {} exceeds the {limit} byte buffer limit",
            data.len(),
            self.bytes.len()
        );
        self.bytes.resize(at, 0);
        self.bytes.extend_from_slice(data);
        Ok(at)
    }
}

pub struct Gpu {
    pub(crate) device: Raw<dyn MTLDevice>,
    pub(crate) queue: Raw<dyn MTLCommandQueue>,
    pub(crate) id: u64,
    pub info: Info,
    pub timestamps: bool,
    limit: u64,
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

pub(crate) fn new_texture(
    device: &ProtocolObject<dyn MTLDevice>,
    desc: TextureDesc,
    owner: u64,
) -> Result<Texture> {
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
    let raw = device
        .newTextureWithDescriptor(&d)
        .with_context(|| format!("Metal could not allocate a {desc:?} texture"))?;
    Ok(Texture { raw, desc, owner })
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
    color.setClearColor(MTLClearColor {
        red: 0.,
        green: 0.,
        blue: 0.,
        alpha: 0.,
    });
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

const REFLECT: MTLPipelineOption =
    MTLPipelineOption(MTLPipelineOption::BindingInfo.0 | MTLPipelineOption::BufferTypeInfo.0);

pub(crate) fn error(e: &objc2_foundation::NSError) -> String {
    e.localizedDescription().to_string()
}

fn written(offset: u64, len: u64, size: u64) -> Result<()> {
    ensure!(
        offset.is_multiple_of(4) && len.is_multiple_of(4),
        "write of {len} bytes at {offset} is not word aligned"
    );
    ensure!(
        offset <= size && len <= size - offset,
        "write of {len} bytes at {offset} runs past a {size} byte buffer"
    );
    Ok(())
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
        Self::from_device(device)
    }

    pub(crate) fn replacement(&self) -> Result<Self> {
        let devices = objc2_metal::MTLCopyAllDevices();
        let other = (0..devices.count())
            .map(|i| devices.objectAtIndex(i))
            .find(|d| d.registryID() != self.info.registry_id)
            .context("no replacement Metal device")?;
        Self::from_device(other)
    }

    fn from_device(device: Raw<dyn MTLDevice>) -> Result<Self> {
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
            limit: device.maxBufferLength() as u64,
            device,
            queue,
            id: NEXT_GPU.fetch_add(1, Ordering::Relaxed),
            info,
            timestamps,
            staged: RefCell::default(),
        })
    }

    pub(crate) fn owns(&self, owner: u64) -> Result<()> {
        ensure!(
            owner == self.id,
            "a Metal object of one Gpu was used with another"
        );
        Ok(())
    }

    pub fn buffer(&self, size: u64) -> Result<Buffer> {
        ensure!(
            size > 0 && size.is_multiple_of(4),
            "buffer size {size} is not a positive multiple of 4"
        );
        ensure!(
            size <= self.limit,
            "buffer size {size} exceeds the {} byte device limit",
            self.limit
        );
        let raw = self
            .device
            .newBufferWithLength_options(size as usize, MTLResourceOptions::StorageModePrivate)
            .with_context(|| format!("Metal could not allocate {size} bytes"))?;
        let buffer = Buffer {
            raw,
            size,
            owner: self.id,
        };
        self.staged.borrow_mut().zero.push(buffer.clone());
        Ok(buffer)
    }

    pub fn buffer_with(&self, bytes: &[u8]) -> Result<Buffer> {
        let buffer = self.buffer(bytes.len() as u64)?;
        self.write(&buffer, 0, bytes)?;
        Ok(buffer)
    }

    pub fn pending(&self) -> u64 {
        self.staged.borrow().bytes.len() as u64
    }

    pub fn write(&self, buffer: &Buffer, offset: u64, bytes: &[u8]) -> Result<()> {
        self.owns(buffer.owner)?;
        written(offset, bytes.len() as u64, buffer.size)?;
        if bytes.is_empty() {
            return Ok(());
        }
        let mut staged = self.staged.borrow_mut();
        let at = staged.stage(bytes, self.limit)?;
        staged.copies.push(Copy::Buffer {
            dst: buffer.clone(),
            offset,
            at,
            len: bytes.len(),
        });
        Ok(())
    }

    pub fn texture(&self, desc: TextureDesc) -> Result<Texture> {
        let texture = new_texture(&self.device, desc, self.id)?;
        if !desc.format.depth() {
            self.staged.borrow_mut().clear.push(texture.clone());
        }
        Ok(texture)
    }

    pub fn write_texture(&self, texture: &Texture, level: u32, bytes: &[u8]) -> Result<()> {
        self.owns(texture.owner)?;
        ensure!(
            texture.samples() == 1
                && !texture.format().depth()
                && level < texture.mips()
                && bytes.len() == level_bytes(&texture.desc, level),
            "{} bytes do not fill level {level} of a {:?} texture",
            bytes.len(),
            texture.desc
        );
        let mut staged = self.staged.borrow_mut();
        let at = staged.stage(bytes, self.limit)?;
        staged.copies.push(Copy::Texture {
            dst: texture.clone(),
            level,
            at,
        });
        Ok(())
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
        Ok(Sampler {
            raw,
            owner: self.id,
        })
    }

    pub fn library(&self, source: &str) -> Result<Library> {
        ensure!(
            objc2::available!(macos = 15.0),
            "Metal math that keeps NaN and infinities needs macOS 15 or later"
        );
        let options = MTLCompileOptions::new();
        options.setMathMode(MTLMathMode::Relaxed);
        let raw = self
            .device
            .newLibraryWithSource_options_error(&NSString::from_str(source), Some(&options))
            .map_err(|e| anyhow::anyhow!("MSL rejected: {}", error(&e)))?;
        Ok(Library {
            raw,
            owner: self.id,
        })
    }

    pub fn host(&self, len: usize) -> Result<Host> {
        ensure!(
            len > 0 && len as u64 <= self.limit,
            "readback buffer of {len} bytes outside 1 to {}",
            self.limit
        );
        let raw = self
            .device
            .newBufferWithLength_options(len, MTLResourceOptions::StorageModeShared)
            .with_context(|| format!("Metal could not allocate {len} readback bytes"))?;
        Ok(Host::new(raw, len, self.id))
    }

    pub fn index_buffer(&self, indices: &[u32], vertices: u32) -> Result<IndexBuffer> {
        let count = indexed(indices, vertices)?;
        let bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        Ok(IndexBuffer {
            buffer: self.buffer_with(&bytes)?,
            count,
            vertices,
        })
    }

    pub fn render_pipeline(&self, p: &PipelineDesc) -> Result<RenderPipeline> {
        self.owns(p.library.owner)?;
        ensure!(matches!(p.samples, 1 | 4), "{} samples", p.samples);
        ensure!(
            !p.format.depth(),
            "{:?} is a depth format, not a color target",
            p.format
        );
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
        if let Some(depth) = p.depth {
            d.setDepthAttachmentPixelFormat(Format::Depth32Float.metal());
            let (compare, write) = match depth {
                Depth::Ignore => (MTLCompareFunction::Always, false),
                Depth::Less => (MTLCompareFunction::Less, true),
                Depth::LessEqual => (MTLCompareFunction::LessEqual, true),
            };
            ds.setDepthCompareFunction(compare);
            ds.setDepthWriteEnabled(write);
        }
        let mut reflection = None;
        let state = self
            .device
            .newRenderPipelineStateWithDescriptor_options_reflection_error(
                &d,
                REFLECT,
                Some(&mut reflection),
            )
            .map_err(|e| {
                anyhow::anyhow!(
                    "pipeline {}/{} rejected: {}",
                    p.vertex,
                    p.fragment,
                    error(&e)
                )
            })?;
        let reflection = reflection.context("Metal returned no pipeline reflection")?;
        let streams: Vec<(usize, Per)> = p.streams.iter().map(|&(s, r)| (s, r.into())).collect();
        let layout = Layout {
            format: p.format,
            samples: p.samples,
            depth: p.depth.is_some(),
            vertex: crate::bind::stage(&reflection.vertexBindings(), &streams)
                .with_context(|| format!("vertex function {}", p.vertex))?,
            fragment: crate::bind::stage(&reflection.fragmentBindings(), &[])
                .with_context(|| format!("fragment function {}", p.fragment))?,
        };
        let depth = self
            .device
            .newDepthStencilStateWithDescriptor(&ds)
            .context("Metal refused a depth state")?;
        Ok(RenderPipeline {
            state,
            depth,
            cull_back: p.cull_back,
            owner: self.id,
            layout: Rc::new(layout),
        })
    }

    pub fn compute_pipeline(
        &self,
        library: &Library,
        name: &str,
        grid: &[usize],
    ) -> Result<ComputePipeline> {
        self.owns(library.owner)?;
        let d = MTLComputePipelineDescriptor::new();
        d.setComputeFunction(Some(&*function(library, name)?));
        let mut reflection = None;
        let state = self
            .device
            .newComputePipelineStateWithDescriptor_options_reflection_error(
                &d,
                REFLECT,
                Some(&mut reflection),
            )
            .map_err(|e| anyhow::anyhow!("kernel {name} rejected: {}", error(&e)))?;
        let reflection = reflection.context("Metal returned no kernel reflection")?;
        let streams: Vec<(usize, Per)> = grid.iter().map(|&s| (s, Per::Thread)).collect();
        let stage = crate::bind::stage(&reflection.bindings(), &streams)
            .with_context(|| format!("kernel {name}"))?;
        Ok(ComputePipeline {
            owner: self.id,
            kernel: Rc::new(Kernel {
                stage,
                threads: state.maxTotalThreadsPerThreadgroup() as u64,
            }),
            state,
        })
    }

    pub fn encoder(&self) -> Result<Encoder> {
        Encoder::new(&self.queue, self.id)
    }

    fn flush(&self) -> Result<Option<Raw<dyn MTLCommandBuffer>>> {
        self.upload(
            |bytes| staging(&self.device, bytes),
            || self.queue.commandBuffer(),
        )
    }

    fn upload(
        &self,
        allocate: impl FnOnce(&[u8]) -> Option<Raw<dyn MTLBuffer>>,
        command: impl FnOnce() -> Option<Raw<dyn MTLCommandBuffer>>,
    ) -> Result<Option<Raw<dyn MTLCommandBuffer>>> {
        let staged = self.staged.borrow();
        if staged.is_empty() {
            return Ok(None);
        }
        let source = match staged.copies.is_empty() {
            true => None,
            false => Some(allocate(&staged.bytes).context("Metal refused a staging buffer")?),
        };
        let buffer = objc2::rc::autoreleasepool(|_| -> Result<_> {
            let buffer = command().context("Metal refused a command buffer")?;
            encode_staged(&buffer, &staged, source.as_deref())?;
            Ok(buffer)
        })?;
        drop(staged);
        *self.staged.borrow_mut() = Staged::default();
        buffer.commit();
        Ok(Some(buffer))
    }

    pub fn submit(&self, encoder: Encoder) -> Result<Completion> {
        self.owns(encoder.owner)?;
        encoder.idle()?;
        let upload = self.flush()?;
        Ok(encoder.commit(upload))
    }

    pub fn wait(&self) -> Result<()> {
        self.submit(self.encoder()?)?.wait()
    }
}

fn encode_staged(
    buffer: &ProtocolObject<dyn MTLCommandBuffer>,
    staged: &Staged,
    source: Option<&ProtocolObject<dyn MTLBuffer>>,
) -> Result<()> {
    for t in &staged.clear {
        for level in 0..t.mips() {
            clear_level(buffer, t, level)?;
        }
    }
    if staged.zero.is_empty() && source.is_none() {
        return Ok(());
    }
    let blit = buffer
        .blitCommandEncoder()
        .context("Metal refused a blit encoder")?;
    for dst in &staged.zero {
        blit.fillBuffer_range_value(&dst.raw, NSRange::new(0, dst.size as usize), 0);
    }
    if let Some(from) = source {
        for copy in &staged.copies {
            match copy {
                Copy::Buffer {
                    dst,
                    offset,
                    at,
                    len,
                } => copy_buffer(&blit, from, *at, dst, *offset, *len),
                Copy::Texture { dst, level, at } => copy_to_texture(&blit, from, *at, dst, *level),
            }
        }
    }
    blit.endEncoding();
    Ok(())
}

pub const MODEL_UNREAD: &str = "sysctl hw.model returned no name";
pub const CPU_UNREAD: &str = "sysctl machdep.cpu.brand_string returned no name";

pub(crate) fn read_sysctl_string(name: &std::ffi::CStr) -> Option<String> {
    let mut len = 0usize;
    let mut bytes = Vec::new();
    unsafe {
        let null = std::ptr::null_mut();
        if libc::sysctlbyname(name.as_ptr(), null, &mut len, null, 0) != 0 {
            return None;
        }
        bytes.resize(len, 0u8);
        if libc::sysctlbyname(name.as_ptr(), bytes.as_mut_ptr().cast(), &mut len, null, 0) != 0 {
            return None;
        }
    }
    bytes.truncate(len);
    let text = std::ffi::CStr::from_bytes_until_nul(&bytes)
        .ok()?
        .to_str()
        .ok()?;
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

fn sysctl_name(name: &std::ffi::CStr, reason: &'static str) -> Probe<String> {
    read_sysctl_string(name).map_or(Probe::Unknown(reason), Probe::Known)
}

pub fn describe(_: aion_build::Dev, gpu: &Gpu) -> Device {
    let memory = objc2_foundation::NSProcessInfo::processInfo().physicalMemory();
    Device {
        model: sysctl_name(c"hw.model", MODEL_UNREAD),
        memory: Probe::Known(Memory::Exact(memory)),
        cpu: sysctl_name(c"machdep.cpu.brand_string", CPU_UNREAD),
        gpu: Probe::Known(gpu.info.name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sysctl_reads_names_and_reports_each_reason_for_an_unknown_one() {
        for (name, reason) in [
            (c"hw.model", MODEL_UNREAD),
            (c"machdep.cpu.brand_string", CPU_UNREAD),
        ] {
            assert!(
                matches!(sysctl_name(name, reason), Probe::Known(n) if !n.is_empty()),
                "{name:?}"
            );
            assert_eq!(
                sysctl_name(c"aion.no.such.name", reason),
                Probe::Unknown(reason)
            );
        }
        let gpu = Gpu::new().unwrap();
        let mac = describe(aion_build::dev().unwrap(), &gpu);
        assert!(matches!(mac.memory, Probe::Known(Memory::Exact(b)) if b >= 1 << 30));
        assert_eq!(mac.gpu, Probe::Known(gpu.info.name.clone()));
        assert!(mac.line().contains(&format!("GPU {}", gpu.info.name)));
    }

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
    fn staged_bytes_start_on_sixteen_byte_boundaries_within_the_limit() {
        let mut s = Staged::default();
        assert_eq!(s.stage(&[1; 3], 64).unwrap(), 0);
        assert_eq!(s.stage(&[2; 20], 64).unwrap(), 16);
        assert_eq!(s.stage(&[3; 1], 64).unwrap(), 48);
        assert_eq!(s.bytes.len(), 49);
        assert_eq!(&s.bytes[16..20], &[2; 4]);
        assert!(
            s.stage(&[4; 1], 64)
                .unwrap_err()
                .to_string()
                .contains("limit")
        );
        assert_eq!(s.bytes.len(), 49);
        assert_eq!(s.stage(&[5; 0], 64).unwrap(), 64);
        let mut s = Staged::default();
        assert_eq!(s.stage(&[6; 64], 64).unwrap(), 0);
        assert!(s.stage(&[7; 1], 64).is_err());
    }

    #[test]
    fn write_ranges_use_checked_arithmetic() {
        assert!(written(12, 4, 16).is_ok());
        assert!(written(16, 0, 16).is_ok());
        assert!(written(12, 8, 16).is_err());
        assert!(written(20, 0, 16).is_err());
        assert!(written(u64::MAX - 3, 8, 16).is_err());
        assert!(written(u64::MAX - 3, 8, u64::MAX).is_err());
        assert!(written(2, 4, 16).is_err());
        assert!(written(0, 6, 16).is_err());
    }

    fn read(gpu: &Gpu, buffer: &Buffer) -> Vec<u8> {
        let mut host = gpu.host(buffer.size() as usize).unwrap();
        let mut encoder = gpu.encoder().unwrap();
        let readback = encoder.read_buffer(buffer, &mut host).unwrap();
        gpu.submit(encoder).unwrap();
        readback.bytes().unwrap().to_vec()
    }

    #[test]
    fn writes_land_up_to_the_exact_end_and_reject_overruns() {
        let gpu = Gpu::new().unwrap();
        let buffer = gpu.buffer(16).unwrap();
        gpu.write(&buffer, 12, &[1, 2, 3, 4]).unwrap();
        assert!(gpu.write(&buffer, 12, &[9; 8]).is_err());
        assert!(gpu.write(&buffer, u64::MAX - 3, &[9; 8]).is_err());
        assert!(gpu.write(&buffer, 16, &[9; 4]).is_err());
        gpu.write(&buffer, 16, &[]).unwrap();
        assert!(gpu.buffer(gpu.limit + 4).is_err());
        let mut want = [0; 16];
        want[12..].copy_from_slice(&[1, 2, 3, 4]);
        assert_eq!(read(&gpu, &buffer), want);
    }

    #[test]
    fn staged_bytes_stay_pending_until_a_submission_uploads_them() {
        let gpu = Gpu::new().unwrap();
        let buffer = gpu.buffer(16).unwrap();
        assert_eq!(gpu.pending(), 0);
        gpu.write(&buffer, 0, &[1; 4]).unwrap();
        gpu.write(&buffer, 4, &[2; 4]).unwrap();
        assert_eq!(gpu.pending(), 20);
        gpu.submit(gpu.encoder().unwrap()).unwrap().wait().unwrap();
        assert_eq!(gpu.pending(), 0);
    }

    #[test]
    fn buffers_from_bytes_take_whole_words() {
        let gpu = Gpu::new().unwrap();
        for len in 0..=5u8 {
            let bytes: Vec<u8> = (1..=len).collect();
            match gpu.buffer_with(&bytes) {
                Ok(buffer) => {
                    assert_eq!(len, 4);
                    assert_eq!(buffer.size(), 4);
                    assert_eq!(read(&gpu, &buffer), bytes);
                }
                Err(e) => {
                    assert_ne!(len, 4);
                    assert!(e.to_string().contains("multiple of 4"), "{e}");
                }
            }
        }
    }

    #[test]
    fn a_failed_upload_keeps_its_writes_for_the_next_submission() {
        let gpu = Gpu::new().unwrap();
        let buffer = gpu.buffer_with(&[7; 8]).unwrap();
        assert!(gpu.upload(|_| None, || gpu.queue.commandBuffer()).is_err());
        assert!(
            gpu.upload(|b| staging(&gpu.device, b), || None)
                .unwrap_err()
                .to_string()
                .contains("command buffer")
        );
        assert!(gpu.buffer(gpu.limit + 4).is_err());
        gpu.write(&buffer, 4, &[9; 4]).unwrap();
        assert_eq!(read(&gpu, &buffer), [7, 7, 7, 7, 9, 9, 9, 9]);
        assert!(gpu.staged.borrow().is_empty());
        assert!(gpu.upload(|_| None, || None).unwrap().is_none());
    }

    #[test]
    fn libraries_keep_nan_and_infinity_through_arithmetic() {
        let gpu = Gpu::new().unwrap();
        let library = gpu
            .library(
                "kernel void k(const device float* x [[buffer(0)]], device uint* out [[buffer(1)]], \
                 uint i [[thread_position_in_grid]]) { \
                 float v = x[i]; \
                 out[i] = uint(metal::isnan(v)) | uint(metal::isinf(v)) << 1u | uint(metal::isfinite(v)) << 2u \
                 | uint(metal::isnan(v - v)) << 3u; }",
            )
            .unwrap();
        let kernel = gpu.compute_pipeline(&library, "k", &[0, 1]).unwrap();
        let values = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1., 0.];
        let input = gpu
            .buffer_with(&values.map(f32::to_le_bytes).concat())
            .unwrap();
        let out = gpu.buffer(4 * values.len() as u64).unwrap();
        let mut encoder = gpu.encoder().unwrap();
        {
            let mut pass = encoder.compute().unwrap();
            pass.pipeline(&kernel).unwrap();
            pass.buffer(0, &input, 0).unwrap();
            pass.buffer(1, &out, 0).unwrap();
            pass.dispatch([values.len() as u32, 1], [8, 1]).unwrap();
        }
        gpu.submit(encoder).unwrap();
        let flags: Vec<u32> = read(&gpu, &out)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        assert_eq!(flags, [9, 10, 10, 4, 4]);
    }

    #[test]
    fn new_color_textures_read_as_transparent_black() {
        let gpu = Gpu::new().unwrap();
        for format in [Format::Rgba8Unorm, Format::Bgra8Unorm, Format::Rgba16Float] {
            let texture = gpu
                .texture(TextureDesc {
                    format,
                    ..desc(3, 2, 2, 1)
                })
                .unwrap();
            assert_eq!(
                crate::present::read(&gpu, &texture).unwrap(),
                [[0.; 4]; 6],
                "{format:?}"
            );
        }
    }

    #[test]
    fn objects_stay_with_the_gpu_that_made_them() {
        let a = Gpu::new().unwrap();
        let b = Gpu::new().unwrap();
        assert_ne!(a.id, b.id);
        let buffer = a.buffer(16).unwrap();
        let texture = a.texture(desc(1, 1, 1, 1)).unwrap();
        assert!(b.write(&buffer, 0, &[0; 4]).is_err());
        assert!(b.write_texture(&texture, 0, &[0; 4]).is_err());
        let library = a.library("kernel void k() {}").unwrap();
        assert!(b.compute_pipeline(&library, "k", &[]).is_err());
        assert!(a.compute_pipeline(&library, "k", &[]).is_ok());
        assert!(b.submit(a.encoder().unwrap()).is_err());
        let mut theirs_host = b.host(16).unwrap();
        let mut ours = a.host(16).unwrap();
        let mut encoder = a.encoder().unwrap();
        assert!(encoder.read_buffer(&buffer, &mut theirs_host).is_err());
        assert!(encoder.read_texture(&texture, &mut theirs_host).is_err());
        let readback = encoder.read_buffer(&buffer, &mut ours).unwrap();
        a.submit(encoder).unwrap();
        assert_eq!(readback.bytes().unwrap(), [0; 16]);
        let theirs = b.buffer(16).unwrap();
        let target = b.texture(desc(1, 1, 1, 1)).unwrap();
        let mut encoder = a.encoder().unwrap();
        let pass = |texture| crate::encode::Pass {
            color: crate::encode::Target {
                texture,
                resolve: None,
                load: crate::encode::Load::Keep,
                store: true,
            },
            depth: None,
            timestamps: None,
        };
        assert!(encoder.render(&pass(&target)).is_err());
        assert!(encoder.fill(&theirs, 4, 0).is_err());
        {
            let mut compute = encoder.compute().unwrap();
            assert!(compute.buffer(0, &theirs, 0).is_err());
            assert!(compute.texture(0, &target).is_err());
            assert!(
                compute
                    .pipeline(
                        &b.compute_pipeline(&b.library("kernel void k() {}").unwrap(), "k", &[])
                            .unwrap()
                    )
                    .is_err()
            );
        }
        {
            let mut render = encoder.render(&pass(&texture)).unwrap();
            assert!(render.vertex_buffer(0, &theirs, 0).is_err());
            assert!(render.fragment_texture(0, &target).is_err());
            assert!(
                render
                    .fragment_sampler(0, &b.sampler(Wrap::Clamp, 1).unwrap())
                    .is_err()
            );
        }
        a.submit(encoder).unwrap().wait().unwrap();
        b.wait().unwrap();
    }
}
