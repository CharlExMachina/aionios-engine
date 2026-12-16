//! An optional indexed pass. One interleaved vertex stream and a single bind
//! group per draw work on downlevel adapters. The caller supplies material
//! code, vertex layout and draw order. All allocations stay out of simulation.
use super::{Renderer, gpu};
use anyhow::{Result, ensure};
use gpu::util::DeviceExt;

pub struct IndexedMesh {
    vertices: gpu::Buffer,
    indices: gpu::Buffer,
    stride: u64,
    count: u32,
}
impl IndexedMesh {
    pub fn index_count(&self) -> u32 {
        self.count
    }
    pub fn vertex_count(&self) -> u64 {
        self.vertices.size() / self.stride
    }
    /// Subranges let games update individual deformers or streaming patches.
    pub fn update(&self, renderer: &Renderer, first_vertex: u32, bytes: &[u8]) -> Result<()> {
        let offset = u64::from(first_vertex).checked_mul(self.stride);
        let size = bytes.len() as u64;
        ensure!(
            size.is_multiple_of(self.stride)
                && offset
                    .and_then(|v| v.checked_add(size))
                    .is_some_and(|end| end <= self.vertices.size()),
            "vertex edit exceeds buffer or contains a partial vertex"
        );
        if size != 0 {
            renderer
                .queue
                .write_buffer(&self.vertices, offset.unwrap(), bytes);
        }
        Ok(())
    }
}

/// The depth buffer uses the WebGPU clip convention. Convert a -w..w
/// projection in the vertex shader with z = (z + w) / 2.
pub struct MeshPass {
    pipeline: gpu::RenderPipeline,
    format: gpu::TextureFormat,
    stride: u64,
}
impl MeshPass {
    pub fn layout(&self) -> gpu::BindGroupLayout {
        self.pipeline.get_bind_group_layout(0)
    }
}
pub struct Draw<'a> {
    pub mesh: &'a IndexedMesh,
    pub material: &'a gpu::BindGroup,
}

impl Renderer {
    pub fn upload_mesh(
        &self,
        label: &str,
        vertices: &[u8],
        stride: u64,
        indices: &[u32],
    ) -> Result<IndexedMesh> {
        let size = vertices.len() as u64;
        let max = self.device.limits().max_buffer_size;
        ensure!(
            size > 0
                && size <= max
                && stride > 0
                && stride.is_multiple_of(4)
                && size.is_multiple_of(stride),
            "invalid vertex data or stride"
        );
        ensure!(
            !indices.is_empty()
                && indices.len().is_multiple_of(3)
                && indices.len() <= u32::MAX as usize
                && std::mem::size_of_val(indices) as u64 <= max,
            "invalid triangle index buffer"
        );
        ensure!(
            indices.iter().all(|i| u64::from(*i) < size / stride),
            "index references a missing vertex"
        );
        let vertices = self
            .device
            .create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: vertices,
                usage: gpu::BufferUsages::VERTEX | gpu::BufferUsages::COPY_DST,
            });
        let bytes = indices
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        let indices_buffer = self
            .device
            .create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: &bytes,
                usage: gpu::BufferUsages::INDEX,
            });
        Ok(IndexedMesh {
            vertices,
            indices: indices_buffer,
            stride,
            count: indices.len() as u32,
        })
    }
    pub async fn mesh_pass(
        &self,
        label: &str,
        source: &str,
        layout: gpu::VertexBufferLayout<'_>,
        format: gpu::TextureFormat,
        cull: Option<gpu::Face>,
    ) -> Result<MeshPass> {
        ensure!(
            matches!(
                format,
                gpu::TextureFormat::Rgba8Unorm | gpu::TextureFormat::Rgba16Float
            ),
            "unsupported mesh target"
        );
        ensure!(
            format != gpu::TextureFormat::Rgba16Float || self.float_attachment,
            "float pass unavailable"
        );
        let stride = layout.array_stride;
        ensure!(
            stride > 0 && layout.step_mode == gpu::VertexStepMode::Vertex,
            "expected a per-vertex stream"
        );
        let scope = self.device.push_error_scope(gpu::ErrorFilter::Validation);
        let shader = self
            .device
            .create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some(label),
                source: gpu::ShaderSource::Wgsl(source.into()),
            });
        let pipeline = self
            .device
            .create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: gpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    buffers: &[Some(layout)],
                    compilation_options: Default::default(),
                },
                fragment: Some(gpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: gpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(gpu::DepthStencilState {
                    format: gpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(gpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        if let Some(error) = scope.pop().await {
            anyhow::bail!("rejected {label} mesh pipeline: {error}");
        }
        Ok(MeshPass {
            pipeline,
            format,
            stride,
        })
    }

    /// Encode into a caller-owned command buffer to permit pass composition
    /// without implicit queue flushes. The color target is cleared transparent.
    pub fn draw_meshes(
        &self,
        encoder: &mut gpu::CommandEncoder,
        pass: &MeshPass,
        color: &gpu::Texture,
        depth: &gpu::Texture,
        draws: &[Draw<'_>],
    ) -> Result<()> {
        ensure!(
            color.size() == depth.size()
                && color.format() == pass.format
                && depth.format() == gpu::TextureFormat::Depth32Float,
            "mesh target mismatch"
        );
        ensure!(
            draws.iter().all(|draw| draw.mesh.stride == pass.stride),
            "layout stride does not match uploaded mesh"
        );
        let view = color.create_view(&Default::default());
        let z = depth.create_view(&Default::default());
        let mut rp = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("Indexed surfaces"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT),
                    store: gpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                view: &z,
                depth_ops: Some(gpu::Operations {
                    load: gpu::LoadOp::Clear(1.),
                    store: gpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        rp.set_pipeline(&pass.pipeline);
        for draw in draws {
            rp.set_bind_group(0, draw.material, &[]);
            rp.set_vertex_buffer(0, draw.mesh.vertices.slice(..));
            rp.set_index_buffer(draw.mesh.indices.slice(..), gpu::IndexFormat::Uint32);
            rp.draw_indexed(0..draw.mesh.count, 0, 0..1);
        }
        Ok(())
    }
}
