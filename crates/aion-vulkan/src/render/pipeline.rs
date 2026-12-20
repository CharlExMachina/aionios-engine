use super::{DEPTH_FORMAT, Device, Error, Owned, check};
use crate::{Instance, Lighting, Vertex};
use aion_vk_sys::*;
use std::{mem::size_of_val, ptr};

static VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mesh.vert.spv"));
static FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mesh.frag.spv"));

pub(super) struct Pipeline {
    pub pipeline: Owned<VkPipeline>,
    pub layout: Owned<VkPipelineLayout>,
    pub format: VkFormat,
}

#[derive(Clone, Copy)]
pub(super) enum Depth {
    Absent,
    Attached,
    Tested(VkCompareOp),
}

pub(super) struct Raster<'a> {
    pub bindings: &'a [VkVertexInputBindingDescription],
    pub attributes: &'a [VkVertexInputAttributeDescription],
    pub topology: VkPrimitiveTopology,
    pub depth: Depth,
    pub blend: bool,
    pub samples: VkSampleCountFlags,
    pub format: VkFormat,
}

pub(super) fn attribute(
    location: u32,
    binding: u32,
    format: VkFormat,
    offset: u32,
) -> VkVertexInputAttributeDescription {
    VkVertexInputAttributeDescription {
        location,
        binding,
        format,
        offset,
    }
}

fn spirv(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_le_bytes)
        .collect()
}

impl Device {
    pub fn module(&self, bytes: &[u8]) -> Result<Owned<VkShaderModule>, Error> {
        let words = spirv(bytes);
        let info = VkShaderModuleCreateInfo {
            codeSize: words.len() * 4,
            pCode: words.as_ptr(),
            ..Default::default()
        };
        let mut module = VkShaderModule::default();
        check(
            unsafe {
                vk!(self.d, vkCreateShaderModule)(self.device.raw, &info, ptr::null(), &mut module)
            },
            "vkCreateShaderModule",
        )?;
        Ok(self.own(module, vk!(self.d, vkDestroyShaderModule)))
    }

    pub fn layout(
        &self,
        sets: &[VkDescriptorSetLayout],
        push: &[VkPushConstantRange],
    ) -> Result<Owned<VkPipelineLayout>, Error> {
        let info = VkPipelineLayoutCreateInfo {
            setLayoutCount: sets.len() as u32,
            pSetLayouts: sets.as_ptr(),
            pushConstantRangeCount: push.len() as u32,
            pPushConstantRanges: push.as_ptr(),
            ..Default::default()
        };
        let mut layout = VkPipelineLayout::null();
        check(
            unsafe {
                vk!(self.d, vkCreatePipelineLayout)(
                    self.device.raw,
                    &info,
                    ptr::null(),
                    &mut layout,
                )
            },
            "vkCreatePipelineLayout",
        )?;
        Ok(self.own(layout, vk!(self.d, vkDestroyPipelineLayout)))
    }

    pub fn graphics(
        &self,
        layout: VkPipelineLayout,
        (vert, frag): (VkShaderModule, VkShaderModule),
        constants: Option<&VkSpecializationInfo>,
        raster: &Raster<'_>,
    ) -> Result<Owned<VkPipeline>, Error> {
        let main = c"main";
        let stages = [
            VkPipelineShaderStageCreateInfo {
                stage: VkShaderStageFlags::VERTEX,
                module: vert,
                pName: main.as_ptr(),
                ..Default::default()
            },
            VkPipelineShaderStageCreateInfo {
                stage: VkShaderStageFlags::FRAGMENT,
                module: frag,
                pSpecializationInfo: constants.map_or(ptr::null(), ptr::from_ref),
                pName: main.as_ptr(),
                ..Default::default()
            },
        ];
        let vertex_input = VkPipelineVertexInputStateCreateInfo {
            vertexBindingDescriptionCount: raster.bindings.len() as u32,
            pVertexBindingDescriptions: raster.bindings.as_ptr(),
            vertexAttributeDescriptionCount: raster.attributes.len() as u32,
            pVertexAttributeDescriptions: raster.attributes.as_ptr(),
            ..Default::default()
        };
        let assembly = VkPipelineInputAssemblyStateCreateInfo {
            topology: raster.topology,
            ..Default::default()
        };
        let viewport = VkPipelineViewportStateCreateInfo {
            viewportCount: 1,
            scissorCount: 1,
            ..Default::default()
        };
        let rasterization = VkPipelineRasterizationStateCreateInfo {
            polygonMode: VkPolygonMode::FILL,
            cullMode: VkCullModeFlags::NONE,
            frontFace: VkFrontFace::COUNTER_CLOCKWISE,
            lineWidth: 1.0,
            ..Default::default()
        };
        let multisample = VkPipelineMultisampleStateCreateInfo {
            rasterizationSamples: raster.samples,
            ..Default::default()
        };
        let test = match raster.depth {
            Depth::Tested(op) => Some(op),
            Depth::Absent | Depth::Attached => None,
        };
        let depth = VkPipelineDepthStencilStateCreateInfo {
            depthTestEnable: VkBool32::from(test.is_some()),
            depthWriteEnable: VkBool32::from(test.is_some()),
            depthCompareOp: test.unwrap_or_default(),
            ..Default::default()
        };
        let blend_attachment = VkPipelineColorBlendAttachmentState {
            blendEnable: VkBool32::from(raster.blend),
            srcColorBlendFactor: VkBlendFactor::SRC_ALPHA,
            dstColorBlendFactor: VkBlendFactor::ONE_MINUS_SRC_ALPHA,
            colorBlendOp: VkBlendOp::ADD,
            srcAlphaBlendFactor: VkBlendFactor::ONE,
            dstAlphaBlendFactor: VkBlendFactor::ONE_MINUS_SRC_ALPHA,
            alphaBlendOp: VkBlendOp::ADD,
            colorWriteMask: VkColorComponentFlags::R
                | VkColorComponentFlags::G
                | VkColorComponentFlags::B
                | VkColorComponentFlags::A,
        };
        let blend = VkPipelineColorBlendStateCreateInfo {
            attachmentCount: 1,
            pAttachments: &blend_attachment,
            ..Default::default()
        };
        let dynamic_states = [VkDynamicState::VIEWPORT, VkDynamicState::SCISSOR];
        let dynamic = VkPipelineDynamicStateCreateInfo {
            dynamicStateCount: dynamic_states.len() as u32,
            pDynamicStates: dynamic_states.as_ptr(),
            ..Default::default()
        };
        let mut rendering = VkPipelineRenderingCreateInfo {
            colorAttachmentCount: 1,
            pColorAttachmentFormats: &raster.format,
            depthAttachmentFormat: match raster.depth {
                Depth::Absent => VkFormat::UNDEFINED,
                Depth::Attached | Depth::Tested(_) => DEPTH_FORMAT,
            },
            ..Default::default()
        };
        let info = VkGraphicsPipelineCreateInfo {
            pNext: ptr::from_mut(&mut rendering).cast(),
            stageCount: stages.len() as u32,
            pStages: stages.as_ptr(),
            pVertexInputState: &vertex_input,
            pInputAssemblyState: &assembly,
            pViewportState: &viewport,
            pRasterizationState: &rasterization,
            pMultisampleState: &multisample,
            pDepthStencilState: &depth,
            pColorBlendState: &blend,
            pDynamicState: &dynamic,
            layout,
            ..Default::default()
        };
        let mut pipeline = VkPipeline::null();
        check(
            unsafe {
                vk!(self.d, vkCreateGraphicsPipelines)(
                    self.device.raw,
                    VkPipelineCache::null(),
                    1,
                    &info,
                    ptr::null(),
                    &mut pipeline,
                )
            },
            "vkCreateGraphicsPipelines",
        )?;
        Ok(self.own(pipeline, vk!(self.d, vkDestroyPipeline)))
    }

    pub fn pipeline(&self, format: VkFormat, lighting: Lighting) -> Result<Pipeline, Error> {
        let vert = self.module(VERT)?;
        let frag = self.module(FRAG)?;
        let layout = self.layout(
            &[],
            &[VkPushConstantRange {
                stageFlags: VkShaderStageFlags::VERTEX | VkShaderStageFlags::FRAGMENT,
                offset: 0,
                size: 80,
            }],
        )?;
        let values = lighting.values();
        let entries = std::array::from_fn::<_, 19, _>(|i| VkSpecializationMapEntry {
            constantID: i as u32,
            offset: (i * size_of::<f32>()) as u32,
            size: size_of::<f32>(),
        });
        let constants = VkSpecializationInfo {
            mapEntryCount: entries.len() as u32,
            pMapEntries: entries.as_ptr(),
            dataSize: size_of_val(&values),
            pData: values.as_ptr().cast(),
        };
        let bindings = [
            VkVertexInputBindingDescription {
                binding: 0,
                stride: size_of::<Vertex>() as u32,
                inputRate: VkVertexInputRate::VERTEX,
            },
            VkVertexInputBindingDescription {
                binding: 1,
                stride: size_of::<Instance>() as u32,
                inputRate: VkVertexInputRate::INSTANCE,
            },
        ];
        let attributes = [
            attribute(0, 0, VkFormat::R32G32B32_SFLOAT, 0),
            attribute(1, 0, VkFormat::R32G32B32_SFLOAT, 12),
            attribute(2, 1, VkFormat::R32G32B32A32_SFLOAT, 0),
            attribute(3, 1, VkFormat::R32G32B32A32_SFLOAT, 16),
            attribute(4, 1, VkFormat::R32G32B32A32_SFLOAT, 32),
            attribute(5, 1, VkFormat::R32G32B32A32_SFLOAT, 48),
            attribute(6, 1, VkFormat::R32G32B32A32_SFLOAT, 64),
            attribute(7, 1, VkFormat::R32_SFLOAT, 80),
        ];
        let pipeline = self.graphics(
            layout.raw,
            (vert.raw, frag.raw),
            Some(&constants),
            &Raster {
                bindings: &bindings,
                attributes: &attributes,
                topology: VkPrimitiveTopology::TRIANGLE_LIST,
                depth: Depth::Tested(VkCompareOp::LESS_OR_EQUAL),
                blend: true,
                samples: VkSampleCountFlags::COUNT_1,
                format,
            },
        )?;
        Ok(Pipeline {
            pipeline,
            layout,
            format,
        })
    }
}
