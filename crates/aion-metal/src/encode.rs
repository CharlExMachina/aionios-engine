use crate::device::{Buffer, ComputePipeline, Gpu, Raw, RenderPipeline, Sampler, Texture};
use crate::timing::Timestamps;
use anyhow::{Context, Result, bail, ensure};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLClearColor, MTLCommandBuffer, MTLCommandBufferStatus,
    MTLCommandEncoder, MTLCommandQueue, MTLComputeCommandEncoder, MTLCounterDontSample,
    MTLCullMode, MTLDevice, MTLIndexType, MTLLoadAction, MTLOrigin, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPassColorAttachmentDescriptor, MTLRenderPassDescriptor,
    MTLRenderPassSampleBufferAttachmentDescriptor, MTLRenderPipelineColorAttachmentDescriptor,
    MTLRenderPipelineDescriptor, MTLResourceOptions, MTLScissorRect, MTLSize, MTLStoreAction,
    MTLViewport, MTLWinding,
};

const SLOTS: usize = 31;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    Clear([f64; 4]),
    Keep,
}

pub struct Target<'a> {
    pub texture: &'a Texture,
    pub resolve: Option<&'a Texture>,
    pub load: Load,
    pub store: bool,
}

pub struct Pass<'a> {
    pub color: Target<'a>,
    pub depth: Option<&'a Texture>,
    pub timestamps: Option<Timestamps<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Done,
    Failed,
}

pub(crate) const fn state(status: MTLCommandBufferStatus) -> State {
    match status {
        MTLCommandBufferStatus::Completed => State::Done,
        MTLCommandBufferStatus::Error => State::Failed,
        _ => State::Running,
    }
}

const fn joined(upload: Option<State>, work: State) -> State {
    match (upload, work) {
        (Some(State::Failed), _) | (_, State::Failed) => State::Failed,
        (Some(State::Running), _) | (_, State::Running) => State::Running,
        _ => State::Done,
    }
}

fn failure(buffer: &ProtocolObject<dyn MTLCommandBuffer>) -> String {
    buffer
        .error()
        .map_or_else(|| "no error reported".into(), |e| crate::device::error(&e))
}

#[derive(Clone)]
pub struct Completion {
    upload: Option<Raw<dyn MTLCommandBuffer>>,
    buffer: Raw<dyn MTLCommandBuffer>,
}
impl Completion {
    pub fn state(&self) -> State {
        joined(
            self.upload.as_ref().map(|u| state(u.status())),
            state(self.buffer.status()),
        )
    }
    pub fn wait(&self) -> Result<()> {
        ensure!(
            self.buffer.status() != MTLCommandBufferStatus::NotEnqueued,
            "waiting on work that was never submitted"
        );
        if let Some(upload) = &self.upload {
            upload.waitUntilCompleted();
        }
        self.buffer.waitUntilCompleted();
        if let Some(upload) = self
            .upload
            .as_ref()
            .filter(|u| state(u.status()) == State::Failed)
        {
            bail!("staged writes for this work failed: {}", failure(upload));
        }
        match state(self.buffer.status()) {
            State::Done => Ok(()),
            _ => bail!("Metal command buffer failed: {}", failure(&self.buffer)),
        }
    }
}

pub struct Encoder {
    buffer: Raw<dyn MTLCommandBuffer>,
    pub(crate) owner: u64,
}

pub(crate) fn color_attachment(
    desc: &MTLRenderPassDescriptor,
) -> Retained<MTLRenderPassColorAttachmentDescriptor> {
    unsafe { desc.colorAttachments().objectAtIndexedSubscript(0) }
}

pub(crate) fn pipeline_color(
    desc: &MTLRenderPipelineDescriptor,
) -> Retained<MTLRenderPipelineColorAttachmentDescriptor> {
    unsafe { desc.colorAttachments().objectAtIndexedSubscript(0) }
}

fn sample_attachment(
    desc: &MTLRenderPassDescriptor,
) -> Retained<MTLRenderPassSampleBufferAttachmentDescriptor> {
    unsafe { desc.sampleBufferAttachments().objectAtIndexedSubscript(0) }
}

fn sample_pass_edges(a: &MTLRenderPassSampleBufferAttachmentDescriptor, start: usize, end: usize) {
    unsafe {
        a.setStartOfVertexSampleIndex(start);
        a.setEndOfVertexSampleIndex(MTLCounterDontSample);
        a.setStartOfFragmentSampleIndex(MTLCounterDontSample);
        a.setEndOfFragmentSampleIndex(end);
    }
}

fn store(store: bool, resolve: bool) -> MTLStoreAction {
    match (store, resolve) {
        (true, false) => MTLStoreAction::Store,
        (false, false) => MTLStoreAction::DontCare,
        (true, true) => MTLStoreAction::StoreAndMultisampleResolve,
        (false, true) => MTLStoreAction::MultisampleResolve,
    }
}

fn copy_from_texture(
    blit: &ProtocolObject<dyn MTLBlitCommandEncoder>,
    texture: &Texture,
    to: &ProtocolObject<dyn MTLBuffer>,
    pitch: usize,
) {
    let size = MTLSize {
        width: texture.width() as usize,
        height: texture.height() as usize,
        depth: 1,
    };
    let origin = MTLOrigin { x: 0, y: 0, z: 0 };
    let image = pitch * texture.height() as usize;
    unsafe {
        blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
            &texture.raw,
            0,
            0,
            origin,
            size,
            to,
            0,
            pitch,
            image,
        )
    }
}

fn copy_from_buffer(
    blit: &ProtocolObject<dyn MTLBlitCommandEncoder>,
    from: &Buffer,
    to: &ProtocolObject<dyn MTLBuffer>,
) {
    unsafe {
        blit.copyFromBuffer_sourceOffset_toBuffer_destinationOffset_size(
            &from.raw,
            0,
            to,
            0,
            from.size() as usize,
        )
    }
}

fn shared_bytes(buffer: &ProtocolObject<dyn MTLBuffer>, len: usize) -> Vec<u8> {
    let at = buffer.contents().cast::<u8>().as_ptr();
    unsafe { std::slice::from_raw_parts(at, len) }.to_vec()
}

pub struct Readback {
    buffer: Raw<dyn MTLBuffer>,
    done: Completion,
    pub pitch: usize,
}
impl Readback {
    pub fn bytes(self) -> Result<Vec<u8>> {
        self.done.wait()?;
        Ok(shared_bytes(&self.buffer, self.buffer.length()))
    }
}

impl Encoder {
    pub(crate) fn new(queue: &ProtocolObject<dyn MTLCommandQueue>, owner: u64) -> Result<Self> {
        let buffer = objc2::rc::autoreleasepool(|_| queue.commandBuffer())
            .context("Metal refused a command buffer")?;
        Ok(Self { buffer, owner })
    }

    pub(crate) fn commit(self, upload: Option<Raw<dyn MTLCommandBuffer>>) -> Completion {
        self.buffer.commit();
        Completion {
            upload,
            buffer: self.buffer,
        }
    }

    pub fn completion(&self) -> Completion {
        Completion {
            upload: None,
            buffer: self.buffer.clone(),
        }
    }

    pub(crate) fn present(&mut self, drawable: &ProtocolObject<dyn objc2_metal::MTLDrawable>) {
        self.buffer.presentDrawable(drawable);
    }

    pub fn render(&mut self, pass: &Pass) -> Result<RenderPass<'_>> {
        let c = &pass.color;
        same(self.owner, c.texture.owner)?;
        if let Some(r) = c.resolve {
            same(self.owner, r.owner)?;
        }
        if let Some(d) = pass.depth {
            same(self.owner, d.owner)?;
        }
        ensure!(
            c.resolve.is_none() || c.texture.samples() > 1,
            "only a multisampled target resolves"
        );
        let desc = MTLRenderPassDescriptor::new();
        let color = color_attachment(&desc);
        color.setTexture(Some(&c.texture.raw));
        if let Some(r) = c.resolve {
            ensure!(
                (r.width(), r.height(), r.format(), r.samples())
                    == (c.texture.width(), c.texture.height(), c.texture.format(), 1),
                "resolve target does not match its multisampled target"
            );
            color.setResolveTexture(Some(&r.raw));
        }
        match c.load {
            Load::Clear([red, green, blue, alpha]) => {
                color.setLoadAction(MTLLoadAction::Clear);
                color.setClearColor(MTLClearColor {
                    red,
                    green,
                    blue,
                    alpha,
                });
            }
            Load::Keep => color.setLoadAction(MTLLoadAction::Load),
        }
        color.setStoreAction(store(c.store, c.resolve.is_some()));
        if let Some(d) = pass.depth {
            ensure!(
                d.format().depth() && d.samples() == c.texture.samples(),
                "depth target does not match its color target"
            );
            let depth = desc.depthAttachment();
            depth.setTexture(Some(&d.raw));
            depth.setLoadAction(MTLLoadAction::Clear);
            depth.setClearDepth(1.);
            depth.setStoreAction(MTLStoreAction::DontCare);
        }
        if let Some(t) = &pass.timestamps {
            let a = sample_attachment(&desc);
            a.setSampleBuffer(Some(t.samples));
            sample_pass_edges(&a, t.start, t.end);
        }
        let encoder =
            objc2::rc::autoreleasepool(|_| self.buffer.renderCommandEncoderWithDescriptor(&desc))
                .context("Metal refused a render pass")?;
        Ok(RenderPass {
            encoder,
            owner: self.owner,
            _encoder: std::marker::PhantomData,
        })
    }

    pub fn compute(&mut self) -> Result<ComputePass<'_>> {
        let encoder = objc2::rc::autoreleasepool(|_| self.buffer.computeCommandEncoder())
            .context("Metal refused a compute pass")?;
        Ok(ComputePass {
            encoder,
            owner: self.owner,
            _encoder: std::marker::PhantomData,
        })
    }

    fn blit(&mut self) -> Result<Raw<dyn MTLBlitCommandEncoder>> {
        objc2::rc::autoreleasepool(|_| self.buffer.blitCommandEncoder())
            .context("Metal refused a blit pass")
    }

    pub fn fill(&mut self, buffer: &Buffer, len: u64, value: u8) -> Result<()> {
        same(self.owner, buffer.owner)?;
        ensure!(len <= buffer.size(), "fill past the end of a buffer");
        let blit = self.blit()?;
        blit.fillBuffer_range_value(
            &buffer.raw,
            objc2_foundation::NSRange::new(0, len as usize),
            value,
        );
        blit.endEncoding();
        Ok(())
    }

    fn shared(gpu: &Gpu, len: usize) -> Result<Raw<dyn MTLBuffer>> {
        gpu.device
            .newBufferWithLength_options(len.max(1), MTLResourceOptions::StorageModeShared)
            .with_context(|| format!("Metal could not allocate {len} readback bytes"))
    }

    pub fn read_buffer(&mut self, gpu: &Gpu, buffer: &Buffer) -> Result<Readback> {
        gpu.owns(self.owner)?;
        gpu.owns(buffer.owner)?;
        let to = Self::shared(gpu, buffer.size() as usize)?;
        let blit = self.blit()?;
        copy_from_buffer(&blit, buffer, &to);
        blit.endEncoding();
        Ok(Readback {
            buffer: to,
            done: self.completion(),
            pitch: buffer.size() as usize,
        })
    }

    pub fn read_texture(&mut self, gpu: &Gpu, texture: &Texture) -> Result<Readback> {
        gpu.owns(self.owner)?;
        gpu.owns(texture.owner)?;
        ensure!(
            texture.samples() == 1 && !texture.format().depth(),
            "only single-sample color textures are readable"
        );
        let pitch = (texture.width() * texture.format().bytes_per_pixel()) as usize;
        let to = Self::shared(gpu, pitch * texture.height() as usize)?;
        let blit = self.blit()?;
        copy_from_texture(&blit, texture, &to, pitch);
        blit.endEncoding();
        Ok(Readback {
            buffer: to,
            done: self.completion(),
            pitch,
        })
    }
}

pub struct RenderPass<'a> {
    encoder: Raw<dyn MTLRenderCommandEncoder>,
    owner: u64,
    _encoder: std::marker::PhantomData<&'a mut Encoder>,
}

fn same(owner: u64, other: u64) -> Result<()> {
    ensure!(
        owner == other,
        "a Metal object of one Gpu was bound in another Gpu's pass"
    );
    Ok(())
}

fn slot(index: usize, buffer: &Buffer, offset: u64) -> Result<()> {
    ensure!(
        index < SLOTS && offset < buffer.size(),
        "binding {index} at offset {offset} of a {} byte buffer",
        buffer.size()
    );
    Ok(())
}

fn bind_vertex_buffer(
    e: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    index: usize,
    buffer: &Buffer,
    offset: u64,
) {
    unsafe { e.setVertexBuffer_offset_atIndex(Some(&buffer.raw), offset as usize, index) }
}

fn bind_fragment_buffer(
    e: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    index: usize,
    buffer: &Buffer,
    offset: u64,
) {
    unsafe { e.setFragmentBuffer_offset_atIndex(Some(&buffer.raw), offset as usize, index) }
}

fn bind_fragment_texture(
    e: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    index: usize,
    texture: &Texture,
) {
    unsafe { e.setFragmentTexture_atIndex(Some(&texture.raw), index) }
}

fn bind_fragment_sampler(
    e: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    index: usize,
    sampler: &Sampler,
) {
    unsafe { e.setFragmentSamplerState_atIndex(Some(&sampler.raw), index) }
}

fn draw_triangles(e: &ProtocolObject<dyn MTLRenderCommandEncoder>, vertices: u32, instances: u32) {
    unsafe {
        e.drawPrimitives_vertexStart_vertexCount_instanceCount(
            MTLPrimitiveType::Triangle,
            0,
            vertices as usize,
            instances as usize,
        )
    }
}

fn draw_indexed_triangles(
    e: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    index: &Buffer,
    count: u32,
) {
    unsafe {
        e.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
            MTLPrimitiveType::Triangle,
            count as usize,
            MTLIndexType::UInt32,
            &index.raw,
            0,
        )
    }
}

impl RenderPass<'_> {
    pub fn pipeline(&mut self, p: &RenderPipeline) -> Result<()> {
        same(self.owner, p.owner)?;
        self.encoder.setRenderPipelineState(&p.state);
        self.encoder.setDepthStencilState(Some(&p.depth));
        self.encoder
            .setFrontFacingWinding(MTLWinding::CounterClockwise);
        self.encoder.setCullMode(if p.cull_back {
            MTLCullMode::Back
        } else {
            MTLCullMode::None
        });
        Ok(())
    }
    pub fn vertex_buffer(&mut self, index: usize, buffer: &Buffer, offset: u64) -> Result<()> {
        same(self.owner, buffer.owner)?;
        slot(index, buffer, offset)?;
        bind_vertex_buffer(&self.encoder, index, buffer, offset);
        Ok(())
    }
    pub fn fragment_buffer(&mut self, index: usize, buffer: &Buffer, offset: u64) -> Result<()> {
        same(self.owner, buffer.owner)?;
        slot(index, buffer, offset)?;
        bind_fragment_buffer(&self.encoder, index, buffer, offset);
        Ok(())
    }
    pub fn fragment_texture(&mut self, index: usize, texture: &Texture) -> Result<()> {
        same(self.owner, texture.owner)?;
        ensure!(
            index < SLOTS && texture.samples() == 1,
            "texture binding {index}"
        );
        bind_fragment_texture(&self.encoder, index, texture);
        Ok(())
    }
    pub fn fragment_sampler(&mut self, index: usize, sampler: &Sampler) -> Result<()> {
        same(self.owner, sampler.owner)?;
        ensure!(index < 16, "sampler binding {index}");
        bind_fragment_sampler(&self.encoder, index, sampler);
        Ok(())
    }
    pub fn viewport(&mut self, [x, y, w, h]: [u32; 4]) {
        self.encoder.setViewport(MTLViewport {
            originX: f64::from(x),
            originY: f64::from(y),
            width: f64::from(w),
            height: f64::from(h),
            znear: 0.,
            zfar: 1.,
        });
        self.encoder.setScissorRect(MTLScissorRect {
            x: x as usize,
            y: y as usize,
            width: w as usize,
            height: h as usize,
        });
    }
    pub fn draw(&mut self, vertices: u32, instances: u32) {
        if vertices > 0 && instances > 0 {
            draw_triangles(&self.encoder, vertices, instances);
        }
    }
    pub fn draw_indexed(&mut self, index: &Buffer, count: u32) -> Result<()> {
        same(self.owner, index.owner)?;
        ensure!(
            u64::from(count) * 4 <= index.size(),
            "{count} indices in a {} byte buffer",
            index.size()
        );
        if count > 0 {
            draw_indexed_triangles(&self.encoder, index, count);
        }
        Ok(())
    }
}

impl Drop for RenderPass<'_> {
    fn drop(&mut self) {
        self.encoder.endEncoding();
    }
}

pub struct ComputePass<'a> {
    encoder: Raw<dyn MTLComputeCommandEncoder>,
    owner: u64,
    _encoder: std::marker::PhantomData<&'a mut Encoder>,
}

fn bind_compute_buffer(
    e: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    index: usize,
    buffer: &Buffer,
) {
    unsafe { e.setBuffer_offset_atIndex(Some(&buffer.raw), 0, index) }
}

fn bind_compute_texture(
    e: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    index: usize,
    texture: &Texture,
) {
    unsafe { e.setTexture_atIndex(Some(&texture.raw), index) }
}

impl ComputePass<'_> {
    pub fn pipeline(&mut self, p: &ComputePipeline) -> Result<()> {
        same(self.owner, p.owner)?;
        self.encoder.setComputePipelineState(&p.state);
        Ok(())
    }
    pub fn buffer(&mut self, index: usize, buffer: &Buffer) -> Result<()> {
        same(self.owner, buffer.owner)?;
        slot(index, buffer, 0)?;
        bind_compute_buffer(&self.encoder, index, buffer);
        Ok(())
    }
    pub fn texture(&mut self, index: usize, texture: &Texture) -> Result<()> {
        same(self.owner, texture.owner)?;
        ensure!(
            index < SLOTS && texture.samples() == 1,
            "texture binding {index}"
        );
        bind_compute_texture(&self.encoder, index, texture);
        Ok(())
    }
    pub fn dispatch(&mut self, groups: [u32; 2], threads: [u32; 2]) {
        let size = |[x, y]: [u32; 2]| MTLSize {
            width: x as usize,
            height: y as usize,
            depth: 1,
        };
        self.encoder
            .dispatchThreadgroups_threadsPerThreadgroup(size(groups), size(threads));
    }
}

impl Drop for ComputePass<'_> {
    fn drop(&mut self) {
        self.encoder.endEncoding();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_actions_follow_store_and_resolve() {
        assert_eq!(store(true, false), MTLStoreAction::Store);
        assert_eq!(store(false, false), MTLStoreAction::DontCare);
        assert_eq!(
            store(true, true),
            MTLStoreAction::StoreAndMultisampleResolve
        );
        assert_eq!(store(false, true), MTLStoreAction::MultisampleResolve);
    }

    #[test]
    fn work_waits_on_and_fails_with_its_staged_writes() {
        use State::*;
        for (upload, work, want) in [
            (None, Done, Done),
            (None, Running, Running),
            (None, Failed, Failed),
            (Some(Done), Done, Done),
            (Some(Running), Done, Running),
            (Some(Done), Running, Running),
            (Some(Failed), Done, Failed),
            (Some(Failed), Running, Failed),
            (Some(Running), Failed, Failed),
        ] {
            assert_eq!(joined(upload, work), want, "{upload:?} {work:?}");
        }
    }

    #[test]
    fn only_a_completed_buffer_is_done_and_an_error_fails() {
        assert_eq!(state(MTLCommandBufferStatus::Completed), State::Done);
        assert_eq!(state(MTLCommandBufferStatus::Error), State::Failed);
        for s in [
            MTLCommandBufferStatus::NotEnqueued,
            MTLCommandBufferStatus::Enqueued,
            MTLCommandBufferStatus::Committed,
            MTLCommandBufferStatus::Scheduled,
        ] {
            assert_eq!(state(s), State::Running);
        }
    }
}
