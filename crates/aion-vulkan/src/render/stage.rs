use super::{
    Device, Error, Owned,
    commands::{COLOR, SAMPLED},
    pipeline::{Depth, Raster},
    resources::range,
    scene::{self, Scene, Sources, Target},
    swap::Chain,
};
use crate::{Readback, diagnostics::Diagnostics, window::Endpoint};
use aion_build::Dev;
use aion_present::display::{Plan, Ticket, VSync};
use aion_scene::{Assets, Frame};
use aion_vk_sys::*;
use std::{ptr, rc::Rc};

static PRESENT_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/present.vert.spv"));
static PRESENT_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/present.frag.spv"));

struct Gpu {
    device: Device,
    endpoint: Endpoint,
}

pub struct SceneResources {
    scene: Scene,
    gpu: Rc<Gpu>,
}

impl Drop for SceneResources {
    fn drop(&mut self) {
        let _ = self.gpu.device.idle();
    }
}

struct Composite {
    pipeline: Option<(VkFormat, Owned<VkPipeline>)>,
    layout: Owned<VkPipelineLayout>,
    set: VkDescriptorSet,
    _pool: Owned<VkDescriptorPool>,
    _sets: Owned<VkDescriptorSetLayout>,
    sampler: Owned<VkSampler>,
}

impl Composite {
    fn new(device: &Device) -> Result<Self, Error> {
        let sets = device.set_layout(
            VkDescriptorType::COMBINED_IMAGE_SAMPLER,
            VkShaderStageFlags::FRAGMENT,
        )?;
        let layout = device.layout(&[sets.raw], &[])?;
        let (pool, set) = device.descriptors(
            &[sets.raw],
            &[VkDescriptorPoolSize {
                r#type: VkDescriptorType::COMBINED_IMAGE_SAMPLER,
                descriptorCount: 1,
            }],
        )?;
        Ok(Self {
            pipeline: None,
            layout,
            set: set[0],
            _pool: pool,
            _sets: sets,
            sampler: device.sampler()?,
        })
    }

    fn configure(
        &mut self,
        device: &Device,
        format: VkFormat,
        scene: VkImageView,
    ) -> Result<(), Error> {
        if self.pipeline.as_ref().is_none_or(|(f, _)| *f != format) {
            let vert = device.module(PRESENT_VERT)?;
            let frag = device.module(PRESENT_FRAG)?;
            let pipeline = device.graphics(
                self.layout.raw,
                (vert.raw, frag.raw),
                None,
                &Raster {
                    bindings: &[],
                    attributes: &[],
                    topology: VkPrimitiveTopology::TRIANGLE_LIST,
                    depth: Depth::Absent,
                    blend: false,
                    samples: VkSampleCountFlags::COUNT_1,
                    format,
                },
            )?;
            self.pipeline = Some((format, pipeline));
        }
        device.bind_image(self.set, self.sampler.raw, scene)
    }
}

pub(crate) struct Stage {
    chain: Chain,
    target: Option<Target>,
    composite: Composite,
    cmd: VkCommandBuffer,
    submitted: Owned<VkFence>,
    in_flight: bool,
    _commands: Owned<VkCommandPool>,
    diagnostics: Diagnostics,
    gpu: Rc<Gpu>,
}

impl Stage {
    pub fn open(endpoint: Endpoint, diagnostics: Diagnostics) -> Result<Self, Error> {
        let device = Device::open(Some(&endpoint))?;
        if let Some(dev) = diagnostics.dev {
            eprintln!("{}", aion_build::label(dev, &device.name));
        }
        let commands = device.commands()?;
        Ok(Self {
            chain: Chain::new(&device)?,
            target: None,
            composite: Composite::new(&device)?,
            cmd: device.command_buffer(commands.raw)?,
            submitted: device.fence(VkFenceCreateFlags::empty())?,
            in_flight: false,
            _commands: commands,
            diagnostics,
            gpu: Rc::new(Gpu { device, endpoint }),
        })
    }

    pub fn prepare(&self, assets: &Assets<'_>) -> Result<SceneResources, Error> {
        let decoded = scene::decode(assets)?;
        Ok(SceneResources {
            scene: Scene::new(&self.gpu.device, assets, decoded)?,
            gpu: self.gpu.clone(),
        })
    }

    pub fn holds(&self, resources: &SceneResources) -> bool {
        Rc::ptr_eq(&self.gpu, &resources.gpu)
    }

    pub fn configure(
        &mut self,
        size: (u32, u32),
        request: VSync,
    ) -> Result<(Plan, (u32, u32)), Error> {
        let device = &self.gpu.device;
        let swap = self
            .chain
            .configure(device, size, request, self.diagnostics)?;
        let (extent, format, plan) = (swap.extent, swap.format, swap.plan);
        let size = (extent.width, extent.height);
        if self
            .target
            .as_ref()
            .is_none_or(|t| (t.extent.width, t.extent.height) != size)
        {
            self.target = Some(Target::new(device, extent, VkImageUsageFlags::SAMPLED)?);
        }
        let target = self.target.as_ref().expect("a configured target");
        self.composite
            .configure(device, format, target.resolve.view.raw)?;
        Ok((plan, size))
    }

    pub fn acquire(&mut self, ticket: Ticket, attempt: u64) -> Result<bool, Error> {
        let available = self.chain.acquire(&self.gpu.device)?;
        if !available {
            self.gpu.endpoint.capacity(ticket, attempt);
        }
        Ok(available)
    }

    pub fn write(
        &mut self,
        resources: &mut SceneResources,
        frame: &Frame<'_>,
    ) -> Result<Sources, Error> {
        if self.in_flight {
            self.gpu.device.wait(self.submitted.raw)?;
            self.in_flight = false;
        }
        resources.scene.write(&self.gpu.device, frame)
    }

    pub fn show(
        &mut self,
        resources: &SceneResources,
        frame: &Frame<'_>,
        sources: &Sources,
        id: u64,
        ticket: Ticket,
        capture: Option<Dev>,
    ) -> Result<(bool, Option<Readback>), Error> {
        let device = &self.gpu.device;
        let d = &device.d;
        let target = self.target.as_ref().expect("a configured target");
        let swap = self.chain.swap.as_ref().expect("configured swapchain");
        let index = self
            .chain
            .acquired
            .as_ref()
            .expect("an acquired image")
            .index;
        let attachment = &swap.attachments[index as usize];
        let (image, view, extent) = (attachment.image, attachment.color.raw, swap.extent);
        let bgra = swap.format == VkFormat::B8G8R8A8_SRGB;
        let readback = match capture {
            Some(dev) if !swap.transfer => return Err(Error::ReadbackUnavailable(dev)),
            Some(dev) => {
                let bytes = (extent.width as usize)
                    .checked_mul(extent.height as usize)
                    .and_then(|n| n.checked_mul(4))
                    .ok_or(Error::Capacity)?;
                Some((
                    dev,
                    device.host_buffer(bytes, VkBufferUsageFlags::TRANSFER_DST)?,
                ))
            }
            None => None,
        };
        let cmd = self.cmd;
        let color = range(VkImageAspectFlags::COLOR);
        device.begin(cmd)?;
        resources.scene.pass(device, cmd, frame, sources, target)?;
        device.barrier(cmd, target.resolve.image.raw, color, COLOR, SAMPLED)?;
        device.barrier(
            cmd,
            image,
            color,
            (
                VkImageLayout::UNDEFINED,
                VkPipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                VkAccessFlags::empty(),
            ),
            COLOR,
        )?;
        let output = VkRenderingAttachmentInfo {
            imageView: view,
            imageLayout: COLOR.0,
            loadOp: VkAttachmentLoadOp::DONT_CARE,
            storeOp: VkAttachmentStoreOp::STORE,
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
            pColorAttachments: &output,
            ..Default::default()
        };
        let viewport = VkViewport {
            x: 0.0,
            y: 0.0,
            width: extent.width as f32,
            height: extent.height as f32,
            minDepth: 0.0,
            maxDepth: 1.0,
        };
        let (_, pipeline) = self
            .composite
            .pipeline
            .as_ref()
            .expect("a configured present pipeline");
        unsafe {
            vk!(d, vkCmdBeginRendering)(cmd, &rendering);
            vk!(d, vkCmdSetViewport)(cmd, 0, 1, &viewport);
            vk!(d, vkCmdSetScissor)(cmd, 0, 1, &area);
            vk!(d, vkCmdBindPipeline)(cmd, VkPipelineBindPoint::GRAPHICS, pipeline.raw);
            vk!(d, vkCmdBindDescriptorSets)(
                cmd,
                VkPipelineBindPoint::GRAPHICS,
                self.composite.layout.raw,
                0,
                1,
                &self.composite.set,
                0,
                ptr::null(),
            );
            vk!(d, vkCmdDraw)(cmd, 3, 1, 0, 0);
            vk!(d, vkCmdEndRendering)(cmd);
        }
        device.release(cmd, image, extent, readback.as_ref().map(|(_, b)| b))?;
        self.chain.submit(device, cmd, self.submitted.raw)?;
        self.in_flight = true;
        let reconfigure = self.chain.present(device, &self.gpu.endpoint, id, ticket)?;
        let Some((dev, buffer)) = readback else {
            return Ok((reconfigure, None));
        };
        device.wait(self.submitted.raw)?;
        self.in_flight = false;
        Ok((
            reconfigure,
            Some(Readback {
                frame: id,
                size: (extent.width, extent.height),
                rgba: buffer.rgba(dev, bgra),
            }),
        ))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = self.chain.retire(&self.gpu.device);
    }
}
