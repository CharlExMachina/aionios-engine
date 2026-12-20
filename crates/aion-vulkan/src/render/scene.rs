use super::{
    DEPTH_FORMAT, Device, Error, Owned, check,
    commands::{Access, COLOR, FRESH},
    pipeline::{Depth, Raster, attribute},
    resources::{Buffer, Image, range},
};
use aion_scene::geometry::{Geometry, Source};
use aion_scene::{Assets, Batch, Frame, Matrix, Sprite, Vertex};
use aion_vk_sys::*;
use image::{Rgba, RgbaImage};
use std::mem::{offset_of, size_of_val};
use std::ptr;

mod texture;

static SPRITE_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite.vert.spv"));
static SPRITE_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite.frag.spv"));
static RIGID_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rigid.vert.spv"));
static SKINNED_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/skinned.vert.spv"));
static MODEL_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/model.frag.spv"));

const COLOR_FORMAT: VkFormat = VkFormat::R16G16B16A16_SFLOAT;
const SAMPLES: VkSampleCountFlags = VkSampleCountFlags::COUNT_4;
const POSE: usize = 256 * size_of::<Matrix>();
const PLACEMENT: u32 = (size_of::<Matrix>() + size_of::<[f32; 4]>()) as u32;
const CLEAR: [f64; 3] = [0.055, 0.07, 0.14];
const PAGE: usize = 1 << 14;

#[repr(C)]
#[derive(Clone, Copy)]
struct Weight {
    joints: [u8; 4],
    weights: [f32; 4],
}

struct Mesh {
    vertices: Buffer,
    skin: Option<Buffer>,
    indices: Buffer,
    count: u32,
    texture: usize,
}

struct Pipelines {
    sprite: Owned<VkPipeline>,
    rigid: Owned<VkPipeline>,
    skinned: Owned<VkPipeline>,
    layout: Owned<VkPipelineLayout>,
    _sets: [Owned<VkDescriptorSetLayout>; 2],
}

struct Streams {
    sprites: Buffer,
    poses: Buffer,
    copies: Buffer,
}

pub(super) struct Target {
    pub extent: VkExtent2D,
    color: Image,
    pub resolve: Image,
    depth: Image,
}

impl Target {
    pub fn new(
        device: &Device,
        extent: VkExtent2D,
        resolve: VkImageUsageFlags,
    ) -> Result<Self, Error> {
        Ok(Self {
            extent,
            color: device.image(
                extent,
                COLOR_FORMAT,
                VkImageUsageFlags::COLOR_ATTACHMENT,
                SAMPLES,
                1,
            )?,
            resolve: device.image(
                extent,
                COLOR_FORMAT,
                VkImageUsageFlags::COLOR_ATTACHMENT | resolve,
                VkSampleCountFlags::COUNT_1,
                1,
            )?,
            depth: device.image(
                extent,
                DEPTH_FORMAT,
                VkImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                SAMPLES,
                1,
            )?,
        })
    }
}

pub(super) struct Decoded {
    geometry: Geometry,
    images: Vec<RgbaImage>,
}

pub(crate) struct Sources(Vec<Source>);

pub(super) struct Scene {
    meshes: Vec<Option<Mesh>>,
    geometry: Geometry,
    streams: Streams,
    sets: Vec<VkDescriptorSet>,
    pose: VkDescriptorSet,
    _textures: Vec<Image>,
    _sampler: Owned<VkSampler>,
    _pool: Owned<VkDescriptorPool>,
    pipelines: Pipelines,
}

pub(super) fn decode(assets: &Assets<'_>) -> Result<Decoded, Error> {
    let geometry = Geometry::new(assets).map_err(Error::Asset)?;
    let mut images = assets
        .textures
        .iter()
        .enumerate()
        .map(|(index, texture)| texture::decode(index, texture))
        .collect::<Result<Vec<_>, _>>()?;
    images.push(RgbaImage::from_pixel(1, 1, Rgba([255; 4])));
    Ok(Decoded { geometry, images })
}

const SPRITES: VkBufferUsageFlags = VkBufferUsageFlags::VERTEX_BUFFER;
const POSES: VkBufferUsageFlags = VkBufferUsageFlags::UNIFORM_BUFFER;
const COPIES: VkBufferUsageFlags = VkBufferUsageFlags::VERTEX_BUFFER;

fn grow(
    device: &Device,
    buffer: &mut Buffer,
    bytes: usize,
    usage: VkBufferUsageFlags,
) -> Result<bool, Error> {
    if buffer.capacity() >= bytes {
        return Ok(false);
    }
    *buffer = device.host_buffer(bytes.next_power_of_two(), usage)?;
    Ok(true)
}

fn binding(
    binding: u32,
    stride: usize,
    rate: VkVertexInputRate,
) -> VkVertexInputBindingDescription {
    VkVertexInputBindingDescription {
        binding,
        stride: stride as u32,
        inputRate: rate,
    }
}

impl Device {
    pub fn begin(&self, cmd: VkCommandBuffer) -> Result<(), Error> {
        let begin = VkCommandBufferBeginInfo {
            flags: VkCommandBufferUsageFlags::ONE_TIME_SUBMIT,
            ..Default::default()
        };
        check(
            unsafe { vk!(self.d, vkResetCommandBuffer)(cmd, VkCommandBufferResetFlags::empty()) },
            "vkResetCommandBuffer",
        )?;
        check(
            unsafe { vk!(self.d, vkBeginCommandBuffer)(cmd, &begin) },
            "vkBeginCommandBuffer",
        )
    }

    pub fn run(&self, cmd: VkCommandBuffer, fence: VkFence) -> Result<(), Error> {
        check(
            unsafe { vk!(self.d, vkEndCommandBuffer)(cmd) },
            "vkEndCommandBuffer",
        )?;
        let submit = VkSubmitInfo {
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            ..Default::default()
        };
        self.reset(fence)?;
        check(
            unsafe { vk!(self.d, vkQueueSubmit)(self.queue, 1, &submit, fence) },
            "vkQueueSubmit",
        )?;
        self.wait(fence)
    }

    pub fn set_layout(
        &self,
        kind: VkDescriptorType,
        stage: VkShaderStageFlags,
    ) -> Result<Owned<VkDescriptorSetLayout>, Error> {
        let entry = VkDescriptorSetLayoutBinding {
            binding: 0,
            descriptorType: kind,
            descriptorCount: 1,
            stageFlags: stage,
            pImmutableSamplers: ptr::null(),
        };
        let info = VkDescriptorSetLayoutCreateInfo {
            bindingCount: 1,
            pBindings: &entry,
            ..Default::default()
        };
        let mut layout = VkDescriptorSetLayout::null();
        check(
            unsafe {
                vk!(self.d, vkCreateDescriptorSetLayout)(
                    self.device.raw,
                    &info,
                    ptr::null(),
                    &mut layout,
                )
            },
            "vkCreateDescriptorSetLayout",
        )?;
        Ok(self.own(layout, vk!(self.d, vkDestroyDescriptorSetLayout)))
    }

    pub fn descriptors(
        &self,
        layouts: &[VkDescriptorSetLayout],
        sizes: &[VkDescriptorPoolSize],
    ) -> Result<(Owned<VkDescriptorPool>, Vec<VkDescriptorSet>), Error> {
        let info = VkDescriptorPoolCreateInfo {
            maxSets: layouts.len() as u32,
            poolSizeCount: sizes.len() as u32,
            pPoolSizes: sizes.as_ptr(),
            ..Default::default()
        };
        let mut pool = VkDescriptorPool::null();
        check(
            unsafe {
                vk!(self.d, vkCreateDescriptorPool)(self.device.raw, &info, ptr::null(), &mut pool)
            },
            "vkCreateDescriptorPool",
        )?;
        let pool = self.own(pool, vk!(self.d, vkDestroyDescriptorPool));
        let allocate = VkDescriptorSetAllocateInfo {
            descriptorPool: pool.raw,
            descriptorSetCount: layouts.len() as u32,
            pSetLayouts: layouts.as_ptr(),
            ..Default::default()
        };
        let mut sets = vec![VkDescriptorSet::null(); layouts.len()];
        check(
            unsafe {
                vk!(self.d, vkAllocateDescriptorSets)(self.device.raw, &allocate, sets.as_mut_ptr())
            },
            "vkAllocateDescriptorSets",
        )?;
        Ok((pool, sets))
    }

    pub fn bind_image(
        &self,
        set: VkDescriptorSet,
        sampler: VkSampler,
        view: VkImageView,
    ) -> Result<(), Error> {
        let image = VkDescriptorImageInfo {
            sampler,
            imageView: view,
            imageLayout: VkImageLayout::SHADER_READ_ONLY_OPTIMAL,
        };
        let write = VkWriteDescriptorSet {
            dstSet: set,
            descriptorCount: 1,
            descriptorType: VkDescriptorType::COMBINED_IMAGE_SAMPLER,
            pImageInfo: &image,
            ..Default::default()
        };
        unsafe { vk!(self.d, vkUpdateDescriptorSets)(self.device.raw, 1, &write, 0, ptr::null()) };
        Ok(())
    }

    fn bind_pose(&self, set: VkDescriptorSet, buffer: VkBuffer) -> Result<(), Error> {
        let info = VkDescriptorBufferInfo {
            buffer,
            offset: 0,
            range: POSE as u64,
        };
        let write = VkWriteDescriptorSet {
            dstSet: set,
            descriptorCount: 1,
            descriptorType: VkDescriptorType::UNIFORM_BUFFER_DYNAMIC,
            pBufferInfo: &info,
            ..Default::default()
        };
        unsafe { vk!(self.d, vkUpdateDescriptorSets)(self.device.raw, 1, &write, 0, ptr::null()) };
        Ok(())
    }

    fn scene_pipelines(&self) -> Result<Pipelines, Error> {
        let texture = self.set_layout(
            VkDescriptorType::COMBINED_IMAGE_SAMPLER,
            VkShaderStageFlags::FRAGMENT,
        )?;
        let pose = self.set_layout(
            VkDescriptorType::UNIFORM_BUFFER_DYNAMIC,
            VkShaderStageFlags::VERTEX,
        )?;
        let layout = self.layout(
            &[texture.raw, pose.raw],
            &[VkPushConstantRange {
                stageFlags: VkShaderStageFlags::VERTEX,
                offset: 0,
                size: PLACEMENT,
            }],
        )?;
        let sprite_vert = self.module(SPRITE_VERT)?;
        let sprite_frag = self.module(SPRITE_FRAG)?;
        let rigid_vert = self.module(RIGID_VERT)?;
        let skinned_vert = self.module(SKINNED_VERT)?;
        let model_frag = self.module(MODEL_FRAG)?;
        let quad = [0, 1, 2].map(|i| attribute(i, 0, VkFormat::R32G32B32A32_SFLOAT, 16 * i));
        let sprite = self.graphics(
            layout.raw,
            (sprite_vert.raw, sprite_frag.raw),
            None,
            &Raster {
                bindings: &[binding(0, size_of::<Sprite>(), VkVertexInputRate::INSTANCE)],
                attributes: &quad,
                topology: VkPrimitiveTopology::TRIANGLE_STRIP,
                depth: Depth::Attached,
                blend: true,
                samples: SAMPLES,
                format: COLOR_FORMAT,
            },
        )?;
        let surface = [
            attribute(
                0,
                0,
                VkFormat::R32G32B32_SFLOAT,
                offset_of!(Vertex, position) as u32,
            ),
            attribute(
                1,
                0,
                VkFormat::R32G32B32_SFLOAT,
                offset_of!(Vertex, normal) as u32,
            ),
            attribute(2, 0, VkFormat::R32G32_SFLOAT, offset_of!(Vertex, uv) as u32),
            attribute(
                3,
                0,
                VkFormat::R8G8B8A8_UNORM,
                offset_of!(Vertex, tint) as u32,
            ),
            attribute(
                4,
                1,
                VkFormat::R8G8B8A8_UINT,
                offset_of!(Weight, joints) as u32,
            ),
            attribute(
                5,
                1,
                VkFormat::R32G32B32A32_SFLOAT,
                offset_of!(Weight, weights) as u32,
            ),
        ];
        let streams = [
            binding(0, size_of::<Vertex>(), VkVertexInputRate::VERTEX),
            binding(1, size_of::<Weight>(), VkVertexInputRate::VERTEX),
        ];
        let model = |vert: &Owned<VkShaderModule>, inputs: usize, attributes: usize| {
            self.graphics(
                layout.raw,
                (vert.raw, model_frag.raw),
                None,
                &Raster {
                    bindings: &streams[..inputs],
                    attributes: &surface[..attributes],
                    topology: VkPrimitiveTopology::TRIANGLE_LIST,
                    depth: Depth::Tested(VkCompareOp::LESS),
                    blend: false,
                    samples: SAMPLES,
                    format: COLOR_FORMAT,
                },
            )
        };
        Ok(Pipelines {
            sprite,
            rigid: model(&rigid_vert, 1, 4)?,
            skinned: model(&skinned_vert, 2, 6)?,
            layout,
            _sets: [texture, pose],
        })
    }

    fn scene_mesh(&self, mesh: &aion_scene::Mesh, texture: usize) -> Result<Mesh, Error> {
        let mut vertices = self.host_buffer(
            size_of_val(mesh.vertices.as_slice()),
            VkBufferUsageFlags::VERTEX_BUFFER,
        )?;
        vertices.write(&mesh.vertices);
        let skin = mesh
            .skin
            .as_ref()
            .map(|skin| {
                let weights: Vec<Weight> = skin
                    .influences
                    .iter()
                    .map(|i| Weight {
                        joints: i.joints,
                        weights: i.weights,
                    })
                    .collect();
                let mut buffer = self.host_buffer(
                    size_of_val(weights.as_slice()),
                    VkBufferUsageFlags::VERTEX_BUFFER,
                )?;
                buffer.write(&weights);
                Ok::<_, Error>(buffer)
            })
            .transpose()?;
        let mut indices = self.host_buffer(
            size_of_val(mesh.indices.as_slice()),
            VkBufferUsageFlags::INDEX_BUFFER,
        )?;
        indices.write(&mesh.indices);
        Ok(Mesh {
            vertices,
            skin,
            indices,
            count: mesh.indices.len() as u32,
            texture,
        })
    }
}

impl Scene {
    pub fn new(device: &Device, assets: &Assets<'_>, decoded: Decoded) -> Result<Self, Error> {
        let Decoded { geometry, images } = decoded;
        let commands = device.commands()?;
        let cmd = device.command_buffer(commands.raw)?;
        let done = device.fence(VkFenceCreateFlags::empty())?;
        device.begin(cmd)?;
        let (images, staging) = device.textures(cmd, &images)?;
        device.run(cmd, done.raw)?;
        drop(staging);
        let sampler = device.sampler()?;
        let pipelines = device.scene_pipelines()?;
        let [texture_layout, pose_layout] = &pipelines._sets;
        let mut layouts = vec![texture_layout.raw; images.len()];
        layouts.push(pose_layout.raw);
        let (pool, mut sets) = device.descriptors(
            &layouts,
            &[
                VkDescriptorPoolSize {
                    r#type: VkDescriptorType::COMBINED_IMAGE_SAMPLER,
                    descriptorCount: images.len() as u32,
                },
                VkDescriptorPoolSize {
                    r#type: VkDescriptorType::UNIFORM_BUFFER_DYNAMIC,
                    descriptorCount: 1,
                },
            ],
        )?;
        let pose = sets.pop().expect("a pose set follows the texture sets");
        for (&set, image) in sets.iter().zip(&images) {
            device.bind_image(set, sampler.raw, image.view.raw)?;
        }
        let streams = Streams {
            sprites: device.host_buffer(PAGE, SPRITES)?,
            poses: device.host_buffer(POSE, POSES)?,
            copies: device.host_buffer(PAGE, COPIES)?,
        };
        device.bind_pose(pose, streams.poses.buffer.raw)?;
        let textures = assets.textures.len();
        let meshes = assets
            .meshes
            .iter()
            .map(|mesh| {
                (!mesh.indices.is_empty())
                    .then(|| device.scene_mesh(mesh, mesh.texture.unwrap_or(textures)))
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            meshes,
            geometry,
            streams,
            sets,
            pose,
            _textures: images,
            _sampler: sampler,
            _pool: pool,
            pipelines,
        })
    }

    pub fn write(&mut self, device: &Device, frame: &Frame<'_>) -> Result<Sources, Error> {
        let plan = self.geometry.update(frame).map_err(Error::Frame)?;
        let streams = &mut self.streams;
        grow(
            device,
            &mut streams.sprites,
            plan.sprites * size_of::<Sprite>(),
            SPRITES,
        )?;
        if grow(device, &mut streams.poses, plan.poses * POSE, POSES)? {
            device.bind_pose(self.pose, streams.poses.buffer.raw)?;
        }
        grow(device, &mut streams.copies, plan.copies, COPIES)?;
        let mut written = 0;
        for batch in frame.before.iter().chain(&frame.after) {
            streams
                .sprites
                .write_at(written * size_of::<Sprite>(), batch.sprites);
            written += batch.sprites.len();
        }
        let mut slot = 0;
        for (model, &source) in frame.models.iter().zip(&plan.sources) {
            if !model.joints.is_empty() {
                streams.poses.write_at(slot * POSE, &model.joints);
                slot += 1;
            }
            if let Source::Copy(at) = source {
                streams.copies.write_at(at, self.geometry.vertices(model));
            }
        }
        Ok(Sources(plan.sources))
    }

    fn sprites(
        &self,
        device: &Device,
        cmd: VkCommandBuffer,
        batches: &[Batch<'_>],
        first: &mut u32,
    ) -> Result<(), Error> {
        if batches.is_empty() {
            return Ok(());
        }
        let stream = &self.streams.sprites;
        let d = &device.d;
        unsafe {
            vk!(d, vkCmdBindPipeline)(
                cmd,
                VkPipelineBindPoint::GRAPHICS,
                self.pipelines.sprite.raw,
            );
            vk!(d, vkCmdBindVertexBuffers)(cmd, 0, 1, &stream.buffer.raw, &0);
        }
        for batch in batches {
            let count = batch.sprites.len() as u32;
            unsafe {
                vk!(d, vkCmdBindDescriptorSets)(
                    cmd,
                    VkPipelineBindPoint::GRAPHICS,
                    self.pipelines.layout.raw,
                    0,
                    1,
                    &self.sets[batch.texture],
                    0,
                    ptr::null(),
                );
                vk!(d, vkCmdDraw)(cmd, 4, count, 0, *first);
            }
            *first += count;
        }
        Ok(())
    }

    pub fn pass(
        &self,
        device: &Device,
        cmd: VkCommandBuffer,
        frame: &Frame<'_>,
        sources: &Sources,
        target: &Target,
    ) -> Result<(), Error> {
        let d = &device.d;
        let extent = target.extent;
        let color = range(VkImageAspectFlags::COLOR);
        let depth: Access = (
            VkImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            VkPipelineStageFlags::EARLY_FRAGMENT_TESTS | VkPipelineStageFlags::LATE_FRAGMENT_TESTS,
            VkAccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                | VkAccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
        );
        device.barrier(cmd, target.color.image.raw, color, FRESH, COLOR)?;
        device.barrier(cmd, target.resolve.image.raw, color, FRESH, COLOR)?;
        device.barrier(
            cmd,
            target.depth.image.raw,
            range(VkImageAspectFlags::DEPTH),
            FRESH,
            depth,
        )?;
        let mut clear_color = VkClearValue::default();
        let [r, g, b] = CLEAR.map(|c| aion_color::from_srgb(c) as f32);
        clear_color.color.float32 = [r, g, b, 1.0];
        let mut clear_depth = VkClearValue::default();
        clear_depth.depthStencil = VkClearDepthStencilValue {
            depth: 1.0,
            stencil: 0,
        };
        let color_attachment = VkRenderingAttachmentInfo {
            imageView: target.color.view.raw,
            imageLayout: COLOR.0,
            resolveMode: VkResolveModeFlags::AVERAGE,
            resolveImageView: target.resolve.view.raw,
            resolveImageLayout: COLOR.0,
            loadOp: VkAttachmentLoadOp::CLEAR,
            storeOp: VkAttachmentStoreOp::DONT_CARE,
            clearValue: clear_color,
            ..Default::default()
        };
        let depth_attachment = VkRenderingAttachmentInfo {
            imageView: target.depth.view.raw,
            imageLayout: depth.0,
            loadOp: VkAttachmentLoadOp::CLEAR,
            storeOp: VkAttachmentStoreOp::DONT_CARE,
            clearValue: clear_depth,
            ..Default::default()
        };
        let area = VkRect2D {
            offset: VkOffset2D { x: 0, y: 0 },
            extent,
        };
        let rendering = VkRenderingInfo {
            renderArea: area,
            layerCount: 1,
            colorAttachmentCount: 1,
            pColorAttachments: &color_attachment,
            pDepthAttachment: &depth_attachment,
            ..Default::default()
        };
        let viewport = VkViewport {
            x: 0.0,
            y: extent.height as f32,
            width: extent.width as f32,
            height: -(extent.height as f32),
            minDepth: 0.0,
            maxDepth: 1.0,
        };
        unsafe {
            vk!(d, vkCmdBeginRendering)(cmd, &rendering);
            vk!(d, vkCmdSetViewport)(cmd, 0, 1, &viewport);
            vk!(d, vkCmdSetScissor)(cmd, 0, 1, &area);
        }
        let mut first = 0;
        self.sprites(device, cmd, &frame.before, &mut first)?;
        let mut slot = 0;
        for (model, &source) in frame.models.iter().zip(&sources.0) {
            let pose = (!model.joints.is_empty()).then(|| {
                slot += 1;
                ((slot - 1) * POSE) as u32
            });
            let Some(mesh) = &self.meshes[model.mesh] else {
                continue;
            };
            let skin = mesh.skin.as_ref().zip(pose);
            let pipeline = if skin.is_some() {
                &self.pipelines.skinned
            } else {
                &self.pipelines.rigid
            };
            let (vertices, offset) = match source {
                Source::Copy(at) => (self.streams.copies.buffer.raw, at as u64),
                _ => (mesh.vertices.buffer.raw, 0),
            };
            let mut placement = [0.0f32; 20];
            placement[..16].copy_from_slice(&model.transform);
            placement[16..].copy_from_slice(&frame.camera);
            unsafe {
                vk!(d, vkCmdBindPipeline)(cmd, VkPipelineBindPoint::GRAPHICS, pipeline.raw);
                vk!(d, vkCmdPushConstants)(
                    cmd,
                    self.pipelines.layout.raw,
                    VkShaderStageFlags::VERTEX,
                    0,
                    PLACEMENT,
                    placement.as_ptr().cast(),
                );
                vk!(d, vkCmdBindDescriptorSets)(
                    cmd,
                    VkPipelineBindPoint::GRAPHICS,
                    self.pipelines.layout.raw,
                    0,
                    1,
                    &self.sets[mesh.texture],
                    0,
                    ptr::null(),
                );
                vk!(d, vkCmdBindVertexBuffers)(cmd, 0, 1, &vertices, &offset);
                vk!(d, vkCmdBindIndexBuffer)(cmd, mesh.indices.buffer.raw, 0, VkIndexType::UINT32);
            }
            if let Some((skin, offset)) = skin {
                unsafe {
                    vk!(d, vkCmdBindDescriptorSets)(
                        cmd,
                        VkPipelineBindPoint::GRAPHICS,
                        self.pipelines.layout.raw,
                        1,
                        1,
                        &self.pose,
                        1,
                        &offset,
                    );
                    vk!(d, vkCmdBindVertexBuffers)(cmd, 1, 1, &skin.buffer.raw, &0);
                }
            }
            unsafe { vk!(d, vkCmdDrawIndexed)(cmd, mesh.count, 1, 0, 0, 0) };
        }
        self.sprites(device, cmd, &frame.after, &mut first)?;
        unsafe { vk!(d, vkCmdEndRendering)(cmd) };
        Ok(())
    }
}
