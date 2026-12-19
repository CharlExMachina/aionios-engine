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
    pub fn pipeline(&self, format: VkFormat, lighting: Lighting) -> Result<Pipeline, Error> {
        let module = |bytes: &[u8]| -> Result<Owned<VkShaderModule>, Error> {
            let words = spirv(bytes);
            let info = VkShaderModuleCreateInfo {
                codeSize: words.len() * 4,
                pCode: words.as_ptr(),
                ..Default::default()
            };
            let mut module = VkShaderModule::default();
            check(
                unsafe {
                    vk!(self.d, vkCreateShaderModule)(
                        self.device.raw,
                        &info,
                        ptr::null(),
                        &mut module,
                    )
                },
                "vkCreateShaderModule",
            )?;
            Ok(self.own(module, vk!(self.d, vkDestroyShaderModule)))
        };
        let vert = module(VERT)?;
        let frag = module(FRAG)?;

        let push = VkPushConstantRange {
            stageFlags: VkShaderStageFlags::VERTEX | VkShaderStageFlags::FRAGMENT,
            offset: 0,
            size: 80,
        };
        let layout_info = VkPipelineLayoutCreateInfo {
            pushConstantRangeCount: 1,
            pPushConstantRanges: &push,
            ..Default::default()
        };
        let mut layout = VkPipelineLayout::null();
        check(
            unsafe {
                vk!(self.d, vkCreatePipelineLayout)(
                    self.device.raw,
                    &layout_info,
                    ptr::null(),
                    &mut layout,
                )
            },
            "vkCreatePipelineLayout",
        )?;

        let layout = self.own(layout, vk!(self.d, vkDestroyPipelineLayout));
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
        let main = c"main";
        let stages = [
            VkPipelineShaderStageCreateInfo {
                stage: VkShaderStageFlags::VERTEX,
                module: vert.raw,
                pName: main.as_ptr(),
                ..Default::default()
            },
            VkPipelineShaderStageCreateInfo {
                stage: VkShaderStageFlags::FRAGMENT,
                module: frag.raw,
                pSpecializationInfo: &constants,
                pName: main.as_ptr(),
                ..Default::default()
            },
        ];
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
        let attribute = |location: u32, binding: u32, format: VkFormat, offset: u32| {
            VkVertexInputAttributeDescription {
                location,
                binding,
                format,
                offset,
            }
        };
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
        let vertex_input = VkPipelineVertexInputStateCreateInfo {
            vertexBindingDescriptionCount: bindings.len() as u32,
            pVertexBindingDescriptions: bindings.as_ptr(),
            vertexAttributeDescriptionCount: attributes.len() as u32,
            pVertexAttributeDescriptions: attributes.as_ptr(),
            ..Default::default()
        };
        let assembly = VkPipelineInputAssemblyStateCreateInfo {
            topology: VkPrimitiveTopology::TRIANGLE_LIST,
            ..Default::default()
        };
        let viewport = VkPipelineViewportStateCreateInfo {
            viewportCount: 1,
            scissorCount: 1,
            ..Default::default()
        };
        let raster = VkPipelineRasterizationStateCreateInfo {
            polygonMode: VkPolygonMode::FILL,
            cullMode: VkCullModeFlags::NONE,
            frontFace: VkFrontFace::COUNTER_CLOCKWISE,
            lineWidth: 1.0,
            ..Default::default()
        };
        let multisample = VkPipelineMultisampleStateCreateInfo {
            rasterizationSamples: VkSampleCountFlags::COUNT_1,
            ..Default::default()
        };
        let depth = VkPipelineDepthStencilStateCreateInfo {
            depthTestEnable: VK_TRUE,
            depthWriteEnable: VK_TRUE,
            depthCompareOp: VkCompareOp::LESS_OR_EQUAL,
            ..Default::default()
        };
        let blend_attachment = VkPipelineColorBlendAttachmentState {
            blendEnable: VK_TRUE,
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
            pColorAttachmentFormats: &format,
            depthAttachmentFormat: DEPTH_FORMAT,
            ..Default::default()
        };
        let info = VkGraphicsPipelineCreateInfo {
            pNext: (&mut rendering as *mut VkPipelineRenderingCreateInfo).cast(),
            stageCount: stages.len() as u32,
            pStages: stages.as_ptr(),
            pVertexInputState: &vertex_input,
            pInputAssemblyState: &assembly,
            pViewportState: &viewport,
            pRasterizationState: &raster,
            pMultisampleState: &multisample,
            pDepthStencilState: &depth,
            pColorBlendState: &blend,
            pDynamicState: &dynamic,
            layout: layout.raw,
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
        Ok(Pipeline {
            pipeline: self.own(pipeline, vk!(self.d, vkDestroyPipeline)),
            layout,
            format,
        })
    }
}
