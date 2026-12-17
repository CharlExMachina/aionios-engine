use crate::bind::{Bound, Counts, check, range, sampler_slot, texture_slot};
use crate::device::{
    Buffer, ComputePipeline, IndexBuffer, Kernel, Layout, Raw, RenderPipeline, Sampler, Surface,
    Texture,
};
use crate::format::Format;
use crate::timing::Timestamps;
use anyhow::{Context, Result, bail, ensure};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLClearColor, MTLCommandBuffer, MTLCommandBufferStatus,
    MTLCommandEncoder, MTLCommandQueue, MTLComputeCommandEncoder, MTLCounterDontSample,
    MTLCullMode, MTLIndexType, MTLLoadAction, MTLOrigin, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLRenderPassColorAttachmentDescriptor, MTLRenderPassDescriptor,
    MTLRenderPassSampleBufferAttachmentDescriptor, MTLRenderPipelineColorAttachmentDescriptor,
    MTLRenderPipelineDescriptor, MTLScissorRect, MTLSize, MTLStoreAction, MTLViewport, MTLWinding,
};
use std::rc::{Rc, Weak};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    Clear([f64; 4]),
    Keep,
}

pub struct Target<'a> {
    pub texture: &'a dyn Surface,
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
pub(crate) enum State {
    Running,
    Done,
    Failed,
    Abandoned,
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
        (_, State::Abandoned) => State::Abandoned,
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
    encoder: Weak<()>,
}
impl Completion {
    pub(crate) fn state(&self) -> State {
        let status = self.buffer.status();
        let work =
            if status == MTLCommandBufferStatus::NotEnqueued && self.encoder.strong_count() == 0 {
                State::Abandoned
            } else {
                state(status)
            };
        joined(self.upload.as_ref().map(|u| state(u.status())), work)
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        std::ptr::eq(&*self.buffer, &*other.buffer)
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
    open: Option<Raw<dyn MTLCommandEncoder>>,
    alive: Rc<()>,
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

fn shared_bytes(buffer: &ProtocolObject<dyn MTLBuffer>, len: usize) -> &[u8] {
    let at = buffer.contents().cast::<u8>().as_ptr();
    unsafe { std::slice::from_raw_parts(at, len) }
}

pub struct Host {
    raw: Raw<dyn MTLBuffer>,
    len: usize,
    owner: u64,
}
impl Host {
    pub(crate) fn new(raw: Raw<dyn MTLBuffer>, len: usize, owner: u64) -> Self {
        Self { raw, len, owner }
    }
}

pub struct Readback<'a> {
    host: &'a mut Host,
    done: Completion,
    len: usize,
    pub pitch: usize,
}
impl<'a> Readback<'a> {
    pub fn bytes(self) -> Result<&'a [u8]> {
        self.done.wait()?;
        let host: &'a Host = self.host;
        Ok(shared_bytes(&host.raw, self.len))
    }
}

impl Encoder {
    pub(crate) fn new(queue: &ProtocolObject<dyn MTLCommandQueue>, owner: u64) -> Result<Self> {
        let buffer = objc2::rc::autoreleasepool(|_| queue.commandBuffer())
            .context("Metal refused a command buffer")?;
        Ok(Self {
            buffer,
            owner,
            open: None,
            alive: Rc::new(()),
        })
    }

    pub(crate) fn idle(&self) -> Result<()> {
        ensure!(
            self.open.is_none(),
            "a pass of this encoder is still open: its guard was never dropped"
        );
        Ok(())
    }

    pub(crate) fn commit(self, upload: Option<Raw<dyn MTLCommandBuffer>>) -> Completion {
        self.buffer.commit();
        Completion {
            upload,
            buffer: self.buffer.clone(),
            encoder: Rc::downgrade(&self.alive),
        }
    }

    pub(crate) fn completion(&self) -> Completion {
        Completion {
            upload: None,
            buffer: self.buffer.clone(),
            encoder: Rc::downgrade(&self.alive),
        }
    }

    pub(crate) fn present(&mut self, drawable: &ProtocolObject<dyn objc2_metal::MTLDrawable>) {
        self.buffer.presentDrawable(drawable);
    }

    pub fn render(&mut self, pass: &Pass) -> Result<RenderPass<'_>> {
        self.idle()?;
        let c = &pass.color;
        let texture = c.texture.texture();
        same(self.owner, texture.owner)?;
        ensure!(
            !texture.format().depth(),
            "{:?} is a depth format, not a color target",
            texture.format()
        );
        let desc = MTLRenderPassDescriptor::new();
        let color = color_attachment(&desc);
        color.setTexture(Some(&texture.raw));
        if let Some(r) = c.resolve {
            same(self.owner, r.owner)?;
            ensure!(texture.samples() > 1, "only a multisampled target resolves");
            ensure!(
                (r.width(), r.height(), r.format(), r.samples())
                    == (texture.width(), texture.height(), texture.format(), 1),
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
            same(self.owner, d.owner)?;
            ensure!(
                d.format().depth()
                    && (d.width(), d.height(), d.samples())
                        == (texture.width(), texture.height(), texture.samples()),
                "depth target does not match its color target"
            );
            let depth = desc.depthAttachment();
            depth.setTexture(Some(&d.raw));
            depth.setLoadAction(MTLLoadAction::Clear);
            depth.setClearDepth(1.);
            depth.setStoreAction(MTLStoreAction::DontCare);
        }
        let stamps = pass.timestamps.as_ref().and_then(|t| Some((t, t.next()?)));
        if let Some((_, (samples, pair))) = &stamps {
            let a = sample_attachment(&desc);
            a.setSampleBuffer(Some(samples));
            sample_pass_edges(&a, 2 * pair, 2 * pair + 1);
        }
        let encoder =
            objc2::rc::autoreleasepool(|_| self.buffer.renderCommandEncoderWithDescriptor(&desc))
                .context("Metal refused a render pass")?;
        if let Some((t, _)) = stamps {
            t.attach(self.completion());
        }
        self.open = Some(ProtocolObject::from_retained(encoder.clone()));
        Ok(RenderPass {
            target: Shape {
                format: texture.format(),
                width: texture.width(),
                height: texture.height(),
                samples: texture.samples(),
                depth: pass.depth.is_some(),
            },
            encoder,
            parent: self,
            pipeline: None,
            vertex: Bound::default(),
            fragment: Bound::default(),
        })
    }

    pub fn compute(&mut self) -> Result<ComputePass<'_>> {
        self.idle()?;
        let encoder = objc2::rc::autoreleasepool(|_| self.buffer.computeCommandEncoder())
            .context("Metal refused a compute pass")?;
        self.open = Some(ProtocolObject::from_retained(encoder.clone()));
        Ok(ComputePass {
            encoder,
            parent: self,
            pipeline: None,
            bound: Bound::default(),
        })
    }

    fn blit(&mut self) -> Result<Raw<dyn MTLBlitCommandEncoder>> {
        self.idle()?;
        objc2::rc::autoreleasepool(|_| self.buffer.blitCommandEncoder())
            .context("Metal refused a blit pass")
    }

    pub fn fill(&mut self, buffer: &Buffer, len: u64, value: u8) -> Result<()> {
        same(self.owner, buffer.owner)?;
        ensure!(
            len.is_multiple_of(4) && len <= buffer.size(),
            "fill of {len} bytes in a {} byte buffer",
            buffer.size()
        );
        if len == 0 {
            return Ok(());
        }
        let blit = self.blit()?;
        blit.fillBuffer_range_value(
            &buffer.raw,
            objc2_foundation::NSRange::new(0, len as usize),
            value,
        );
        blit.endEncoding();
        Ok(())
    }

    fn fitting<'a>(&self, host: &'a mut Host, len: usize) -> Result<&'a mut Host> {
        same(self.owner, host.owner)?;
        ensure!(
            len <= host.len,
            "{len} bytes do not fit a {} byte readback buffer",
            host.len
        );
        Ok(host)
    }

    pub fn read_buffer<'a>(&mut self, buffer: &Buffer, into: &'a mut Host) -> Result<Readback<'a>> {
        same(self.owner, buffer.owner)?;
        let len = buffer.size() as usize;
        let host = self.fitting(into, len)?;
        let blit = self.blit()?;
        copy_from_buffer(&blit, buffer, &host.raw);
        blit.endEncoding();
        Ok(Readback {
            host,
            done: self.completion(),
            len,
            pitch: len,
        })
    }

    pub fn read_texture<'a>(
        &mut self,
        surface: &dyn Surface,
        into: &'a mut Host,
    ) -> Result<Readback<'a>> {
        let texture = surface.texture();
        same(self.owner, texture.owner)?;
        readable(texture)?;
        let pitch = (texture.width() * texture.format().bytes_per_pixel()) as usize;
        let len = pitch * texture.height() as usize;
        let host = self.fitting(into, len)?;
        let blit = self.blit()?;
        copy_from_texture(&blit, texture, &host.raw, pitch);
        blit.endEncoding();
        Ok(Readback {
            host,
            done: self.completion(),
            len,
            pitch,
        })
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if let Some(open) = self.open.take() {
            open.endEncoding();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    format: Format,
    width: u32,
    height: u32,
    samples: u32,
    depth: bool,
}

pub struct RenderPass<'a> {
    encoder: Raw<dyn MTLRenderCommandEncoder>,
    parent: &'a mut Encoder,
    target: Shape,
    pipeline: Option<Rc<Layout>>,
    vertex: Bound,
    fragment: Bound,
}

fn same(owner: u64, other: u64) -> Result<()> {
    ensure!(
        owner == other,
        "a Metal object of one Gpu was bound in another Gpu's pass"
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

fn readable(texture: &Texture) -> Result<()> {
    ensure!(
        texture.samples() == 1 && !texture.format().depth(),
        "only single-sample color textures bind for reading"
    );
    Ok(())
}

fn inside(target: &Shape, [x, y, w, h]: [u32; 4]) -> Result<()> {
    let fits =
        |at: u32, len: u32, max: u32| len > 0 && at.checked_add(len).is_some_and(|e| e <= max);
    ensure!(
        fits(x, w, target.width) && fits(y, h, target.height),
        "viewport {x},{y} {w}x{h} is not inside the {}x{} target",
        target.width,
        target.height
    );
    Ok(())
}

impl RenderPass<'_> {
    pub fn pipeline(&mut self, p: &RenderPipeline) -> Result<()> {
        same(self.parent.owner, p.owner)?;
        let l = &p.layout;
        ensure!(
            (l.format, l.samples, l.depth)
                == (self.target.format, self.target.samples, self.target.depth),
            "pipeline for {:?} at {} samples, depth {} does not fit a {:?} pass at {} samples, depth {}",
            l.format,
            l.samples,
            l.depth,
            self.target.format,
            self.target.samples,
            self.target.depth
        );
        self.encoder.setRenderPipelineState(&p.state);
        self.encoder.setDepthStencilState(Some(&p.depth));
        self.encoder
            .setFrontFacingWinding(MTLWinding::CounterClockwise);
        self.encoder.setCullMode(if p.cull_back {
            MTLCullMode::Back
        } else {
            MTLCullMode::None
        });
        self.pipeline = Some(p.layout.clone());
        Ok(())
    }
    pub fn vertex_buffer(&mut self, index: usize, buffer: &Buffer, offset: u64) -> Result<()> {
        same(self.parent.owner, buffer.owner)?;
        let r = range(index, buffer.size(), offset)?;
        bind_vertex_buffer(&self.encoder, index, buffer, offset);
        self.vertex.buffers[index] = Some(r);
        Ok(())
    }
    pub fn fragment_buffer(&mut self, index: usize, buffer: &Buffer, offset: u64) -> Result<()> {
        same(self.parent.owner, buffer.owner)?;
        let r = range(index, buffer.size(), offset)?;
        bind_fragment_buffer(&self.encoder, index, buffer, offset);
        self.fragment.buffers[index] = Some(r);
        Ok(())
    }
    pub fn fragment_texture(&mut self, index: usize, texture: &Texture) -> Result<()> {
        same(self.parent.owner, texture.owner)?;
        texture_slot(index)?;
        readable(texture)?;
        bind_fragment_texture(&self.encoder, index, texture);
        self.fragment.textures[index] = true;
        Ok(())
    }
    pub fn fragment_sampler(&mut self, index: usize, sampler: &Sampler) -> Result<()> {
        same(self.parent.owner, sampler.owner)?;
        sampler_slot(index)?;
        bind_fragment_sampler(&self.encoder, index, sampler);
        self.fragment.samplers[index] = true;
        Ok(())
    }
    pub fn viewport(&mut self, rect: [u32; 4]) -> Result<()> {
        inside(&self.target, rect)?;
        let [x, y, w, h] = rect;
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
        Ok(())
    }
    fn ready(&self, counts: Counts) -> Result<()> {
        let p = self
            .pipeline
            .as_ref()
            .context("draw before a pipeline was bound")?;
        check(&p.vertex, &self.vertex, counts).context("vertex function")?;
        check(&p.fragment, &self.fragment, counts).context("fragment function")
    }
    pub fn draw(&mut self, vertices: u32, instances: u32) -> Result<()> {
        self.ready(Counts {
            vertices: u64::from(vertices),
            instances: u64::from(instances),
            threads: 0,
        })?;
        if vertices > 0 && instances > 0 {
            draw_triangles(&self.encoder, vertices, instances);
        }
        Ok(())
    }
    pub fn draw_indexed(&mut self, index: &IndexBuffer) -> Result<()> {
        same(self.parent.owner, index.buffer.owner)?;
        self.ready(Counts {
            vertices: u64::from(index.vertices()),
            instances: 1,
            threads: 0,
        })?;
        draw_indexed_triangles(&self.encoder, &index.buffer, index.count());
        Ok(())
    }
}

impl Drop for RenderPass<'_> {
    fn drop(&mut self) {
        self.encoder.endEncoding();
        self.parent.open = None;
    }
}

pub struct ComputePass<'a> {
    encoder: Raw<dyn MTLComputeCommandEncoder>,
    parent: &'a mut Encoder,
    pipeline: Option<Rc<Kernel>>,
    bound: Bound,
}

fn bind_compute_buffer(
    e: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    index: usize,
    buffer: &Buffer,
    offset: u64,
) {
    unsafe { e.setBuffer_offset_atIndex(Some(&buffer.raw), offset as usize, index) }
}

fn bind_compute_texture(
    e: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    index: usize,
    texture: &Texture,
) {
    unsafe { e.setTexture_atIndex(Some(&texture.raw), index) }
}

fn threadgroup(kernel: &Kernel, grid: [u32; 2], threads: [u32; 2]) -> Result<u64> {
    let group = u64::from(threads[0]) * u64::from(threads[1]);
    ensure!(
        group > 0 && group <= kernel.threads,
        "threadgroups of {}x{} threads: this kernel takes 1 to {}",
        threads[0],
        threads[1],
        kernel.threads
    );
    ensure!(
        grid[0] > 0 && grid[1] > 0,
        "an empty {}x{} grid",
        grid[0],
        grid[1]
    );
    Ok(u64::from(grid[0]) * u64::from(grid[1]))
}

impl ComputePass<'_> {
    pub fn pipeline(&mut self, p: &ComputePipeline) -> Result<()> {
        same(self.parent.owner, p.owner)?;
        self.encoder.setComputePipelineState(&p.state);
        self.pipeline = Some(p.kernel.clone());
        Ok(())
    }
    pub fn buffer(&mut self, index: usize, buffer: &Buffer, offset: u64) -> Result<()> {
        same(self.parent.owner, buffer.owner)?;
        let r = range(index, buffer.size(), offset)?;
        bind_compute_buffer(&self.encoder, index, buffer, offset);
        self.bound.buffers[index] = Some(r);
        Ok(())
    }
    pub fn texture(&mut self, index: usize, texture: &Texture) -> Result<()> {
        same(self.parent.owner, texture.owner)?;
        texture_slot(index)?;
        readable(texture)?;
        bind_compute_texture(&self.encoder, index, texture);
        self.bound.textures[index] = true;
        Ok(())
    }
    pub fn dispatch(&mut self, grid: [u32; 2], threads: [u32; 2]) -> Result<()> {
        let kernel = self
            .pipeline
            .as_ref()
            .context("dispatch before a pipeline was bound")?;
        let count = threadgroup(kernel, grid, threads)?;
        check(
            &kernel.stage,
            &self.bound,
            Counts {
                threads: count,
                ..Counts::default()
            },
        )?;
        let size = |[x, y]: [u32; 2]| MTLSize {
            width: x as usize,
            height: y as usize,
            depth: 1,
        };
        self.encoder
            .dispatchThreads_threadsPerThreadgroup(size(grid), size(threads));
        Ok(())
    }
}

impl Drop for ComputePass<'_> {
    fn drop(&mut self) {
        self.encoder.endEncoding();
        self.parent.open = None;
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
            (None, Abandoned, Abandoned),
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

    #[test]
    fn an_encoder_dropped_before_commit_abandons_its_work() {
        let gpu = crate::device::Gpu::new().unwrap();
        let kept = gpu.encoder().unwrap();
        let dropped = gpu.encoder().unwrap();
        let (open, gone) = (kept.completion(), dropped.completion());
        assert!(open.same(&kept.completion()) && !open.same(&gone));
        drop(dropped);
        assert_eq!(
            (open.state(), gone.state()),
            (State::Running, State::Abandoned)
        );
        let done = gpu.submit(kept).unwrap();
        done.wait().unwrap();
        assert_eq!((open.state(), done.state()), (State::Done, State::Done));
    }
}
