vk_enum!(VkAttachmentLoadOp);
impl VkAttachmentLoadOp {
    pub const LOAD: Self = Self(0);
    pub const CLEAR: Self = Self(1);
    pub const DONT_CARE: Self = Self(2);
    pub const NONE: Self = Self(1000400000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ATTACHMENT_LOAD_OP_LOAD"),
            1 => Some("VK_ATTACHMENT_LOAD_OP_CLEAR"),
            2 => Some("VK_ATTACHMENT_LOAD_OP_DONT_CARE"),
            1000400000 => Some("VK_ATTACHMENT_LOAD_OP_NONE"),
            _ => None,
        }
    }
}
vk_enum!(VkAttachmentStoreOp);
impl VkAttachmentStoreOp {
    pub const STORE: Self = Self(0);
    pub const DONT_CARE: Self = Self(1);
    pub const NONE: Self = Self(1000301000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ATTACHMENT_STORE_OP_STORE"),
            1 => Some("VK_ATTACHMENT_STORE_OP_DONT_CARE"),
            1000301000 => Some("VK_ATTACHMENT_STORE_OP_NONE"),
            _ => None,
        }
    }
}
vk_enum!(VkBlendFactor);
impl VkBlendFactor {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    pub const SRC_COLOR: Self = Self(2);
    pub const ONE_MINUS_SRC_COLOR: Self = Self(3);
    pub const DST_COLOR: Self = Self(4);
    pub const ONE_MINUS_DST_COLOR: Self = Self(5);
    pub const SRC_ALPHA: Self = Self(6);
    pub const ONE_MINUS_SRC_ALPHA: Self = Self(7);
    pub const DST_ALPHA: Self = Self(8);
    pub const ONE_MINUS_DST_ALPHA: Self = Self(9);
    pub const CONSTANT_COLOR: Self = Self(10);
    pub const ONE_MINUS_CONSTANT_COLOR: Self = Self(11);
    pub const CONSTANT_ALPHA: Self = Self(12);
    pub const ONE_MINUS_CONSTANT_ALPHA: Self = Self(13);
    pub const SRC_ALPHA_SATURATE: Self = Self(14);
    pub const SRC1_COLOR: Self = Self(15);
    pub const ONE_MINUS_SRC1_COLOR: Self = Self(16);
    pub const SRC1_ALPHA: Self = Self(17);
    pub const ONE_MINUS_SRC1_ALPHA: Self = Self(18);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_BLEND_FACTOR_ZERO"),
            1 => Some("VK_BLEND_FACTOR_ONE"),
            2 => Some("VK_BLEND_FACTOR_SRC_COLOR"),
            3 => Some("VK_BLEND_FACTOR_ONE_MINUS_SRC_COLOR"),
            4 => Some("VK_BLEND_FACTOR_DST_COLOR"),
            5 => Some("VK_BLEND_FACTOR_ONE_MINUS_DST_COLOR"),
            6 => Some("VK_BLEND_FACTOR_SRC_ALPHA"),
            7 => Some("VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA"),
            8 => Some("VK_BLEND_FACTOR_DST_ALPHA"),
            9 => Some("VK_BLEND_FACTOR_ONE_MINUS_DST_ALPHA"),
            10 => Some("VK_BLEND_FACTOR_CONSTANT_COLOR"),
            11 => Some("VK_BLEND_FACTOR_ONE_MINUS_CONSTANT_COLOR"),
            12 => Some("VK_BLEND_FACTOR_CONSTANT_ALPHA"),
            13 => Some("VK_BLEND_FACTOR_ONE_MINUS_CONSTANT_ALPHA"),
            14 => Some("VK_BLEND_FACTOR_SRC_ALPHA_SATURATE"),
            15 => Some("VK_BLEND_FACTOR_SRC1_COLOR"),
            16 => Some("VK_BLEND_FACTOR_ONE_MINUS_SRC1_COLOR"),
            17 => Some("VK_BLEND_FACTOR_SRC1_ALPHA"),
            18 => Some("VK_BLEND_FACTOR_ONE_MINUS_SRC1_ALPHA"),
            _ => None,
        }
    }
}
vk_enum!(VkBlendOp);
impl VkBlendOp {
    pub const ADD: Self = Self(0);
    pub const SUBTRACT: Self = Self(1);
    pub const REVERSE_SUBTRACT: Self = Self(2);
    pub const MIN: Self = Self(3);
    pub const MAX: Self = Self(4);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_BLEND_OP_ADD"),
            1 => Some("VK_BLEND_OP_SUBTRACT"),
            2 => Some("VK_BLEND_OP_REVERSE_SUBTRACT"),
            3 => Some("VK_BLEND_OP_MIN"),
            4 => Some("VK_BLEND_OP_MAX"),
            _ => None,
        }
    }
}
vk_enum!(VkBorderColor);
impl VkBorderColor {
    pub const FLOAT_TRANSPARENT_BLACK: Self = Self(0);
    pub const INT_TRANSPARENT_BLACK: Self = Self(1);
    pub const FLOAT_OPAQUE_BLACK: Self = Self(2);
    pub const INT_OPAQUE_BLACK: Self = Self(3);
    pub const FLOAT_OPAQUE_WHITE: Self = Self(4);
    pub const INT_OPAQUE_WHITE: Self = Self(5);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK"),
            1 => Some("VK_BORDER_COLOR_INT_TRANSPARENT_BLACK"),
            2 => Some("VK_BORDER_COLOR_FLOAT_OPAQUE_BLACK"),
            3 => Some("VK_BORDER_COLOR_INT_OPAQUE_BLACK"),
            4 => Some("VK_BORDER_COLOR_FLOAT_OPAQUE_WHITE"),
            5 => Some("VK_BORDER_COLOR_INT_OPAQUE_WHITE"),
            _ => None,
        }
    }
}
vk_enum!(VkPipelineCacheHeaderVersion);
impl VkPipelineCacheHeaderVersion {
    pub const ONE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            1 => Some("VK_PIPELINE_CACHE_HEADER_VERSION_ONE"),
            _ => None,
        }
    }
}
vk_enum!(VkComponentSwizzle);
impl VkComponentSwizzle {
    pub const IDENTITY: Self = Self(0);
    pub const ZERO: Self = Self(1);
    pub const ONE: Self = Self(2);
    pub const R: Self = Self(3);
    pub const G: Self = Self(4);
    pub const B: Self = Self(5);
    pub const A: Self = Self(6);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_COMPONENT_SWIZZLE_IDENTITY"),
            1 => Some("VK_COMPONENT_SWIZZLE_ZERO"),
            2 => Some("VK_COMPONENT_SWIZZLE_ONE"),
            3 => Some("VK_COMPONENT_SWIZZLE_R"),
            4 => Some("VK_COMPONENT_SWIZZLE_G"),
            5 => Some("VK_COMPONENT_SWIZZLE_B"),
            6 => Some("VK_COMPONENT_SWIZZLE_A"),
            _ => None,
        }
    }
}
vk_enum!(VkCommandBufferLevel);
impl VkCommandBufferLevel {
    pub const PRIMARY: Self = Self(0);
    pub const SECONDARY: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_COMMAND_BUFFER_LEVEL_PRIMARY"),
            1 => Some("VK_COMMAND_BUFFER_LEVEL_SECONDARY"),
            _ => None,
        }
    }
}
vk_enum!(VkCompareOp);
impl VkCompareOp {
    pub const NEVER: Self = Self(0);
    pub const LESS: Self = Self(1);
    pub const EQUAL: Self = Self(2);
    pub const LESS_OR_EQUAL: Self = Self(3);
    pub const GREATER: Self = Self(4);
    pub const NOT_EQUAL: Self = Self(5);
    pub const GREATER_OR_EQUAL: Self = Self(6);
    pub const ALWAYS: Self = Self(7);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_COMPARE_OP_NEVER"),
            1 => Some("VK_COMPARE_OP_LESS"),
            2 => Some("VK_COMPARE_OP_EQUAL"),
            3 => Some("VK_COMPARE_OP_LESS_OR_EQUAL"),
            4 => Some("VK_COMPARE_OP_GREATER"),
            5 => Some("VK_COMPARE_OP_NOT_EQUAL"),
            6 => Some("VK_COMPARE_OP_GREATER_OR_EQUAL"),
            7 => Some("VK_COMPARE_OP_ALWAYS"),
            _ => None,
        }
    }
}
vk_enum!(VkDescriptorType);
impl VkDescriptorType {
    pub const SAMPLER: Self = Self(0);
    pub const COMBINED_IMAGE_SAMPLER: Self = Self(1);
    pub const SAMPLED_IMAGE: Self = Self(2);
    pub const STORAGE_IMAGE: Self = Self(3);
    pub const UNIFORM_TEXEL_BUFFER: Self = Self(4);
    pub const STORAGE_TEXEL_BUFFER: Self = Self(5);
    pub const UNIFORM_BUFFER: Self = Self(6);
    pub const STORAGE_BUFFER: Self = Self(7);
    pub const UNIFORM_BUFFER_DYNAMIC: Self = Self(8);
    pub const STORAGE_BUFFER_DYNAMIC: Self = Self(9);
    pub const INPUT_ATTACHMENT: Self = Self(10);
    pub const INLINE_UNIFORM_BLOCK: Self = Self(1000138000);
    pub const ACCELERATION_STRUCTURE_KHR: Self = Self(1000150000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_DESCRIPTOR_TYPE_SAMPLER"),
            1 => Some("VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER"),
            2 => Some("VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE"),
            3 => Some("VK_DESCRIPTOR_TYPE_STORAGE_IMAGE"),
            4 => Some("VK_DESCRIPTOR_TYPE_UNIFORM_TEXEL_BUFFER"),
            5 => Some("VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER"),
            6 => Some("VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER"),
            7 => Some("VK_DESCRIPTOR_TYPE_STORAGE_BUFFER"),
            8 => Some("VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER_DYNAMIC"),
            9 => Some("VK_DESCRIPTOR_TYPE_STORAGE_BUFFER_DYNAMIC"),
            10 => Some("VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT"),
            1000138000 => Some("VK_DESCRIPTOR_TYPE_INLINE_UNIFORM_BLOCK"),
            1000150000 => Some("VK_DESCRIPTOR_TYPE_ACCELERATION_STRUCTURE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkDynamicState);
impl VkDynamicState {
    pub const VIEWPORT: Self = Self(0);
    pub const SCISSOR: Self = Self(1);
    pub const LINE_WIDTH: Self = Self(2);
    pub const DEPTH_BIAS: Self = Self(3);
    pub const BLEND_CONSTANTS: Self = Self(4);
    pub const DEPTH_BOUNDS: Self = Self(5);
    pub const STENCIL_COMPARE_MASK: Self = Self(6);
    pub const STENCIL_WRITE_MASK: Self = Self(7);
    pub const STENCIL_REFERENCE: Self = Self(8);
    pub const CULL_MODE: Self = Self(1000267000);
    pub const FRONT_FACE: Self = Self(1000267001);
    pub const PRIMITIVE_TOPOLOGY: Self = Self(1000267002);
    pub const VIEWPORT_WITH_COUNT: Self = Self(1000267003);
    pub const SCISSOR_WITH_COUNT: Self = Self(1000267004);
    pub const VERTEX_INPUT_BINDING_STRIDE: Self = Self(1000267005);
    pub const DEPTH_TEST_ENABLE: Self = Self(1000267006);
    pub const DEPTH_WRITE_ENABLE: Self = Self(1000267007);
    pub const DEPTH_COMPARE_OP: Self = Self(1000267008);
    pub const DEPTH_BOUNDS_TEST_ENABLE: Self = Self(1000267009);
    pub const STENCIL_TEST_ENABLE: Self = Self(1000267010);
    pub const STENCIL_OP: Self = Self(1000267011);
    pub const RASTERIZER_DISCARD_ENABLE: Self = Self(1000377001);
    pub const DEPTH_BIAS_ENABLE: Self = Self(1000377002);
    pub const PRIMITIVE_RESTART_ENABLE: Self = Self(1000377004);
    pub const LINE_STIPPLE: Self = Self(1000259000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_DYNAMIC_STATE_VIEWPORT"),
            1 => Some("VK_DYNAMIC_STATE_SCISSOR"),
            2 => Some("VK_DYNAMIC_STATE_LINE_WIDTH"),
            3 => Some("VK_DYNAMIC_STATE_DEPTH_BIAS"),
            4 => Some("VK_DYNAMIC_STATE_BLEND_CONSTANTS"),
            5 => Some("VK_DYNAMIC_STATE_DEPTH_BOUNDS"),
            6 => Some("VK_DYNAMIC_STATE_STENCIL_COMPARE_MASK"),
            7 => Some("VK_DYNAMIC_STATE_STENCIL_WRITE_MASK"),
            8 => Some("VK_DYNAMIC_STATE_STENCIL_REFERENCE"),
            1000267000 => Some("VK_DYNAMIC_STATE_CULL_MODE"),
            1000267001 => Some("VK_DYNAMIC_STATE_FRONT_FACE"),
            1000267002 => Some("VK_DYNAMIC_STATE_PRIMITIVE_TOPOLOGY"),
            1000267003 => Some("VK_DYNAMIC_STATE_VIEWPORT_WITH_COUNT"),
            1000267004 => Some("VK_DYNAMIC_STATE_SCISSOR_WITH_COUNT"),
            1000267005 => Some("VK_DYNAMIC_STATE_VERTEX_INPUT_BINDING_STRIDE"),
            1000267006 => Some("VK_DYNAMIC_STATE_DEPTH_TEST_ENABLE"),
            1000267007 => Some("VK_DYNAMIC_STATE_DEPTH_WRITE_ENABLE"),
            1000267008 => Some("VK_DYNAMIC_STATE_DEPTH_COMPARE_OP"),
            1000267009 => Some("VK_DYNAMIC_STATE_DEPTH_BOUNDS_TEST_ENABLE"),
            1000267010 => Some("VK_DYNAMIC_STATE_STENCIL_TEST_ENABLE"),
            1000267011 => Some("VK_DYNAMIC_STATE_STENCIL_OP"),
            1000377001 => Some("VK_DYNAMIC_STATE_RASTERIZER_DISCARD_ENABLE"),
            1000377002 => Some("VK_DYNAMIC_STATE_DEPTH_BIAS_ENABLE"),
            1000377004 => Some("VK_DYNAMIC_STATE_PRIMITIVE_RESTART_ENABLE"),
            1000259000 => Some("VK_DYNAMIC_STATE_LINE_STIPPLE"),
            _ => None,
        }
    }
}
vk_enum!(VkPolygonMode);
impl VkPolygonMode {
    pub const FILL: Self = Self(0);
    pub const LINE: Self = Self(1);
    pub const POINT: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_POLYGON_MODE_FILL"),
            1 => Some("VK_POLYGON_MODE_LINE"),
            2 => Some("VK_POLYGON_MODE_POINT"),
            _ => None,
        }
    }
}
vk_enum!(VkFormat);
impl VkFormat {
    pub const UNDEFINED: Self = Self(0);
    pub const R4G4_UNORM_PACK8: Self = Self(1);
    pub const R4G4B4A4_UNORM_PACK16: Self = Self(2);
    pub const B4G4R4A4_UNORM_PACK16: Self = Self(3);
    pub const R5G6B5_UNORM_PACK16: Self = Self(4);
    pub const B5G6R5_UNORM_PACK16: Self = Self(5);
    pub const R5G5B5A1_UNORM_PACK16: Self = Self(6);
    pub const B5G5R5A1_UNORM_PACK16: Self = Self(7);
    pub const A1R5G5B5_UNORM_PACK16: Self = Self(8);
    pub const R8_UNORM: Self = Self(9);
    pub const R8_SNORM: Self = Self(10);
    pub const R8_USCALED: Self = Self(11);
    pub const R8_SSCALED: Self = Self(12);
    pub const R8_UINT: Self = Self(13);
    pub const R8_SINT: Self = Self(14);
    pub const R8_SRGB: Self = Self(15);
    pub const R8G8_UNORM: Self = Self(16);
    pub const R8G8_SNORM: Self = Self(17);
    pub const R8G8_USCALED: Self = Self(18);
    pub const R8G8_SSCALED: Self = Self(19);
    pub const R8G8_UINT: Self = Self(20);
    pub const R8G8_SINT: Self = Self(21);
    pub const R8G8_SRGB: Self = Self(22);
    pub const R8G8B8_UNORM: Self = Self(23);
    pub const R8G8B8_SNORM: Self = Self(24);
    pub const R8G8B8_USCALED: Self = Self(25);
    pub const R8G8B8_SSCALED: Self = Self(26);
    pub const R8G8B8_UINT: Self = Self(27);
    pub const R8G8B8_SINT: Self = Self(28);
    pub const R8G8B8_SRGB: Self = Self(29);
    pub const B8G8R8_UNORM: Self = Self(30);
    pub const B8G8R8_SNORM: Self = Self(31);
    pub const B8G8R8_USCALED: Self = Self(32);
    pub const B8G8R8_SSCALED: Self = Self(33);
    pub const B8G8R8_UINT: Self = Self(34);
    pub const B8G8R8_SINT: Self = Self(35);
    pub const B8G8R8_SRGB: Self = Self(36);
    pub const R8G8B8A8_UNORM: Self = Self(37);
    pub const R8G8B8A8_SNORM: Self = Self(38);
    pub const R8G8B8A8_USCALED: Self = Self(39);
    pub const R8G8B8A8_SSCALED: Self = Self(40);
    pub const R8G8B8A8_UINT: Self = Self(41);
    pub const R8G8B8A8_SINT: Self = Self(42);
    pub const R8G8B8A8_SRGB: Self = Self(43);
    pub const B8G8R8A8_UNORM: Self = Self(44);
    pub const B8G8R8A8_SNORM: Self = Self(45);
    pub const B8G8R8A8_USCALED: Self = Self(46);
    pub const B8G8R8A8_SSCALED: Self = Self(47);
    pub const B8G8R8A8_UINT: Self = Self(48);
    pub const B8G8R8A8_SINT: Self = Self(49);
    pub const B8G8R8A8_SRGB: Self = Self(50);
    pub const A8B8G8R8_UNORM_PACK32: Self = Self(51);
    pub const A8B8G8R8_SNORM_PACK32: Self = Self(52);
    pub const A8B8G8R8_USCALED_PACK32: Self = Self(53);
    pub const A8B8G8R8_SSCALED_PACK32: Self = Self(54);
    pub const A8B8G8R8_UINT_PACK32: Self = Self(55);
    pub const A8B8G8R8_SINT_PACK32: Self = Self(56);
    pub const A8B8G8R8_SRGB_PACK32: Self = Self(57);
    pub const A2R10G10B10_UNORM_PACK32: Self = Self(58);
    pub const A2R10G10B10_SNORM_PACK32: Self = Self(59);
    pub const A2R10G10B10_USCALED_PACK32: Self = Self(60);
    pub const A2R10G10B10_SSCALED_PACK32: Self = Self(61);
    pub const A2R10G10B10_UINT_PACK32: Self = Self(62);
    pub const A2R10G10B10_SINT_PACK32: Self = Self(63);
    pub const A2B10G10R10_UNORM_PACK32: Self = Self(64);
    pub const A2B10G10R10_SNORM_PACK32: Self = Self(65);
    pub const A2B10G10R10_USCALED_PACK32: Self = Self(66);
    pub const A2B10G10R10_SSCALED_PACK32: Self = Self(67);
    pub const A2B10G10R10_UINT_PACK32: Self = Self(68);
    pub const A2B10G10R10_SINT_PACK32: Self = Self(69);
    pub const R16_UNORM: Self = Self(70);
    pub const R16_SNORM: Self = Self(71);
    pub const R16_USCALED: Self = Self(72);
    pub const R16_SSCALED: Self = Self(73);
    pub const R16_UINT: Self = Self(74);
    pub const R16_SINT: Self = Self(75);
    pub const R16_SFLOAT: Self = Self(76);
    pub const R16G16_UNORM: Self = Self(77);
    pub const R16G16_SNORM: Self = Self(78);
    pub const R16G16_USCALED: Self = Self(79);
    pub const R16G16_SSCALED: Self = Self(80);
    pub const R16G16_UINT: Self = Self(81);
    pub const R16G16_SINT: Self = Self(82);
    pub const R16G16_SFLOAT: Self = Self(83);
    pub const R16G16B16_UNORM: Self = Self(84);
    pub const R16G16B16_SNORM: Self = Self(85);
    pub const R16G16B16_USCALED: Self = Self(86);
    pub const R16G16B16_SSCALED: Self = Self(87);
    pub const R16G16B16_UINT: Self = Self(88);
    pub const R16G16B16_SINT: Self = Self(89);
    pub const R16G16B16_SFLOAT: Self = Self(90);
    pub const R16G16B16A16_UNORM: Self = Self(91);
    pub const R16G16B16A16_SNORM: Self = Self(92);
    pub const R16G16B16A16_USCALED: Self = Self(93);
    pub const R16G16B16A16_SSCALED: Self = Self(94);
    pub const R16G16B16A16_UINT: Self = Self(95);
    pub const R16G16B16A16_SINT: Self = Self(96);
    pub const R16G16B16A16_SFLOAT: Self = Self(97);
    pub const R32_UINT: Self = Self(98);
    pub const R32_SINT: Self = Self(99);
    pub const R32_SFLOAT: Self = Self(100);
    pub const R32G32_UINT: Self = Self(101);
    pub const R32G32_SINT: Self = Self(102);
    pub const R32G32_SFLOAT: Self = Self(103);
    pub const R32G32B32_UINT: Self = Self(104);
    pub const R32G32B32_SINT: Self = Self(105);
    pub const R32G32B32_SFLOAT: Self = Self(106);
    pub const R32G32B32A32_UINT: Self = Self(107);
    pub const R32G32B32A32_SINT: Self = Self(108);
    pub const R32G32B32A32_SFLOAT: Self = Self(109);
    pub const R64_UINT: Self = Self(110);
    pub const R64_SINT: Self = Self(111);
    pub const R64_SFLOAT: Self = Self(112);
    pub const R64G64_UINT: Self = Self(113);
    pub const R64G64_SINT: Self = Self(114);
    pub const R64G64_SFLOAT: Self = Self(115);
    pub const R64G64B64_UINT: Self = Self(116);
    pub const R64G64B64_SINT: Self = Self(117);
    pub const R64G64B64_SFLOAT: Self = Self(118);
    pub const R64G64B64A64_UINT: Self = Self(119);
    pub const R64G64B64A64_SINT: Self = Self(120);
    pub const R64G64B64A64_SFLOAT: Self = Self(121);
    pub const B10G11R11_UFLOAT_PACK32: Self = Self(122);
    pub const E5B9G9R9_UFLOAT_PACK32: Self = Self(123);
    pub const D16_UNORM: Self = Self(124);
    pub const X8_D24_UNORM_PACK32: Self = Self(125);
    pub const D32_SFLOAT: Self = Self(126);
    pub const S8_UINT: Self = Self(127);
    pub const D16_UNORM_S8_UINT: Self = Self(128);
    pub const D24_UNORM_S8_UINT: Self = Self(129);
    pub const D32_SFLOAT_S8_UINT: Self = Self(130);
    pub const BC1_RGB_UNORM_BLOCK: Self = Self(131);
    pub const BC1_RGB_SRGB_BLOCK: Self = Self(132);
    pub const BC1_RGBA_UNORM_BLOCK: Self = Self(133);
    pub const BC1_RGBA_SRGB_BLOCK: Self = Self(134);
    pub const BC2_UNORM_BLOCK: Self = Self(135);
    pub const BC2_SRGB_BLOCK: Self = Self(136);
    pub const BC3_UNORM_BLOCK: Self = Self(137);
    pub const BC3_SRGB_BLOCK: Self = Self(138);
    pub const BC4_UNORM_BLOCK: Self = Self(139);
    pub const BC4_SNORM_BLOCK: Self = Self(140);
    pub const BC5_UNORM_BLOCK: Self = Self(141);
    pub const BC5_SNORM_BLOCK: Self = Self(142);
    pub const BC6H_UFLOAT_BLOCK: Self = Self(143);
    pub const BC6H_SFLOAT_BLOCK: Self = Self(144);
    pub const BC7_UNORM_BLOCK: Self = Self(145);
    pub const BC7_SRGB_BLOCK: Self = Self(146);
    pub const ETC2_R8G8B8_UNORM_BLOCK: Self = Self(147);
    pub const ETC2_R8G8B8_SRGB_BLOCK: Self = Self(148);
    pub const ETC2_R8G8B8A1_UNORM_BLOCK: Self = Self(149);
    pub const ETC2_R8G8B8A1_SRGB_BLOCK: Self = Self(150);
    pub const ETC2_R8G8B8A8_UNORM_BLOCK: Self = Self(151);
    pub const ETC2_R8G8B8A8_SRGB_BLOCK: Self = Self(152);
    pub const EAC_R11_UNORM_BLOCK: Self = Self(153);
    pub const EAC_R11_SNORM_BLOCK: Self = Self(154);
    pub const EAC_R11G11_UNORM_BLOCK: Self = Self(155);
    pub const EAC_R11G11_SNORM_BLOCK: Self = Self(156);
    pub const ASTC_4x4_UNORM_BLOCK: Self = Self(157);
    pub const ASTC_4x4_SRGB_BLOCK: Self = Self(158);
    pub const ASTC_5x4_UNORM_BLOCK: Self = Self(159);
    pub const ASTC_5x4_SRGB_BLOCK: Self = Self(160);
    pub const ASTC_5x5_UNORM_BLOCK: Self = Self(161);
    pub const ASTC_5x5_SRGB_BLOCK: Self = Self(162);
    pub const ASTC_6x5_UNORM_BLOCK: Self = Self(163);
    pub const ASTC_6x5_SRGB_BLOCK: Self = Self(164);
    pub const ASTC_6x6_UNORM_BLOCK: Self = Self(165);
    pub const ASTC_6x6_SRGB_BLOCK: Self = Self(166);
    pub const ASTC_8x5_UNORM_BLOCK: Self = Self(167);
    pub const ASTC_8x5_SRGB_BLOCK: Self = Self(168);
    pub const ASTC_8x6_UNORM_BLOCK: Self = Self(169);
    pub const ASTC_8x6_SRGB_BLOCK: Self = Self(170);
    pub const ASTC_8x8_UNORM_BLOCK: Self = Self(171);
    pub const ASTC_8x8_SRGB_BLOCK: Self = Self(172);
    pub const ASTC_10x5_UNORM_BLOCK: Self = Self(173);
    pub const ASTC_10x5_SRGB_BLOCK: Self = Self(174);
    pub const ASTC_10x6_UNORM_BLOCK: Self = Self(175);
    pub const ASTC_10x6_SRGB_BLOCK: Self = Self(176);
    pub const ASTC_10x8_UNORM_BLOCK: Self = Self(177);
    pub const ASTC_10x8_SRGB_BLOCK: Self = Self(178);
    pub const ASTC_10x10_UNORM_BLOCK: Self = Self(179);
    pub const ASTC_10x10_SRGB_BLOCK: Self = Self(180);
    pub const ASTC_12x10_UNORM_BLOCK: Self = Self(181);
    pub const ASTC_12x10_SRGB_BLOCK: Self = Self(182);
    pub const ASTC_12x12_UNORM_BLOCK: Self = Self(183);
    pub const ASTC_12x12_SRGB_BLOCK: Self = Self(184);
    pub const G8B8G8R8_422_UNORM: Self = Self(1000156000);
    pub const B8G8R8G8_422_UNORM: Self = Self(1000156001);
    pub const G8_B8_R8_3PLANE_420_UNORM: Self = Self(1000156002);
    pub const G8_B8R8_2PLANE_420_UNORM: Self = Self(1000156003);
    pub const G8_B8_R8_3PLANE_422_UNORM: Self = Self(1000156004);
    pub const G8_B8R8_2PLANE_422_UNORM: Self = Self(1000156005);
    pub const G8_B8_R8_3PLANE_444_UNORM: Self = Self(1000156006);
    pub const R10X6_UNORM_PACK16: Self = Self(1000156007);
    pub const R10X6G10X6_UNORM_2PACK16: Self = Self(1000156008);
    pub const R10X6G10X6B10X6A10X6_UNORM_4PACK16: Self = Self(1000156009);
    pub const G10X6B10X6G10X6R10X6_422_UNORM_4PACK16: Self = Self(1000156010);
    pub const B10X6G10X6R10X6G10X6_422_UNORM_4PACK16: Self = Self(1000156011);
    pub const G10X6_B10X6_R10X6_3PLANE_420_UNORM_3PACK16: Self = Self(1000156012);
    pub const G10X6_B10X6R10X6_2PLANE_420_UNORM_3PACK16: Self = Self(1000156013);
    pub const G10X6_B10X6_R10X6_3PLANE_422_UNORM_3PACK16: Self = Self(1000156014);
    pub const G10X6_B10X6R10X6_2PLANE_422_UNORM_3PACK16: Self = Self(1000156015);
    pub const G10X6_B10X6_R10X6_3PLANE_444_UNORM_3PACK16: Self = Self(1000156016);
    pub const R12X4_UNORM_PACK16: Self = Self(1000156017);
    pub const R12X4G12X4_UNORM_2PACK16: Self = Self(1000156018);
    pub const R12X4G12X4B12X4A12X4_UNORM_4PACK16: Self = Self(1000156019);
    pub const G12X4B12X4G12X4R12X4_422_UNORM_4PACK16: Self = Self(1000156020);
    pub const B12X4G12X4R12X4G12X4_422_UNORM_4PACK16: Self = Self(1000156021);
    pub const G12X4_B12X4_R12X4_3PLANE_420_UNORM_3PACK16: Self = Self(1000156022);
    pub const G12X4_B12X4R12X4_2PLANE_420_UNORM_3PACK16: Self = Self(1000156023);
    pub const G12X4_B12X4_R12X4_3PLANE_422_UNORM_3PACK16: Self = Self(1000156024);
    pub const G12X4_B12X4R12X4_2PLANE_422_UNORM_3PACK16: Self = Self(1000156025);
    pub const G12X4_B12X4_R12X4_3PLANE_444_UNORM_3PACK16: Self = Self(1000156026);
    pub const G16B16G16R16_422_UNORM: Self = Self(1000156027);
    pub const B16G16R16G16_422_UNORM: Self = Self(1000156028);
    pub const G16_B16_R16_3PLANE_420_UNORM: Self = Self(1000156029);
    pub const G16_B16R16_2PLANE_420_UNORM: Self = Self(1000156030);
    pub const G16_B16_R16_3PLANE_422_UNORM: Self = Self(1000156031);
    pub const G16_B16R16_2PLANE_422_UNORM: Self = Self(1000156032);
    pub const G16_B16_R16_3PLANE_444_UNORM: Self = Self(1000156033);
    pub const G8_B8R8_2PLANE_444_UNORM: Self = Self(1000330000);
    pub const G10X6_B10X6R10X6_2PLANE_444_UNORM_3PACK16: Self = Self(1000330001);
    pub const G12X4_B12X4R12X4_2PLANE_444_UNORM_3PACK16: Self = Self(1000330002);
    pub const G16_B16R16_2PLANE_444_UNORM: Self = Self(1000330003);
    pub const A4R4G4B4_UNORM_PACK16: Self = Self(1000340000);
    pub const A4B4G4R4_UNORM_PACK16: Self = Self(1000340001);
    pub const ASTC_4x4_SFLOAT_BLOCK: Self = Self(1000066000);
    pub const ASTC_5x4_SFLOAT_BLOCK: Self = Self(1000066001);
    pub const ASTC_5x5_SFLOAT_BLOCK: Self = Self(1000066002);
    pub const ASTC_6x5_SFLOAT_BLOCK: Self = Self(1000066003);
    pub const ASTC_6x6_SFLOAT_BLOCK: Self = Self(1000066004);
    pub const ASTC_8x5_SFLOAT_BLOCK: Self = Self(1000066005);
    pub const ASTC_8x6_SFLOAT_BLOCK: Self = Self(1000066006);
    pub const ASTC_8x8_SFLOAT_BLOCK: Self = Self(1000066007);
    pub const ASTC_10x5_SFLOAT_BLOCK: Self = Self(1000066008);
    pub const ASTC_10x6_SFLOAT_BLOCK: Self = Self(1000066009);
    pub const ASTC_10x8_SFLOAT_BLOCK: Self = Self(1000066010);
    pub const ASTC_10x10_SFLOAT_BLOCK: Self = Self(1000066011);
    pub const ASTC_12x10_SFLOAT_BLOCK: Self = Self(1000066012);
    pub const ASTC_12x12_SFLOAT_BLOCK: Self = Self(1000066013);
    pub const A1B5G5R5_UNORM_PACK16: Self = Self(1000470000);
    pub const A8_UNORM: Self = Self(1000470001);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_FORMAT_UNDEFINED"),
            1 => Some("VK_FORMAT_R4G4_UNORM_PACK8"),
            2 => Some("VK_FORMAT_R4G4B4A4_UNORM_PACK16"),
            3 => Some("VK_FORMAT_B4G4R4A4_UNORM_PACK16"),
            4 => Some("VK_FORMAT_R5G6B5_UNORM_PACK16"),
            5 => Some("VK_FORMAT_B5G6R5_UNORM_PACK16"),
            6 => Some("VK_FORMAT_R5G5B5A1_UNORM_PACK16"),
            7 => Some("VK_FORMAT_B5G5R5A1_UNORM_PACK16"),
            8 => Some("VK_FORMAT_A1R5G5B5_UNORM_PACK16"),
            9 => Some("VK_FORMAT_R8_UNORM"),
            10 => Some("VK_FORMAT_R8_SNORM"),
            11 => Some("VK_FORMAT_R8_USCALED"),
            12 => Some("VK_FORMAT_R8_SSCALED"),
            13 => Some("VK_FORMAT_R8_UINT"),
            14 => Some("VK_FORMAT_R8_SINT"),
            15 => Some("VK_FORMAT_R8_SRGB"),
            16 => Some("VK_FORMAT_R8G8_UNORM"),
            17 => Some("VK_FORMAT_R8G8_SNORM"),
            18 => Some("VK_FORMAT_R8G8_USCALED"),
            19 => Some("VK_FORMAT_R8G8_SSCALED"),
            20 => Some("VK_FORMAT_R8G8_UINT"),
            21 => Some("VK_FORMAT_R8G8_SINT"),
            22 => Some("VK_FORMAT_R8G8_SRGB"),
            23 => Some("VK_FORMAT_R8G8B8_UNORM"),
            24 => Some("VK_FORMAT_R8G8B8_SNORM"),
            25 => Some("VK_FORMAT_R8G8B8_USCALED"),
            26 => Some("VK_FORMAT_R8G8B8_SSCALED"),
            27 => Some("VK_FORMAT_R8G8B8_UINT"),
            28 => Some("VK_FORMAT_R8G8B8_SINT"),
            29 => Some("VK_FORMAT_R8G8B8_SRGB"),
            30 => Some("VK_FORMAT_B8G8R8_UNORM"),
            31 => Some("VK_FORMAT_B8G8R8_SNORM"),
            32 => Some("VK_FORMAT_B8G8R8_USCALED"),
            33 => Some("VK_FORMAT_B8G8R8_SSCALED"),
            34 => Some("VK_FORMAT_B8G8R8_UINT"),
            35 => Some("VK_FORMAT_B8G8R8_SINT"),
            36 => Some("VK_FORMAT_B8G8R8_SRGB"),
            37 => Some("VK_FORMAT_R8G8B8A8_UNORM"),
            38 => Some("VK_FORMAT_R8G8B8A8_SNORM"),
            39 => Some("VK_FORMAT_R8G8B8A8_USCALED"),
            40 => Some("VK_FORMAT_R8G8B8A8_SSCALED"),
            41 => Some("VK_FORMAT_R8G8B8A8_UINT"),
            42 => Some("VK_FORMAT_R8G8B8A8_SINT"),
            43 => Some("VK_FORMAT_R8G8B8A8_SRGB"),
            44 => Some("VK_FORMAT_B8G8R8A8_UNORM"),
            45 => Some("VK_FORMAT_B8G8R8A8_SNORM"),
            46 => Some("VK_FORMAT_B8G8R8A8_USCALED"),
            47 => Some("VK_FORMAT_B8G8R8A8_SSCALED"),
            48 => Some("VK_FORMAT_B8G8R8A8_UINT"),
            49 => Some("VK_FORMAT_B8G8R8A8_SINT"),
            50 => Some("VK_FORMAT_B8G8R8A8_SRGB"),
            51 => Some("VK_FORMAT_A8B8G8R8_UNORM_PACK32"),
            52 => Some("VK_FORMAT_A8B8G8R8_SNORM_PACK32"),
            53 => Some("VK_FORMAT_A8B8G8R8_USCALED_PACK32"),
            54 => Some("VK_FORMAT_A8B8G8R8_SSCALED_PACK32"),
            55 => Some("VK_FORMAT_A8B8G8R8_UINT_PACK32"),
            56 => Some("VK_FORMAT_A8B8G8R8_SINT_PACK32"),
            57 => Some("VK_FORMAT_A8B8G8R8_SRGB_PACK32"),
            58 => Some("VK_FORMAT_A2R10G10B10_UNORM_PACK32"),
            59 => Some("VK_FORMAT_A2R10G10B10_SNORM_PACK32"),
            60 => Some("VK_FORMAT_A2R10G10B10_USCALED_PACK32"),
            61 => Some("VK_FORMAT_A2R10G10B10_SSCALED_PACK32"),
            62 => Some("VK_FORMAT_A2R10G10B10_UINT_PACK32"),
            63 => Some("VK_FORMAT_A2R10G10B10_SINT_PACK32"),
            64 => Some("VK_FORMAT_A2B10G10R10_UNORM_PACK32"),
            65 => Some("VK_FORMAT_A2B10G10R10_SNORM_PACK32"),
            66 => Some("VK_FORMAT_A2B10G10R10_USCALED_PACK32"),
            67 => Some("VK_FORMAT_A2B10G10R10_SSCALED_PACK32"),
            68 => Some("VK_FORMAT_A2B10G10R10_UINT_PACK32"),
            69 => Some("VK_FORMAT_A2B10G10R10_SINT_PACK32"),
            70 => Some("VK_FORMAT_R16_UNORM"),
            71 => Some("VK_FORMAT_R16_SNORM"),
            72 => Some("VK_FORMAT_R16_USCALED"),
            73 => Some("VK_FORMAT_R16_SSCALED"),
            74 => Some("VK_FORMAT_R16_UINT"),
            75 => Some("VK_FORMAT_R16_SINT"),
            76 => Some("VK_FORMAT_R16_SFLOAT"),
            77 => Some("VK_FORMAT_R16G16_UNORM"),
            78 => Some("VK_FORMAT_R16G16_SNORM"),
            79 => Some("VK_FORMAT_R16G16_USCALED"),
            80 => Some("VK_FORMAT_R16G16_SSCALED"),
            81 => Some("VK_FORMAT_R16G16_UINT"),
            82 => Some("VK_FORMAT_R16G16_SINT"),
            83 => Some("VK_FORMAT_R16G16_SFLOAT"),
            84 => Some("VK_FORMAT_R16G16B16_UNORM"),
            85 => Some("VK_FORMAT_R16G16B16_SNORM"),
            86 => Some("VK_FORMAT_R16G16B16_USCALED"),
            87 => Some("VK_FORMAT_R16G16B16_SSCALED"),
            88 => Some("VK_FORMAT_R16G16B16_UINT"),
            89 => Some("VK_FORMAT_R16G16B16_SINT"),
            90 => Some("VK_FORMAT_R16G16B16_SFLOAT"),
            91 => Some("VK_FORMAT_R16G16B16A16_UNORM"),
            92 => Some("VK_FORMAT_R16G16B16A16_SNORM"),
            93 => Some("VK_FORMAT_R16G16B16A16_USCALED"),
            94 => Some("VK_FORMAT_R16G16B16A16_SSCALED"),
            95 => Some("VK_FORMAT_R16G16B16A16_UINT"),
            96 => Some("VK_FORMAT_R16G16B16A16_SINT"),
            97 => Some("VK_FORMAT_R16G16B16A16_SFLOAT"),
            98 => Some("VK_FORMAT_R32_UINT"),
            99 => Some("VK_FORMAT_R32_SINT"),
            100 => Some("VK_FORMAT_R32_SFLOAT"),
            101 => Some("VK_FORMAT_R32G32_UINT"),
            102 => Some("VK_FORMAT_R32G32_SINT"),
            103 => Some("VK_FORMAT_R32G32_SFLOAT"),
            104 => Some("VK_FORMAT_R32G32B32_UINT"),
            105 => Some("VK_FORMAT_R32G32B32_SINT"),
            106 => Some("VK_FORMAT_R32G32B32_SFLOAT"),
            107 => Some("VK_FORMAT_R32G32B32A32_UINT"),
            108 => Some("VK_FORMAT_R32G32B32A32_SINT"),
            109 => Some("VK_FORMAT_R32G32B32A32_SFLOAT"),
            110 => Some("VK_FORMAT_R64_UINT"),
            111 => Some("VK_FORMAT_R64_SINT"),
            112 => Some("VK_FORMAT_R64_SFLOAT"),
            113 => Some("VK_FORMAT_R64G64_UINT"),
            114 => Some("VK_FORMAT_R64G64_SINT"),
            115 => Some("VK_FORMAT_R64G64_SFLOAT"),
            116 => Some("VK_FORMAT_R64G64B64_UINT"),
            117 => Some("VK_FORMAT_R64G64B64_SINT"),
            118 => Some("VK_FORMAT_R64G64B64_SFLOAT"),
            119 => Some("VK_FORMAT_R64G64B64A64_UINT"),
            120 => Some("VK_FORMAT_R64G64B64A64_SINT"),
            121 => Some("VK_FORMAT_R64G64B64A64_SFLOAT"),
            122 => Some("VK_FORMAT_B10G11R11_UFLOAT_PACK32"),
            123 => Some("VK_FORMAT_E5B9G9R9_UFLOAT_PACK32"),
            124 => Some("VK_FORMAT_D16_UNORM"),
            125 => Some("VK_FORMAT_X8_D24_UNORM_PACK32"),
            126 => Some("VK_FORMAT_D32_SFLOAT"),
            127 => Some("VK_FORMAT_S8_UINT"),
            128 => Some("VK_FORMAT_D16_UNORM_S8_UINT"),
            129 => Some("VK_FORMAT_D24_UNORM_S8_UINT"),
            130 => Some("VK_FORMAT_D32_SFLOAT_S8_UINT"),
            131 => Some("VK_FORMAT_BC1_RGB_UNORM_BLOCK"),
            132 => Some("VK_FORMAT_BC1_RGB_SRGB_BLOCK"),
            133 => Some("VK_FORMAT_BC1_RGBA_UNORM_BLOCK"),
            134 => Some("VK_FORMAT_BC1_RGBA_SRGB_BLOCK"),
            135 => Some("VK_FORMAT_BC2_UNORM_BLOCK"),
            136 => Some("VK_FORMAT_BC2_SRGB_BLOCK"),
            137 => Some("VK_FORMAT_BC3_UNORM_BLOCK"),
            138 => Some("VK_FORMAT_BC3_SRGB_BLOCK"),
            139 => Some("VK_FORMAT_BC4_UNORM_BLOCK"),
            140 => Some("VK_FORMAT_BC4_SNORM_BLOCK"),
            141 => Some("VK_FORMAT_BC5_UNORM_BLOCK"),
            142 => Some("VK_FORMAT_BC5_SNORM_BLOCK"),
            143 => Some("VK_FORMAT_BC6H_UFLOAT_BLOCK"),
            144 => Some("VK_FORMAT_BC6H_SFLOAT_BLOCK"),
            145 => Some("VK_FORMAT_BC7_UNORM_BLOCK"),
            146 => Some("VK_FORMAT_BC7_SRGB_BLOCK"),
            147 => Some("VK_FORMAT_ETC2_R8G8B8_UNORM_BLOCK"),
            148 => Some("VK_FORMAT_ETC2_R8G8B8_SRGB_BLOCK"),
            149 => Some("VK_FORMAT_ETC2_R8G8B8A1_UNORM_BLOCK"),
            150 => Some("VK_FORMAT_ETC2_R8G8B8A1_SRGB_BLOCK"),
            151 => Some("VK_FORMAT_ETC2_R8G8B8A8_UNORM_BLOCK"),
            152 => Some("VK_FORMAT_ETC2_R8G8B8A8_SRGB_BLOCK"),
            153 => Some("VK_FORMAT_EAC_R11_UNORM_BLOCK"),
            154 => Some("VK_FORMAT_EAC_R11_SNORM_BLOCK"),
            155 => Some("VK_FORMAT_EAC_R11G11_UNORM_BLOCK"),
            156 => Some("VK_FORMAT_EAC_R11G11_SNORM_BLOCK"),
            157 => Some("VK_FORMAT_ASTC_4x4_UNORM_BLOCK"),
            158 => Some("VK_FORMAT_ASTC_4x4_SRGB_BLOCK"),
            159 => Some("VK_FORMAT_ASTC_5x4_UNORM_BLOCK"),
            160 => Some("VK_FORMAT_ASTC_5x4_SRGB_BLOCK"),
            161 => Some("VK_FORMAT_ASTC_5x5_UNORM_BLOCK"),
            162 => Some("VK_FORMAT_ASTC_5x5_SRGB_BLOCK"),
            163 => Some("VK_FORMAT_ASTC_6x5_UNORM_BLOCK"),
            164 => Some("VK_FORMAT_ASTC_6x5_SRGB_BLOCK"),
            165 => Some("VK_FORMAT_ASTC_6x6_UNORM_BLOCK"),
            166 => Some("VK_FORMAT_ASTC_6x6_SRGB_BLOCK"),
            167 => Some("VK_FORMAT_ASTC_8x5_UNORM_BLOCK"),
            168 => Some("VK_FORMAT_ASTC_8x5_SRGB_BLOCK"),
            169 => Some("VK_FORMAT_ASTC_8x6_UNORM_BLOCK"),
            170 => Some("VK_FORMAT_ASTC_8x6_SRGB_BLOCK"),
            171 => Some("VK_FORMAT_ASTC_8x8_UNORM_BLOCK"),
            172 => Some("VK_FORMAT_ASTC_8x8_SRGB_BLOCK"),
            173 => Some("VK_FORMAT_ASTC_10x5_UNORM_BLOCK"),
            174 => Some("VK_FORMAT_ASTC_10x5_SRGB_BLOCK"),
            175 => Some("VK_FORMAT_ASTC_10x6_UNORM_BLOCK"),
            176 => Some("VK_FORMAT_ASTC_10x6_SRGB_BLOCK"),
            177 => Some("VK_FORMAT_ASTC_10x8_UNORM_BLOCK"),
            178 => Some("VK_FORMAT_ASTC_10x8_SRGB_BLOCK"),
            179 => Some("VK_FORMAT_ASTC_10x10_UNORM_BLOCK"),
            180 => Some("VK_FORMAT_ASTC_10x10_SRGB_BLOCK"),
            181 => Some("VK_FORMAT_ASTC_12x10_UNORM_BLOCK"),
            182 => Some("VK_FORMAT_ASTC_12x10_SRGB_BLOCK"),
            183 => Some("VK_FORMAT_ASTC_12x12_UNORM_BLOCK"),
            184 => Some("VK_FORMAT_ASTC_12x12_SRGB_BLOCK"),
            1000156000 => Some("VK_FORMAT_G8B8G8R8_422_UNORM"),
            1000156001 => Some("VK_FORMAT_B8G8R8G8_422_UNORM"),
            1000156002 => Some("VK_FORMAT_G8_B8_R8_3PLANE_420_UNORM"),
            1000156003 => Some("VK_FORMAT_G8_B8R8_2PLANE_420_UNORM"),
            1000156004 => Some("VK_FORMAT_G8_B8_R8_3PLANE_422_UNORM"),
            1000156005 => Some("VK_FORMAT_G8_B8R8_2PLANE_422_UNORM"),
            1000156006 => Some("VK_FORMAT_G8_B8_R8_3PLANE_444_UNORM"),
            1000156007 => Some("VK_FORMAT_R10X6_UNORM_PACK16"),
            1000156008 => Some("VK_FORMAT_R10X6G10X6_UNORM_2PACK16"),
            1000156009 => Some("VK_FORMAT_R10X6G10X6B10X6A10X6_UNORM_4PACK16"),
            1000156010 => Some("VK_FORMAT_G10X6B10X6G10X6R10X6_422_UNORM_4PACK16"),
            1000156011 => Some("VK_FORMAT_B10X6G10X6R10X6G10X6_422_UNORM_4PACK16"),
            1000156012 => Some("VK_FORMAT_G10X6_B10X6_R10X6_3PLANE_420_UNORM_3PACK16"),
            1000156013 => Some("VK_FORMAT_G10X6_B10X6R10X6_2PLANE_420_UNORM_3PACK16"),
            1000156014 => Some("VK_FORMAT_G10X6_B10X6_R10X6_3PLANE_422_UNORM_3PACK16"),
            1000156015 => Some("VK_FORMAT_G10X6_B10X6R10X6_2PLANE_422_UNORM_3PACK16"),
            1000156016 => Some("VK_FORMAT_G10X6_B10X6_R10X6_3PLANE_444_UNORM_3PACK16"),
            1000156017 => Some("VK_FORMAT_R12X4_UNORM_PACK16"),
            1000156018 => Some("VK_FORMAT_R12X4G12X4_UNORM_2PACK16"),
            1000156019 => Some("VK_FORMAT_R12X4G12X4B12X4A12X4_UNORM_4PACK16"),
            1000156020 => Some("VK_FORMAT_G12X4B12X4G12X4R12X4_422_UNORM_4PACK16"),
            1000156021 => Some("VK_FORMAT_B12X4G12X4R12X4G12X4_422_UNORM_4PACK16"),
            1000156022 => Some("VK_FORMAT_G12X4_B12X4_R12X4_3PLANE_420_UNORM_3PACK16"),
            1000156023 => Some("VK_FORMAT_G12X4_B12X4R12X4_2PLANE_420_UNORM_3PACK16"),
            1000156024 => Some("VK_FORMAT_G12X4_B12X4_R12X4_3PLANE_422_UNORM_3PACK16"),
            1000156025 => Some("VK_FORMAT_G12X4_B12X4R12X4_2PLANE_422_UNORM_3PACK16"),
            1000156026 => Some("VK_FORMAT_G12X4_B12X4_R12X4_3PLANE_444_UNORM_3PACK16"),
            1000156027 => Some("VK_FORMAT_G16B16G16R16_422_UNORM"),
            1000156028 => Some("VK_FORMAT_B16G16R16G16_422_UNORM"),
            1000156029 => Some("VK_FORMAT_G16_B16_R16_3PLANE_420_UNORM"),
            1000156030 => Some("VK_FORMAT_G16_B16R16_2PLANE_420_UNORM"),
            1000156031 => Some("VK_FORMAT_G16_B16_R16_3PLANE_422_UNORM"),
            1000156032 => Some("VK_FORMAT_G16_B16R16_2PLANE_422_UNORM"),
            1000156033 => Some("VK_FORMAT_G16_B16_R16_3PLANE_444_UNORM"),
            1000330000 => Some("VK_FORMAT_G8_B8R8_2PLANE_444_UNORM"),
            1000330001 => Some("VK_FORMAT_G10X6_B10X6R10X6_2PLANE_444_UNORM_3PACK16"),
            1000330002 => Some("VK_FORMAT_G12X4_B12X4R12X4_2PLANE_444_UNORM_3PACK16"),
            1000330003 => Some("VK_FORMAT_G16_B16R16_2PLANE_444_UNORM"),
            1000340000 => Some("VK_FORMAT_A4R4G4B4_UNORM_PACK16"),
            1000340001 => Some("VK_FORMAT_A4B4G4R4_UNORM_PACK16"),
            1000066000 => Some("VK_FORMAT_ASTC_4x4_SFLOAT_BLOCK"),
            1000066001 => Some("VK_FORMAT_ASTC_5x4_SFLOAT_BLOCK"),
            1000066002 => Some("VK_FORMAT_ASTC_5x5_SFLOAT_BLOCK"),
            1000066003 => Some("VK_FORMAT_ASTC_6x5_SFLOAT_BLOCK"),
            1000066004 => Some("VK_FORMAT_ASTC_6x6_SFLOAT_BLOCK"),
            1000066005 => Some("VK_FORMAT_ASTC_8x5_SFLOAT_BLOCK"),
            1000066006 => Some("VK_FORMAT_ASTC_8x6_SFLOAT_BLOCK"),
            1000066007 => Some("VK_FORMAT_ASTC_8x8_SFLOAT_BLOCK"),
            1000066008 => Some("VK_FORMAT_ASTC_10x5_SFLOAT_BLOCK"),
            1000066009 => Some("VK_FORMAT_ASTC_10x6_SFLOAT_BLOCK"),
            1000066010 => Some("VK_FORMAT_ASTC_10x8_SFLOAT_BLOCK"),
            1000066011 => Some("VK_FORMAT_ASTC_10x10_SFLOAT_BLOCK"),
            1000066012 => Some("VK_FORMAT_ASTC_12x10_SFLOAT_BLOCK"),
            1000066013 => Some("VK_FORMAT_ASTC_12x12_SFLOAT_BLOCK"),
            1000470000 => Some("VK_FORMAT_A1B5G5R5_UNORM_PACK16"),
            1000470001 => Some("VK_FORMAT_A8_UNORM"),
            _ => None,
        }
    }
}
vk_enum!(VkFrontFace);
impl VkFrontFace {
    pub const COUNTER_CLOCKWISE: Self = Self(0);
    pub const CLOCKWISE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_FRONT_FACE_COUNTER_CLOCKWISE"),
            1 => Some("VK_FRONT_FACE_CLOCKWISE"),
            _ => None,
        }
    }
}
vk_enum!(VkImageLayout);
impl VkImageLayout {
    pub const UNDEFINED: Self = Self(0);
    pub const GENERAL: Self = Self(1);
    pub const COLOR_ATTACHMENT_OPTIMAL: Self = Self(2);
    pub const DEPTH_STENCIL_ATTACHMENT_OPTIMAL: Self = Self(3);
    pub const DEPTH_STENCIL_READ_ONLY_OPTIMAL: Self = Self(4);
    pub const SHADER_READ_ONLY_OPTIMAL: Self = Self(5);
    pub const TRANSFER_SRC_OPTIMAL: Self = Self(6);
    pub const TRANSFER_DST_OPTIMAL: Self = Self(7);
    pub const PREINITIALIZED: Self = Self(8);
    pub const DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL: Self = Self(1000117000);
    pub const DEPTH_ATTACHMENT_STENCIL_READ_ONLY_OPTIMAL: Self = Self(1000117001);
    pub const DEPTH_ATTACHMENT_OPTIMAL: Self = Self(1000241000);
    pub const DEPTH_READ_ONLY_OPTIMAL: Self = Self(1000241001);
    pub const STENCIL_ATTACHMENT_OPTIMAL: Self = Self(1000241002);
    pub const STENCIL_READ_ONLY_OPTIMAL: Self = Self(1000241003);
    pub const READ_ONLY_OPTIMAL: Self = Self(1000314000);
    pub const ATTACHMENT_OPTIMAL: Self = Self(1000314001);
    pub const RENDERING_LOCAL_READ: Self = Self(1000232000);
    pub const PRESENT_SRC_KHR: Self = Self(1000001002);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_IMAGE_LAYOUT_UNDEFINED"),
            1 => Some("VK_IMAGE_LAYOUT_GENERAL"),
            2 => Some("VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL"),
            3 => Some("VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL"),
            4 => Some("VK_IMAGE_LAYOUT_DEPTH_STENCIL_READ_ONLY_OPTIMAL"),
            5 => Some("VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL"),
            6 => Some("VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL"),
            7 => Some("VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL"),
            8 => Some("VK_IMAGE_LAYOUT_PREINITIALIZED"),
            1000117000 => Some("VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL"),
            1000117001 => Some("VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_STENCIL_READ_ONLY_OPTIMAL"),
            1000241000 => Some("VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL"),
            1000241001 => Some("VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_OPTIMAL"),
            1000241002 => Some("VK_IMAGE_LAYOUT_STENCIL_ATTACHMENT_OPTIMAL"),
            1000241003 => Some("VK_IMAGE_LAYOUT_STENCIL_READ_ONLY_OPTIMAL"),
            1000314000 => Some("VK_IMAGE_LAYOUT_READ_ONLY_OPTIMAL"),
            1000314001 => Some("VK_IMAGE_LAYOUT_ATTACHMENT_OPTIMAL"),
            1000232000 => Some("VK_IMAGE_LAYOUT_RENDERING_LOCAL_READ"),
            1000001002 => Some("VK_IMAGE_LAYOUT_PRESENT_SRC_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkImageTiling);
impl VkImageTiling {
    pub const OPTIMAL: Self = Self(0);
    pub const LINEAR: Self = Self(1);
    pub const DRM_FORMAT_MODIFIER_EXT: Self = Self(1000158000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_IMAGE_TILING_OPTIMAL"),
            1 => Some("VK_IMAGE_TILING_LINEAR"),
            1000158000 => Some("VK_IMAGE_TILING_DRM_FORMAT_MODIFIER_EXT"),
            _ => None,
        }
    }
}
vk_enum!(VkImageType);
impl VkImageType {
    pub const TYPE_1D: Self = Self(0);
    pub const TYPE_2D: Self = Self(1);
    pub const TYPE_3D: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_IMAGE_TYPE_1D"),
            1 => Some("VK_IMAGE_TYPE_2D"),
            2 => Some("VK_IMAGE_TYPE_3D"),
            _ => None,
        }
    }
}
vk_enum!(VkImageViewType);
impl VkImageViewType {
    pub const TYPE_1D: Self = Self(0);
    pub const TYPE_2D: Self = Self(1);
    pub const TYPE_3D: Self = Self(2);
    pub const CUBE: Self = Self(3);
    pub const TYPE_1D_ARRAY: Self = Self(4);
    pub const TYPE_2D_ARRAY: Self = Self(5);
    pub const CUBE_ARRAY: Self = Self(6);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_IMAGE_VIEW_TYPE_1D"),
            1 => Some("VK_IMAGE_VIEW_TYPE_2D"),
            2 => Some("VK_IMAGE_VIEW_TYPE_3D"),
            3 => Some("VK_IMAGE_VIEW_TYPE_CUBE"),
            4 => Some("VK_IMAGE_VIEW_TYPE_1D_ARRAY"),
            5 => Some("VK_IMAGE_VIEW_TYPE_2D_ARRAY"),
            6 => Some("VK_IMAGE_VIEW_TYPE_CUBE_ARRAY"),
            _ => None,
        }
    }
}
vk_enum!(VkSharingMode);
impl VkSharingMode {
    pub const EXCLUSIVE: Self = Self(0);
    pub const CONCURRENT: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SHARING_MODE_EXCLUSIVE"),
            1 => Some("VK_SHARING_MODE_CONCURRENT"),
            _ => None,
        }
    }
}
vk_enum!(VkIndexType);
impl VkIndexType {
    pub const UINT16: Self = Self(0);
    pub const UINT32: Self = Self(1);
    pub const UINT8: Self = Self(1000265000);
    pub const NONE_KHR: Self = Self(1000165000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_INDEX_TYPE_UINT16"),
            1 => Some("VK_INDEX_TYPE_UINT32"),
            1000265000 => Some("VK_INDEX_TYPE_UINT8"),
            1000165000 => Some("VK_INDEX_TYPE_NONE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkLogicOp);
impl VkLogicOp {
    pub const CLEAR: Self = Self(0);
    pub const AND: Self = Self(1);
    pub const AND_REVERSE: Self = Self(2);
    pub const COPY: Self = Self(3);
    pub const AND_INVERTED: Self = Self(4);
    pub const NO_OP: Self = Self(5);
    pub const XOR: Self = Self(6);
    pub const OR: Self = Self(7);
    pub const NOR: Self = Self(8);
    pub const EQUIVALENT: Self = Self(9);
    pub const INVERT: Self = Self(10);
    pub const OR_REVERSE: Self = Self(11);
    pub const COPY_INVERTED: Self = Self(12);
    pub const OR_INVERTED: Self = Self(13);
    pub const NAND: Self = Self(14);
    pub const SET: Self = Self(15);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_LOGIC_OP_CLEAR"),
            1 => Some("VK_LOGIC_OP_AND"),
            2 => Some("VK_LOGIC_OP_AND_REVERSE"),
            3 => Some("VK_LOGIC_OP_COPY"),
            4 => Some("VK_LOGIC_OP_AND_INVERTED"),
            5 => Some("VK_LOGIC_OP_NO_OP"),
            6 => Some("VK_LOGIC_OP_XOR"),
            7 => Some("VK_LOGIC_OP_OR"),
            8 => Some("VK_LOGIC_OP_NOR"),
            9 => Some("VK_LOGIC_OP_EQUIVALENT"),
            10 => Some("VK_LOGIC_OP_INVERT"),
            11 => Some("VK_LOGIC_OP_OR_REVERSE"),
            12 => Some("VK_LOGIC_OP_COPY_INVERTED"),
            13 => Some("VK_LOGIC_OP_OR_INVERTED"),
            14 => Some("VK_LOGIC_OP_NAND"),
            15 => Some("VK_LOGIC_OP_SET"),
            _ => None,
        }
    }
}
vk_enum!(VkPhysicalDeviceType);
impl VkPhysicalDeviceType {
    pub const OTHER: Self = Self(0);
    pub const INTEGRATED_GPU: Self = Self(1);
    pub const DISCRETE_GPU: Self = Self(2);
    pub const VIRTUAL_GPU: Self = Self(3);
    pub const CPU: Self = Self(4);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_PHYSICAL_DEVICE_TYPE_OTHER"),
            1 => Some("VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU"),
            2 => Some("VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU"),
            3 => Some("VK_PHYSICAL_DEVICE_TYPE_VIRTUAL_GPU"),
            4 => Some("VK_PHYSICAL_DEVICE_TYPE_CPU"),
            _ => None,
        }
    }
}
vk_enum!(VkPipelineBindPoint);
impl VkPipelineBindPoint {
    pub const GRAPHICS: Self = Self(0);
    pub const COMPUTE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_PIPELINE_BIND_POINT_GRAPHICS"),
            1 => Some("VK_PIPELINE_BIND_POINT_COMPUTE"),
            _ => None,
        }
    }
}
vk_enum!(VkPrimitiveTopology);
impl VkPrimitiveTopology {
    pub const POINT_LIST: Self = Self(0);
    pub const LINE_LIST: Self = Self(1);
    pub const LINE_STRIP: Self = Self(2);
    pub const TRIANGLE_LIST: Self = Self(3);
    pub const TRIANGLE_STRIP: Self = Self(4);
    pub const TRIANGLE_FAN: Self = Self(5);
    pub const LINE_LIST_WITH_ADJACENCY: Self = Self(6);
    pub const LINE_STRIP_WITH_ADJACENCY: Self = Self(7);
    pub const TRIANGLE_LIST_WITH_ADJACENCY: Self = Self(8);
    pub const TRIANGLE_STRIP_WITH_ADJACENCY: Self = Self(9);
    pub const PATCH_LIST: Self = Self(10);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_PRIMITIVE_TOPOLOGY_POINT_LIST"),
            1 => Some("VK_PRIMITIVE_TOPOLOGY_LINE_LIST"),
            2 => Some("VK_PRIMITIVE_TOPOLOGY_LINE_STRIP"),
            3 => Some("VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST"),
            4 => Some("VK_PRIMITIVE_TOPOLOGY_TRIANGLE_STRIP"),
            5 => Some("VK_PRIMITIVE_TOPOLOGY_TRIANGLE_FAN"),
            6 => Some("VK_PRIMITIVE_TOPOLOGY_LINE_LIST_WITH_ADJACENCY"),
            7 => Some("VK_PRIMITIVE_TOPOLOGY_LINE_STRIP_WITH_ADJACENCY"),
            8 => Some("VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST_WITH_ADJACENCY"),
            9 => Some("VK_PRIMITIVE_TOPOLOGY_TRIANGLE_STRIP_WITH_ADJACENCY"),
            10 => Some("VK_PRIMITIVE_TOPOLOGY_PATCH_LIST"),
            _ => None,
        }
    }
}
vk_enum!(VkQueryType);
impl VkQueryType {
    pub const OCCLUSION: Self = Self(0);
    pub const PIPELINE_STATISTICS: Self = Self(1);
    pub const TIMESTAMP: Self = Self(2);
    pub const MESH_PRIMITIVES_GENERATED_EXT: Self = Self(1000328000);
    pub const ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR: Self = Self(1000150000);
    pub const ACCELERATION_STRUCTURE_SERIALIZATION_SIZE_KHR: Self = Self(1000150001);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_QUERY_TYPE_OCCLUSION"),
            1 => Some("VK_QUERY_TYPE_PIPELINE_STATISTICS"),
            2 => Some("VK_QUERY_TYPE_TIMESTAMP"),
            1000328000 => Some("VK_QUERY_TYPE_MESH_PRIMITIVES_GENERATED_EXT"),
            1000150000 => Some("VK_QUERY_TYPE_ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR"),
            1000150001 => Some("VK_QUERY_TYPE_ACCELERATION_STRUCTURE_SERIALIZATION_SIZE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkSubpassContents);
impl VkSubpassContents {
    pub const INLINE: Self = Self(0);
    pub const SECONDARY_COMMAND_BUFFERS: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SUBPASS_CONTENTS_INLINE"),
            1 => Some("VK_SUBPASS_CONTENTS_SECONDARY_COMMAND_BUFFERS"),
            _ => None,
        }
    }
}
vk_enum!(VkResult);
impl VkResult {
    pub const SUCCESS: Self = Self(0);
    pub const NOT_READY: Self = Self(1);
    pub const TIMEOUT: Self = Self(2);
    pub const EVENT_SET: Self = Self(3);
    pub const EVENT_RESET: Self = Self(4);
    pub const INCOMPLETE: Self = Self(5);
    pub const ERROR_OUT_OF_HOST_MEMORY: Self = Self(-1);
    pub const ERROR_OUT_OF_DEVICE_MEMORY: Self = Self(-2);
    pub const ERROR_INITIALIZATION_FAILED: Self = Self(-3);
    pub const ERROR_DEVICE_LOST: Self = Self(-4);
    pub const ERROR_MEMORY_MAP_FAILED: Self = Self(-5);
    pub const ERROR_LAYER_NOT_PRESENT: Self = Self(-6);
    pub const ERROR_EXTENSION_NOT_PRESENT: Self = Self(-7);
    pub const ERROR_FEATURE_NOT_PRESENT: Self = Self(-8);
    pub const ERROR_INCOMPATIBLE_DRIVER: Self = Self(-9);
    pub const ERROR_TOO_MANY_OBJECTS: Self = Self(-10);
    pub const ERROR_FORMAT_NOT_SUPPORTED: Self = Self(-11);
    pub const ERROR_FRAGMENTED_POOL: Self = Self(-12);
    pub const ERROR_UNKNOWN: Self = Self(-13);
    pub const ERROR_VALIDATION_FAILED: Self = Self(-1000011001);
    pub const ERROR_OUT_OF_POOL_MEMORY: Self = Self(-1000069000);
    pub const ERROR_INVALID_EXTERNAL_HANDLE: Self = Self(-1000072003);
    pub const ERROR_INVALID_OPAQUE_CAPTURE_ADDRESS: Self = Self(-1000257000);
    pub const ERROR_FRAGMENTATION: Self = Self(-1000161000);
    pub const PIPELINE_COMPILE_REQUIRED: Self = Self(1000297000);
    pub const ERROR_NOT_PERMITTED: Self = Self(-1000174001);
    pub const ERROR_SURFACE_LOST_KHR: Self = Self(-1000000000);
    pub const ERROR_NATIVE_WINDOW_IN_USE_KHR: Self = Self(-1000000001);
    pub const SUBOPTIMAL_KHR: Self = Self(1000001003);
    pub const ERROR_OUT_OF_DATE_KHR: Self = Self(-1000001004);
    pub const ERROR_PRESENT_TIMING_QUEUE_FULL_EXT: Self = Self(-1000208000);
    pub const PIPELINE_BINARY_MISSING_KHR: Self = Self(1000483000);
    pub const ERROR_NOT_ENOUGH_SPACE_KHR: Self = Self(-1000483000);
    pub const ERROR_INVALID_DRM_FORMAT_MODIFIER_PLANE_LAYOUT_EXT: Self = Self(-1000158000);
    pub const THREAD_IDLE_KHR: Self = Self(1000268000);
    pub const THREAD_DONE_KHR: Self = Self(1000268001);
    pub const OPERATION_DEFERRED_KHR: Self = Self(1000268002);
    pub const OPERATION_NOT_DEFERRED_KHR: Self = Self(1000268003);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SUCCESS"),
            1 => Some("VK_NOT_READY"),
            2 => Some("VK_TIMEOUT"),
            3 => Some("VK_EVENT_SET"),
            4 => Some("VK_EVENT_RESET"),
            5 => Some("VK_INCOMPLETE"),
            -1 => Some("VK_ERROR_OUT_OF_HOST_MEMORY"),
            -2 => Some("VK_ERROR_OUT_OF_DEVICE_MEMORY"),
            -3 => Some("VK_ERROR_INITIALIZATION_FAILED"),
            -4 => Some("VK_ERROR_DEVICE_LOST"),
            -5 => Some("VK_ERROR_MEMORY_MAP_FAILED"),
            -6 => Some("VK_ERROR_LAYER_NOT_PRESENT"),
            -7 => Some("VK_ERROR_EXTENSION_NOT_PRESENT"),
            -8 => Some("VK_ERROR_FEATURE_NOT_PRESENT"),
            -9 => Some("VK_ERROR_INCOMPATIBLE_DRIVER"),
            -10 => Some("VK_ERROR_TOO_MANY_OBJECTS"),
            -11 => Some("VK_ERROR_FORMAT_NOT_SUPPORTED"),
            -12 => Some("VK_ERROR_FRAGMENTED_POOL"),
            -13 => Some("VK_ERROR_UNKNOWN"),
            -1000011001 => Some("VK_ERROR_VALIDATION_FAILED"),
            -1000069000 => Some("VK_ERROR_OUT_OF_POOL_MEMORY"),
            -1000072003 => Some("VK_ERROR_INVALID_EXTERNAL_HANDLE"),
            -1000257000 => Some("VK_ERROR_INVALID_OPAQUE_CAPTURE_ADDRESS"),
            -1000161000 => Some("VK_ERROR_FRAGMENTATION"),
            1000297000 => Some("VK_PIPELINE_COMPILE_REQUIRED"),
            -1000174001 => Some("VK_ERROR_NOT_PERMITTED"),
            -1000000000 => Some("VK_ERROR_SURFACE_LOST_KHR"),
            -1000000001 => Some("VK_ERROR_NATIVE_WINDOW_IN_USE_KHR"),
            1000001003 => Some("VK_SUBOPTIMAL_KHR"),
            -1000001004 => Some("VK_ERROR_OUT_OF_DATE_KHR"),
            -1000208000 => Some("VK_ERROR_PRESENT_TIMING_QUEUE_FULL_EXT"),
            1000483000 => Some("VK_PIPELINE_BINARY_MISSING_KHR"),
            -1000483000 => Some("VK_ERROR_NOT_ENOUGH_SPACE_KHR"),
            -1000158000 => Some("VK_ERROR_INVALID_DRM_FORMAT_MODIFIER_PLANE_LAYOUT_EXT"),
            1000268000 => Some("VK_THREAD_IDLE_KHR"),
            1000268001 => Some("VK_THREAD_DONE_KHR"),
            1000268002 => Some("VK_OPERATION_DEFERRED_KHR"),
            1000268003 => Some("VK_OPERATION_NOT_DEFERRED_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkStencilOp);
impl VkStencilOp {
    pub const KEEP: Self = Self(0);
    pub const ZERO: Self = Self(1);
    pub const REPLACE: Self = Self(2);
    pub const INCREMENT_AND_CLAMP: Self = Self(3);
    pub const DECREMENT_AND_CLAMP: Self = Self(4);
    pub const INVERT: Self = Self(5);
    pub const INCREMENT_AND_WRAP: Self = Self(6);
    pub const DECREMENT_AND_WRAP: Self = Self(7);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_STENCIL_OP_KEEP"),
            1 => Some("VK_STENCIL_OP_ZERO"),
            2 => Some("VK_STENCIL_OP_REPLACE"),
            3 => Some("VK_STENCIL_OP_INCREMENT_AND_CLAMP"),
            4 => Some("VK_STENCIL_OP_DECREMENT_AND_CLAMP"),
            5 => Some("VK_STENCIL_OP_INVERT"),
            6 => Some("VK_STENCIL_OP_INCREMENT_AND_WRAP"),
            7 => Some("VK_STENCIL_OP_DECREMENT_AND_WRAP"),
            _ => None,
        }
    }
}
vk_enum!(VkStructureType);
impl VkStructureType {
    pub const APPLICATION_INFO: Self = Self(0);
    pub const INSTANCE_CREATE_INFO: Self = Self(1);
    pub const DEVICE_QUEUE_CREATE_INFO: Self = Self(2);
    pub const DEVICE_CREATE_INFO: Self = Self(3);
    pub const SUBMIT_INFO: Self = Self(4);
    pub const MEMORY_ALLOCATE_INFO: Self = Self(5);
    pub const MAPPED_MEMORY_RANGE: Self = Self(6);
    pub const BIND_SPARSE_INFO: Self = Self(7);
    pub const FENCE_CREATE_INFO: Self = Self(8);
    pub const SEMAPHORE_CREATE_INFO: Self = Self(9);
    pub const EVENT_CREATE_INFO: Self = Self(10);
    pub const QUERY_POOL_CREATE_INFO: Self = Self(11);
    pub const BUFFER_CREATE_INFO: Self = Self(12);
    pub const BUFFER_VIEW_CREATE_INFO: Self = Self(13);
    pub const IMAGE_CREATE_INFO: Self = Self(14);
    pub const IMAGE_VIEW_CREATE_INFO: Self = Self(15);
    pub const SHADER_MODULE_CREATE_INFO: Self = Self(16);
    pub const PIPELINE_CACHE_CREATE_INFO: Self = Self(17);
    pub const PIPELINE_SHADER_STAGE_CREATE_INFO: Self = Self(18);
    pub const PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO: Self = Self(19);
    pub const PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO: Self = Self(20);
    pub const PIPELINE_TESSELLATION_STATE_CREATE_INFO: Self = Self(21);
    pub const PIPELINE_VIEWPORT_STATE_CREATE_INFO: Self = Self(22);
    pub const PIPELINE_RASTERIZATION_STATE_CREATE_INFO: Self = Self(23);
    pub const PIPELINE_MULTISAMPLE_STATE_CREATE_INFO: Self = Self(24);
    pub const PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO: Self = Self(25);
    pub const PIPELINE_COLOR_BLEND_STATE_CREATE_INFO: Self = Self(26);
    pub const PIPELINE_DYNAMIC_STATE_CREATE_INFO: Self = Self(27);
    pub const GRAPHICS_PIPELINE_CREATE_INFO: Self = Self(28);
    pub const COMPUTE_PIPELINE_CREATE_INFO: Self = Self(29);
    pub const PIPELINE_LAYOUT_CREATE_INFO: Self = Self(30);
    pub const SAMPLER_CREATE_INFO: Self = Self(31);
    pub const DESCRIPTOR_SET_LAYOUT_CREATE_INFO: Self = Self(32);
    pub const DESCRIPTOR_POOL_CREATE_INFO: Self = Self(33);
    pub const DESCRIPTOR_SET_ALLOCATE_INFO: Self = Self(34);
    pub const WRITE_DESCRIPTOR_SET: Self = Self(35);
    pub const COPY_DESCRIPTOR_SET: Self = Self(36);
    pub const FRAMEBUFFER_CREATE_INFO: Self = Self(37);
    pub const RENDER_PASS_CREATE_INFO: Self = Self(38);
    pub const COMMAND_POOL_CREATE_INFO: Self = Self(39);
    pub const COMMAND_BUFFER_ALLOCATE_INFO: Self = Self(40);
    pub const COMMAND_BUFFER_INHERITANCE_INFO: Self = Self(41);
    pub const COMMAND_BUFFER_BEGIN_INFO: Self = Self(42);
    pub const RENDER_PASS_BEGIN_INFO: Self = Self(43);
    pub const BUFFER_MEMORY_BARRIER: Self = Self(44);
    pub const IMAGE_MEMORY_BARRIER: Self = Self(45);
    pub const MEMORY_BARRIER: Self = Self(46);
    pub const LOADER_INSTANCE_CREATE_INFO: Self = Self(47);
    pub const LOADER_DEVICE_CREATE_INFO: Self = Self(48);
    pub const BIND_BUFFER_MEMORY_INFO: Self = Self(1000157000);
    pub const BIND_IMAGE_MEMORY_INFO: Self = Self(1000157001);
    pub const MEMORY_DEDICATED_REQUIREMENTS: Self = Self(1000127000);
    pub const MEMORY_DEDICATED_ALLOCATE_INFO: Self = Self(1000127001);
    pub const MEMORY_ALLOCATE_FLAGS_INFO: Self = Self(1000060000);
    pub const DEVICE_GROUP_COMMAND_BUFFER_BEGIN_INFO: Self = Self(1000060004);
    pub const DEVICE_GROUP_SUBMIT_INFO: Self = Self(1000060005);
    pub const DEVICE_GROUP_BIND_SPARSE_INFO: Self = Self(1000060006);
    pub const BIND_BUFFER_MEMORY_DEVICE_GROUP_INFO: Self = Self(1000060013);
    pub const BIND_IMAGE_MEMORY_DEVICE_GROUP_INFO: Self = Self(1000060014);
    pub const PHYSICAL_DEVICE_GROUP_PROPERTIES: Self = Self(1000070000);
    pub const DEVICE_GROUP_DEVICE_CREATE_INFO: Self = Self(1000070001);
    pub const BUFFER_MEMORY_REQUIREMENTS_INFO_2: Self = Self(1000146000);
    pub const IMAGE_MEMORY_REQUIREMENTS_INFO_2: Self = Self(1000146001);
    pub const IMAGE_SPARSE_MEMORY_REQUIREMENTS_INFO_2: Self = Self(1000146002);
    pub const MEMORY_REQUIREMENTS_2: Self = Self(1000146003);
    pub const SPARSE_IMAGE_MEMORY_REQUIREMENTS_2: Self = Self(1000146004);
    pub const PHYSICAL_DEVICE_FEATURES_2: Self = Self(1000059000);
    pub const PHYSICAL_DEVICE_PROPERTIES_2: Self = Self(1000059001);
    pub const FORMAT_PROPERTIES_2: Self = Self(1000059002);
    pub const IMAGE_FORMAT_PROPERTIES_2: Self = Self(1000059003);
    pub const PHYSICAL_DEVICE_IMAGE_FORMAT_INFO_2: Self = Self(1000059004);
    pub const QUEUE_FAMILY_PROPERTIES_2: Self = Self(1000059005);
    pub const PHYSICAL_DEVICE_MEMORY_PROPERTIES_2: Self = Self(1000059006);
    pub const SPARSE_IMAGE_FORMAT_PROPERTIES_2: Self = Self(1000059007);
    pub const PHYSICAL_DEVICE_SPARSE_IMAGE_FORMAT_INFO_2: Self = Self(1000059008);
    pub const IMAGE_VIEW_USAGE_CREATE_INFO: Self = Self(1000117002);
    pub const PROTECTED_SUBMIT_INFO: Self = Self(1000145000);
    pub const PHYSICAL_DEVICE_PROTECTED_MEMORY_FEATURES: Self = Self(1000145001);
    pub const PHYSICAL_DEVICE_PROTECTED_MEMORY_PROPERTIES: Self = Self(1000145002);
    pub const DEVICE_QUEUE_INFO_2: Self = Self(1000145003);
    pub const PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO: Self = Self(1000071000);
    pub const EXTERNAL_IMAGE_FORMAT_PROPERTIES: Self = Self(1000071001);
    pub const PHYSICAL_DEVICE_EXTERNAL_BUFFER_INFO: Self = Self(1000071002);
    pub const EXTERNAL_BUFFER_PROPERTIES: Self = Self(1000071003);
    pub const PHYSICAL_DEVICE_ID_PROPERTIES: Self = Self(1000071004);
    pub const EXTERNAL_MEMORY_BUFFER_CREATE_INFO: Self = Self(1000072000);
    pub const EXTERNAL_MEMORY_IMAGE_CREATE_INFO: Self = Self(1000072001);
    pub const EXPORT_MEMORY_ALLOCATE_INFO: Self = Self(1000072002);
    pub const PHYSICAL_DEVICE_EXTERNAL_FENCE_INFO: Self = Self(1000112000);
    pub const EXTERNAL_FENCE_PROPERTIES: Self = Self(1000112001);
    pub const EXPORT_FENCE_CREATE_INFO: Self = Self(1000113000);
    pub const EXPORT_SEMAPHORE_CREATE_INFO: Self = Self(1000077000);
    pub const PHYSICAL_DEVICE_EXTERNAL_SEMAPHORE_INFO: Self = Self(1000076000);
    pub const EXTERNAL_SEMAPHORE_PROPERTIES: Self = Self(1000076001);
    pub const PHYSICAL_DEVICE_SUBGROUP_PROPERTIES: Self = Self(1000094000);
    pub const PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES: Self = Self(1000083000);
    pub const PHYSICAL_DEVICE_VARIABLE_POINTERS_FEATURES: Self = Self(1000120000);
    pub const PHYSICAL_DEVICE_VARIABLE_POINTER_FEATURES: Self = Self::PHYSICAL_DEVICE_VARIABLE_POINTERS_FEATURES;
    pub const DESCRIPTOR_UPDATE_TEMPLATE_CREATE_INFO: Self = Self(1000085000);
    pub const PHYSICAL_DEVICE_MAINTENANCE_3_PROPERTIES: Self = Self(1000168000);
    pub const DESCRIPTOR_SET_LAYOUT_SUPPORT: Self = Self(1000168001);
    pub const SAMPLER_YCBCR_CONVERSION_CREATE_INFO: Self = Self(1000156000);
    pub const SAMPLER_YCBCR_CONVERSION_INFO: Self = Self(1000156001);
    pub const BIND_IMAGE_PLANE_MEMORY_INFO: Self = Self(1000156002);
    pub const IMAGE_PLANE_MEMORY_REQUIREMENTS_INFO: Self = Self(1000156003);
    pub const PHYSICAL_DEVICE_SAMPLER_YCBCR_CONVERSION_FEATURES: Self = Self(1000156004);
    pub const SAMPLER_YCBCR_CONVERSION_IMAGE_FORMAT_PROPERTIES: Self = Self(1000156005);
    pub const DEVICE_GROUP_RENDER_PASS_BEGIN_INFO: Self = Self(1000060003);
    pub const PHYSICAL_DEVICE_POINT_CLIPPING_PROPERTIES: Self = Self(1000117000);
    pub const RENDER_PASS_INPUT_ATTACHMENT_ASPECT_CREATE_INFO: Self = Self(1000117001);
    pub const PIPELINE_TESSELLATION_DOMAIN_ORIGIN_STATE_CREATE_INFO: Self = Self(1000117003);
    pub const RENDER_PASS_MULTIVIEW_CREATE_INFO: Self = Self(1000053000);
    pub const PHYSICAL_DEVICE_MULTIVIEW_FEATURES: Self = Self(1000053001);
    pub const PHYSICAL_DEVICE_MULTIVIEW_PROPERTIES: Self = Self(1000053002);
    pub const PHYSICAL_DEVICE_SHADER_DRAW_PARAMETERS_FEATURES: Self = Self(1000063000);
    pub const PHYSICAL_DEVICE_SHADER_DRAW_PARAMETER_FEATURES: Self = Self::PHYSICAL_DEVICE_SHADER_DRAW_PARAMETERS_FEATURES;
    pub const PHYSICAL_DEVICE_DRIVER_PROPERTIES: Self = Self(1000196000);
    pub const PHYSICAL_DEVICE_VULKAN_1_1_FEATURES: Self = Self(49);
    pub const PHYSICAL_DEVICE_VULKAN_1_1_PROPERTIES: Self = Self(50);
    pub const PHYSICAL_DEVICE_VULKAN_1_2_FEATURES: Self = Self(51);
    pub const PHYSICAL_DEVICE_VULKAN_1_2_PROPERTIES: Self = Self(52);
    pub const IMAGE_FORMAT_LIST_CREATE_INFO: Self = Self(1000147000);
    pub const PHYSICAL_DEVICE_VULKAN_MEMORY_MODEL_FEATURES: Self = Self(1000211000);
    pub const PHYSICAL_DEVICE_HOST_QUERY_RESET_FEATURES: Self = Self(1000261000);
    pub const PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_FEATURES: Self = Self(1000207000);
    pub const PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_PROPERTIES: Self = Self(1000207001);
    pub const SEMAPHORE_TYPE_CREATE_INFO: Self = Self(1000207002);
    pub const TIMELINE_SEMAPHORE_SUBMIT_INFO: Self = Self(1000207003);
    pub const SEMAPHORE_WAIT_INFO: Self = Self(1000207004);
    pub const SEMAPHORE_SIGNAL_INFO: Self = Self(1000207005);
    pub const PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES: Self = Self(1000257000);
    pub const BUFFER_DEVICE_ADDRESS_INFO: Self = Self(1000244001);
    pub const BUFFER_OPAQUE_CAPTURE_ADDRESS_CREATE_INFO: Self = Self(1000257002);
    pub const MEMORY_OPAQUE_CAPTURE_ADDRESS_ALLOCATE_INFO: Self = Self(1000257003);
    pub const DEVICE_MEMORY_OPAQUE_CAPTURE_ADDRESS_INFO: Self = Self(1000257004);
    pub const PHYSICAL_DEVICE_8BIT_STORAGE_FEATURES: Self = Self(1000177000);
    pub const PHYSICAL_DEVICE_SHADER_ATOMIC_INT64_FEATURES: Self = Self(1000180000);
    pub const PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES: Self = Self(1000082000);
    pub const PHYSICAL_DEVICE_FLOAT_CONTROLS_PROPERTIES: Self = Self(1000197000);
    pub const DESCRIPTOR_SET_LAYOUT_BINDING_FLAGS_CREATE_INFO: Self = Self(1000161000);
    pub const PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_FEATURES: Self = Self(1000161001);
    pub const PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_PROPERTIES: Self = Self(1000161002);
    pub const DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_ALLOCATE_INFO: Self = Self(1000161003);
    pub const DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_LAYOUT_SUPPORT: Self = Self(1000161004);
    pub const PHYSICAL_DEVICE_SCALAR_BLOCK_LAYOUT_FEATURES: Self = Self(1000221000);
    pub const PHYSICAL_DEVICE_SAMPLER_FILTER_MINMAX_PROPERTIES: Self = Self(1000130000);
    pub const SAMPLER_REDUCTION_MODE_CREATE_INFO: Self = Self(1000130001);
    pub const PHYSICAL_DEVICE_UNIFORM_BUFFER_STANDARD_LAYOUT_FEATURES: Self = Self(1000253000);
    pub const PHYSICAL_DEVICE_SHADER_SUBGROUP_EXTENDED_TYPES_FEATURES: Self = Self(1000175000);
    pub const ATTACHMENT_DESCRIPTION_2: Self = Self(1000109000);
    pub const ATTACHMENT_REFERENCE_2: Self = Self(1000109001);
    pub const SUBPASS_DESCRIPTION_2: Self = Self(1000109002);
    pub const SUBPASS_DEPENDENCY_2: Self = Self(1000109003);
    pub const RENDER_PASS_CREATE_INFO_2: Self = Self(1000109004);
    pub const SUBPASS_BEGIN_INFO: Self = Self(1000109005);
    pub const SUBPASS_END_INFO: Self = Self(1000109006);
    pub const PHYSICAL_DEVICE_DEPTH_STENCIL_RESOLVE_PROPERTIES: Self = Self(1000199000);
    pub const SUBPASS_DESCRIPTION_DEPTH_STENCIL_RESOLVE: Self = Self(1000199001);
    pub const IMAGE_STENCIL_USAGE_CREATE_INFO: Self = Self(1000246000);
    pub const PHYSICAL_DEVICE_IMAGELESS_FRAMEBUFFER_FEATURES: Self = Self(1000108000);
    pub const FRAMEBUFFER_ATTACHMENTS_CREATE_INFO: Self = Self(1000108001);
    pub const FRAMEBUFFER_ATTACHMENT_IMAGE_INFO: Self = Self(1000108002);
    pub const RENDER_PASS_ATTACHMENT_BEGIN_INFO: Self = Self(1000108003);
    pub const PHYSICAL_DEVICE_SEPARATE_DEPTH_STENCIL_LAYOUTS_FEATURES: Self = Self(1000241000);
    pub const ATTACHMENT_REFERENCE_STENCIL_LAYOUT: Self = Self(1000241001);
    pub const ATTACHMENT_DESCRIPTION_STENCIL_LAYOUT: Self = Self(1000241002);
    pub const PHYSICAL_DEVICE_VULKAN_1_3_FEATURES: Self = Self(53);
    pub const PHYSICAL_DEVICE_VULKAN_1_3_PROPERTIES: Self = Self(54);
    pub const PHYSICAL_DEVICE_TOOL_PROPERTIES: Self = Self(1000245000);
    pub const PHYSICAL_DEVICE_PRIVATE_DATA_FEATURES: Self = Self(1000295000);
    pub const DEVICE_PRIVATE_DATA_CREATE_INFO: Self = Self(1000295001);
    pub const PRIVATE_DATA_SLOT_CREATE_INFO: Self = Self(1000295002);
    pub const MEMORY_BARRIER_2: Self = Self(1000314000);
    pub const BUFFER_MEMORY_BARRIER_2: Self = Self(1000314001);
    pub const IMAGE_MEMORY_BARRIER_2: Self = Self(1000314002);
    pub const DEPENDENCY_INFO: Self = Self(1000314003);
    pub const SUBMIT_INFO_2: Self = Self(1000314004);
    pub const SEMAPHORE_SUBMIT_INFO: Self = Self(1000314005);
    pub const COMMAND_BUFFER_SUBMIT_INFO: Self = Self(1000314006);
    pub const PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES: Self = Self(1000314007);
    pub const COPY_BUFFER_INFO_2: Self = Self(1000337000);
    pub const COPY_IMAGE_INFO_2: Self = Self(1000337001);
    pub const COPY_BUFFER_TO_IMAGE_INFO_2: Self = Self(1000337002);
    pub const COPY_IMAGE_TO_BUFFER_INFO_2: Self = Self(1000337003);
    pub const BUFFER_COPY_2: Self = Self(1000337006);
    pub const IMAGE_COPY_2: Self = Self(1000337007);
    pub const BUFFER_IMAGE_COPY_2: Self = Self(1000337009);
    pub const PHYSICAL_DEVICE_TEXTURE_COMPRESSION_ASTC_HDR_FEATURES: Self = Self(1000066000);
    pub const FORMAT_PROPERTIES_3: Self = Self(1000360000);
    pub const PHYSICAL_DEVICE_MAINTENANCE_4_FEATURES: Self = Self(1000413000);
    pub const PHYSICAL_DEVICE_MAINTENANCE_4_PROPERTIES: Self = Self(1000413001);
    pub const DEVICE_BUFFER_MEMORY_REQUIREMENTS: Self = Self(1000413002);
    pub const DEVICE_IMAGE_MEMORY_REQUIREMENTS: Self = Self(1000413003);
    pub const PIPELINE_CREATION_FEEDBACK_CREATE_INFO: Self = Self(1000192000);
    pub const PHYSICAL_DEVICE_SHADER_TERMINATE_INVOCATION_FEATURES: Self = Self(1000215000);
    pub const PHYSICAL_DEVICE_SHADER_DEMOTE_TO_HELPER_INVOCATION_FEATURES: Self = Self(1000276000);
    pub const PHYSICAL_DEVICE_PIPELINE_CREATION_CACHE_CONTROL_FEATURES: Self = Self(1000297000);
    pub const PHYSICAL_DEVICE_ZERO_INITIALIZE_WORKGROUP_MEMORY_FEATURES: Self = Self(1000325000);
    pub const PHYSICAL_DEVICE_IMAGE_ROBUSTNESS_FEATURES: Self = Self(1000335000);
    pub const PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_PROPERTIES: Self = Self(1000225000);
    pub const PIPELINE_SHADER_STAGE_REQUIRED_SUBGROUP_SIZE_CREATE_INFO: Self = Self(1000225001);
    pub const PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES: Self = Self(1000225002);
    pub const PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_FEATURES: Self = Self(1000138000);
    pub const PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_PROPERTIES: Self = Self(1000138001);
    pub const WRITE_DESCRIPTOR_SET_INLINE_UNIFORM_BLOCK: Self = Self(1000138002);
    pub const DESCRIPTOR_POOL_INLINE_UNIFORM_BLOCK_CREATE_INFO: Self = Self(1000138003);
    pub const PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_FEATURES: Self = Self(1000280000);
    pub const PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_PROPERTIES: Self = Self(1000280001);
    pub const PHYSICAL_DEVICE_TEXEL_BUFFER_ALIGNMENT_PROPERTIES: Self = Self(1000281001);
    pub const BLIT_IMAGE_INFO_2: Self = Self(1000337004);
    pub const RESOLVE_IMAGE_INFO_2: Self = Self(1000337005);
    pub const IMAGE_BLIT_2: Self = Self(1000337008);
    pub const IMAGE_RESOLVE_2: Self = Self(1000337010);
    pub const RENDERING_INFO: Self = Self(1000044000);
    pub const RENDERING_ATTACHMENT_INFO: Self = Self(1000044001);
    pub const PIPELINE_RENDERING_CREATE_INFO: Self = Self(1000044002);
    pub const PHYSICAL_DEVICE_DYNAMIC_RENDERING_FEATURES: Self = Self(1000044003);
    pub const COMMAND_BUFFER_INHERITANCE_RENDERING_INFO: Self = Self(1000044004);
    pub const PHYSICAL_DEVICE_VULKAN_1_4_FEATURES: Self = Self(55);
    pub const PHYSICAL_DEVICE_VULKAN_1_4_PROPERTIES: Self = Self(56);
    pub const DEVICE_QUEUE_GLOBAL_PRIORITY_CREATE_INFO: Self = Self(1000174000);
    pub const PHYSICAL_DEVICE_GLOBAL_PRIORITY_QUERY_FEATURES: Self = Self(1000388000);
    pub const QUEUE_FAMILY_GLOBAL_PRIORITY_PROPERTIES: Self = Self(1000388001);
    pub const PHYSICAL_DEVICE_INDEX_TYPE_UINT8_FEATURES: Self = Self(1000265000);
    pub const MEMORY_MAP_INFO: Self = Self(1000271000);
    pub const MEMORY_UNMAP_INFO: Self = Self(1000271001);
    pub const PHYSICAL_DEVICE_MAINTENANCE_5_FEATURES: Self = Self(1000470000);
    pub const PHYSICAL_DEVICE_MAINTENANCE_5_PROPERTIES: Self = Self(1000470001);
    pub const DEVICE_IMAGE_SUBRESOURCE_INFO: Self = Self(1000470004);
    pub const SUBRESOURCE_LAYOUT_2: Self = Self(1000338002);
    pub const IMAGE_SUBRESOURCE_2: Self = Self(1000338003);
    pub const BUFFER_USAGE_FLAGS_2_CREATE_INFO: Self = Self(1000470006);
    pub const PHYSICAL_DEVICE_MAINTENANCE_6_FEATURES: Self = Self(1000545000);
    pub const PHYSICAL_DEVICE_MAINTENANCE_6_PROPERTIES: Self = Self(1000545001);
    pub const BIND_MEMORY_STATUS: Self = Self(1000545002);
    pub const PHYSICAL_DEVICE_HOST_IMAGE_COPY_FEATURES: Self = Self(1000270000);
    pub const PHYSICAL_DEVICE_HOST_IMAGE_COPY_PROPERTIES: Self = Self(1000270001);
    pub const MEMORY_TO_IMAGE_COPY: Self = Self(1000270002);
    pub const IMAGE_TO_MEMORY_COPY: Self = Self(1000270003);
    pub const COPY_IMAGE_TO_MEMORY_INFO: Self = Self(1000270004);
    pub const COPY_MEMORY_TO_IMAGE_INFO: Self = Self(1000270005);
    pub const HOST_IMAGE_LAYOUT_TRANSITION_INFO: Self = Self(1000270006);
    pub const COPY_IMAGE_TO_IMAGE_INFO: Self = Self(1000270007);
    pub const SUBRESOURCE_HOST_MEMCPY_SIZE: Self = Self(1000270008);
    pub const HOST_IMAGE_COPY_DEVICE_PERFORMANCE_QUERY: Self = Self(1000270009);
    pub const PHYSICAL_DEVICE_SHADER_SUBGROUP_ROTATE_FEATURES: Self = Self(1000416000);
    pub const PHYSICAL_DEVICE_SHADER_FLOAT_CONTROLS_2_FEATURES: Self = Self(1000528000);
    pub const PHYSICAL_DEVICE_SHADER_EXPECT_ASSUME_FEATURES: Self = Self(1000544000);
    pub const PIPELINE_CREATE_FLAGS_2_CREATE_INFO: Self = Self(1000470005);
    pub const PHYSICAL_DEVICE_PUSH_DESCRIPTOR_PROPERTIES: Self = Self(1000080000);
    pub const BIND_DESCRIPTOR_SETS_INFO: Self = Self(1000545003);
    pub const PUSH_CONSTANTS_INFO: Self = Self(1000545004);
    pub const PUSH_DESCRIPTOR_SET_INFO: Self = Self(1000545005);
    pub const PUSH_DESCRIPTOR_SET_WITH_TEMPLATE_INFO: Self = Self(1000545006);
    pub const PHYSICAL_DEVICE_PIPELINE_PROTECTED_ACCESS_FEATURES: Self = Self(1000466000);
    pub const PIPELINE_ROBUSTNESS_CREATE_INFO: Self = Self(1000068000);
    pub const PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_FEATURES: Self = Self(1000068001);
    pub const PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_PROPERTIES: Self = Self(1000068002);
    pub const PHYSICAL_DEVICE_LINE_RASTERIZATION_FEATURES: Self = Self(1000259000);
    pub const PIPELINE_RASTERIZATION_LINE_STATE_CREATE_INFO: Self = Self(1000259001);
    pub const PHYSICAL_DEVICE_LINE_RASTERIZATION_PROPERTIES: Self = Self(1000259002);
    pub const PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_PROPERTIES: Self = Self(1000525000);
    pub const PIPELINE_VERTEX_INPUT_DIVISOR_STATE_CREATE_INFO: Self = Self(1000190001);
    pub const PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_FEATURES: Self = Self(1000190002);
    pub const RENDERING_AREA_INFO: Self = Self(1000470003);
    pub const PHYSICAL_DEVICE_DYNAMIC_RENDERING_LOCAL_READ_FEATURES: Self = Self(1000232000);
    pub const RENDERING_ATTACHMENT_LOCATION_INFO: Self = Self(1000232001);
    pub const RENDERING_INPUT_ATTACHMENT_INDEX_INFO: Self = Self(1000232002);
    pub const WAYLAND_SURFACE_CREATE_INFO_KHR: Self = Self(1000006000);
    pub const SWAPCHAIN_CREATE_INFO_KHR: Self = Self(1000001000);
    pub const PRESENT_INFO_KHR: Self = Self(1000001001);
    pub const DEVICE_GROUP_PRESENT_CAPABILITIES_KHR: Self = Self(1000060007);
    pub const IMAGE_SWAPCHAIN_CREATE_INFO_KHR: Self = Self(1000060008);
    pub const BIND_IMAGE_MEMORY_SWAPCHAIN_INFO_KHR: Self = Self(1000060009);
    pub const ACQUIRE_NEXT_IMAGE_INFO_KHR: Self = Self(1000060010);
    pub const DEVICE_GROUP_PRESENT_INFO_KHR: Self = Self(1000060011);
    pub const DEVICE_GROUP_SWAPCHAIN_CREATE_INFO_KHR: Self = Self(1000060012);
    pub const PHYSICAL_DEVICE_SURFACE_INFO_2_KHR: Self = Self(1000119000);
    pub const SURFACE_CAPABILITIES_2_KHR: Self = Self(1000119001);
    pub const SURFACE_FORMAT_2_KHR: Self = Self(1000119002);
    pub const SURFACE_PRESENT_MODE_KHR: Self = Self(1000274000);
    pub const SURFACE_PRESENT_SCALING_CAPABILITIES_KHR: Self = Self(1000274001);
    pub const SURFACE_PRESENT_MODE_COMPATIBILITY_KHR: Self = Self(1000274002);
    pub const SURFACE_PRESENT_MODE_EXT: Self = Self::SURFACE_PRESENT_MODE_KHR;
    pub const SURFACE_PRESENT_SCALING_CAPABILITIES_EXT: Self = Self::SURFACE_PRESENT_SCALING_CAPABILITIES_KHR;
    pub const SURFACE_PRESENT_MODE_COMPATIBILITY_EXT: Self = Self::SURFACE_PRESENT_MODE_COMPATIBILITY_KHR;
    pub const PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_KHR: Self = Self(1000275000);
    pub const SWAPCHAIN_PRESENT_FENCE_INFO_KHR: Self = Self(1000275001);
    pub const SWAPCHAIN_PRESENT_MODES_CREATE_INFO_KHR: Self = Self(1000275002);
    pub const SWAPCHAIN_PRESENT_MODE_INFO_KHR: Self = Self(1000275003);
    pub const SWAPCHAIN_PRESENT_SCALING_CREATE_INFO_KHR: Self = Self(1000275004);
    pub const RELEASE_SWAPCHAIN_IMAGES_INFO_KHR: Self = Self(1000275005);
    pub const PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT: Self = Self::PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_KHR;
    pub const SWAPCHAIN_PRESENT_FENCE_INFO_EXT: Self = Self::SWAPCHAIN_PRESENT_FENCE_INFO_KHR;
    pub const SWAPCHAIN_PRESENT_MODES_CREATE_INFO_EXT: Self = Self::SWAPCHAIN_PRESENT_MODES_CREATE_INFO_KHR;
    pub const SWAPCHAIN_PRESENT_MODE_INFO_EXT: Self = Self::SWAPCHAIN_PRESENT_MODE_INFO_KHR;
    pub const SWAPCHAIN_PRESENT_SCALING_CREATE_INFO_EXT: Self = Self::SWAPCHAIN_PRESENT_SCALING_CREATE_INFO_KHR;
    pub const RELEASE_SWAPCHAIN_IMAGES_INFO_EXT: Self = Self::RELEASE_SWAPCHAIN_IMAGES_INFO_KHR;
    pub const HDR_METADATA_EXT: Self = Self(1000105000);
    pub const PRESENT_ID_KHR: Self = Self(1000294000);
    pub const PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR: Self = Self(1000294001);
    pub const PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR: Self = Self(1000248000);
    pub const SURFACE_CAPABILITIES_PRESENT_ID_2_KHR: Self = Self(1000479000);
    pub const PRESENT_ID_2_KHR: Self = Self(1000479001);
    pub const PHYSICAL_DEVICE_PRESENT_ID_2_FEATURES_KHR: Self = Self(1000479002);
    pub const SURFACE_CAPABILITIES_PRESENT_WAIT_2_KHR: Self = Self(1000480000);
    pub const PHYSICAL_DEVICE_PRESENT_WAIT_2_FEATURES_KHR: Self = Self(1000480001);
    pub const PRESENT_WAIT_2_INFO_KHR: Self = Self(1000480002);
    pub const PHYSICAL_DEVICE_PRESENT_TIMING_FEATURES_EXT: Self = Self(1000208000);
    pub const SWAPCHAIN_TIMING_PROPERTIES_EXT: Self = Self(1000208001);
    pub const SWAPCHAIN_TIME_DOMAIN_PROPERTIES_EXT: Self = Self(1000208002);
    pub const PRESENT_TIMINGS_INFO_EXT: Self = Self(1000208003);
    pub const PRESENT_TIMING_INFO_EXT: Self = Self(1000208004);
    pub const PAST_PRESENTATION_TIMING_INFO_EXT: Self = Self(1000208005);
    pub const PAST_PRESENTATION_TIMING_PROPERTIES_EXT: Self = Self(1000208006);
    pub const PAST_PRESENTATION_TIMING_EXT: Self = Self(1000208007);
    pub const PRESENT_TIMING_SURFACE_CAPABILITIES_EXT: Self = Self(1000208008);
    pub const SWAPCHAIN_CALIBRATED_TIMESTAMP_INFO_EXT: Self = Self(1000208009);
    pub const CALIBRATED_TIMESTAMP_INFO_KHR: Self = Self(1000184000);
    pub const CALIBRATED_TIMESTAMP_INFO_EXT: Self = Self::CALIBRATED_TIMESTAMP_INFO_KHR;
    pub const PHYSICAL_DEVICE_ANTI_LAG_FEATURES_AMD: Self = Self(1000476000);
    pub const ANTI_LAG_DATA_AMD: Self = Self(1000476001);
    pub const ANTI_LAG_PRESENTATION_INFO_AMD: Self = Self(1000476002);
    pub const TEXEL_BUFFER_DESCRIPTOR_INFO_EXT: Self = Self(1000135000);
    pub const IMAGE_DESCRIPTOR_INFO_EXT: Self = Self(1000135001);
    pub const RESOURCE_DESCRIPTOR_INFO_EXT: Self = Self(1000135002);
    pub const BIND_HEAP_INFO_EXT: Self = Self(1000135003);
    pub const PUSH_DATA_INFO_EXT: Self = Self(1000135004);
    pub const DESCRIPTOR_SET_AND_BINDING_MAPPING_EXT: Self = Self(1000135005);
    pub const SHADER_DESCRIPTOR_SET_AND_BINDING_MAPPING_INFO_EXT: Self = Self(1000135006);
    pub const OPAQUE_CAPTURE_DATA_CREATE_INFO_EXT: Self = Self(1000135007);
    pub const PHYSICAL_DEVICE_DESCRIPTOR_HEAP_PROPERTIES_EXT: Self = Self(1000135008);
    pub const PHYSICAL_DEVICE_DESCRIPTOR_HEAP_FEATURES_EXT: Self = Self(1000135009);
    pub const COMMAND_BUFFER_INHERITANCE_DESCRIPTOR_HEAP_INFO_EXT: Self = Self(1000135010);
    pub const PHYSICAL_DEVICE_UNIFIED_IMAGE_LAYOUTS_FEATURES_KHR: Self = Self(1000527000);
    pub const PHYSICAL_DEVICE_PIPELINE_BINARY_FEATURES_KHR: Self = Self(1000483000);
    pub const PIPELINE_BINARY_CREATE_INFO_KHR: Self = Self(1000483001);
    pub const PIPELINE_BINARY_INFO_KHR: Self = Self(1000483002);
    pub const PIPELINE_BINARY_KEY_KHR: Self = Self(1000483003);
    pub const PHYSICAL_DEVICE_PIPELINE_BINARY_PROPERTIES_KHR: Self = Self(1000483004);
    pub const RELEASE_CAPTURED_PIPELINE_DATA_INFO_KHR: Self = Self(1000483005);
    pub const PIPELINE_BINARY_DATA_INFO_KHR: Self = Self(1000483006);
    pub const PIPELINE_CREATE_INFO_KHR: Self = Self(1000483007);
    pub const DEVICE_PIPELINE_BINARY_INTERNAL_CACHE_CONTROL_KHR: Self = Self(1000483008);
    pub const PIPELINE_BINARY_HANDLES_INFO_KHR: Self = Self(1000483009);
    pub const PHYSICAL_DEVICE_DRM_PROPERTIES_EXT: Self = Self(1000353000);
    pub const DEBUG_UTILS_OBJECT_NAME_INFO_EXT: Self = Self(1000128000);
    pub const DEBUG_UTILS_OBJECT_TAG_INFO_EXT: Self = Self(1000128001);
    pub const DEBUG_UTILS_LABEL_EXT: Self = Self(1000128002);
    pub const DEBUG_UTILS_MESSENGER_CALLBACK_DATA_EXT: Self = Self(1000128003);
    pub const DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT: Self = Self(1000128004);
    pub const IMPORT_MEMORY_FD_INFO_KHR: Self = Self(1000074000);
    pub const MEMORY_FD_PROPERTIES_KHR: Self = Self(1000074001);
    pub const MEMORY_GET_FD_INFO_KHR: Self = Self(1000074002);
    pub const DRM_FORMAT_MODIFIER_PROPERTIES_LIST_EXT: Self = Self(1000158000);
    pub const PHYSICAL_DEVICE_IMAGE_DRM_FORMAT_MODIFIER_INFO_EXT: Self = Self(1000158002);
    pub const IMAGE_DRM_FORMAT_MODIFIER_LIST_CREATE_INFO_EXT: Self = Self(1000158003);
    pub const IMAGE_DRM_FORMAT_MODIFIER_EXPLICIT_CREATE_INFO_EXT: Self = Self(1000158004);
    pub const IMAGE_DRM_FORMAT_MODIFIER_PROPERTIES_EXT: Self = Self(1000158005);
    pub const DRM_FORMAT_MODIFIER_PROPERTIES_LIST_2_EXT: Self = Self(1000158006);
    pub const IMPORT_SEMAPHORE_FD_INFO_KHR: Self = Self(1000079000);
    pub const SEMAPHORE_GET_FD_INFO_KHR: Self = Self(1000079001);
    pub const PHYSICAL_DEVICE_MESH_SHADER_FEATURES_EXT: Self = Self(1000328000);
    pub const PHYSICAL_DEVICE_MESH_SHADER_PROPERTIES_EXT: Self = Self(1000328001);
    pub const PHYSICAL_DEVICE_RAY_QUERY_FEATURES_KHR: Self = Self(1000348013);
    pub const WRITE_DESCRIPTOR_SET_ACCELERATION_STRUCTURE_KHR: Self = Self(1000150007);
    pub const ACCELERATION_STRUCTURE_BUILD_GEOMETRY_INFO_KHR: Self = Self(1000150000);
    pub const ACCELERATION_STRUCTURE_DEVICE_ADDRESS_INFO_KHR: Self = Self(1000150002);
    pub const ACCELERATION_STRUCTURE_GEOMETRY_AABBS_DATA_KHR: Self = Self(1000150003);
    pub const ACCELERATION_STRUCTURE_GEOMETRY_INSTANCES_DATA_KHR: Self = Self(1000150004);
    pub const ACCELERATION_STRUCTURE_GEOMETRY_TRIANGLES_DATA_KHR: Self = Self(1000150005);
    pub const ACCELERATION_STRUCTURE_GEOMETRY_KHR: Self = Self(1000150006);
    pub const ACCELERATION_STRUCTURE_VERSION_INFO_KHR: Self = Self(1000150009);
    pub const COPY_ACCELERATION_STRUCTURE_INFO_KHR: Self = Self(1000150010);
    pub const COPY_ACCELERATION_STRUCTURE_TO_MEMORY_INFO_KHR: Self = Self(1000150011);
    pub const COPY_MEMORY_TO_ACCELERATION_STRUCTURE_INFO_KHR: Self = Self(1000150012);
    pub const PHYSICAL_DEVICE_ACCELERATION_STRUCTURE_FEATURES_KHR: Self = Self(1000150013);
    pub const PHYSICAL_DEVICE_ACCELERATION_STRUCTURE_PROPERTIES_KHR: Self = Self(1000150014);
    pub const ACCELERATION_STRUCTURE_CREATE_INFO_KHR: Self = Self(1000150017);
    pub const ACCELERATION_STRUCTURE_BUILD_SIZES_INFO_KHR: Self = Self(1000150020);
    pub const TENSOR_VIEW_CREATE_INFO_ARM: Self = Self(1000460001);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_STRUCTURE_TYPE_APPLICATION_INFO"),
            1 => Some("VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO"),
            2 => Some("VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO"),
            3 => Some("VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO"),
            4 => Some("VK_STRUCTURE_TYPE_SUBMIT_INFO"),
            5 => Some("VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO"),
            6 => Some("VK_STRUCTURE_TYPE_MAPPED_MEMORY_RANGE"),
            7 => Some("VK_STRUCTURE_TYPE_BIND_SPARSE_INFO"),
            8 => Some("VK_STRUCTURE_TYPE_FENCE_CREATE_INFO"),
            9 => Some("VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO"),
            10 => Some("VK_STRUCTURE_TYPE_EVENT_CREATE_INFO"),
            11 => Some("VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO"),
            12 => Some("VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO"),
            13 => Some("VK_STRUCTURE_TYPE_BUFFER_VIEW_CREATE_INFO"),
            14 => Some("VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO"),
            15 => Some("VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO"),
            16 => Some("VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO"),
            17 => Some("VK_STRUCTURE_TYPE_PIPELINE_CACHE_CREATE_INFO"),
            18 => Some("VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO"),
            19 => Some("VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO"),
            20 => Some("VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO"),
            21 => Some("VK_STRUCTURE_TYPE_PIPELINE_TESSELLATION_STATE_CREATE_INFO"),
            22 => Some("VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO"),
            23 => Some("VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO"),
            24 => Some("VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO"),
            25 => Some("VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO"),
            26 => Some("VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO"),
            27 => Some("VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO"),
            28 => Some("VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO"),
            29 => Some("VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO"),
            30 => Some("VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO"),
            31 => Some("VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO"),
            32 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO"),
            33 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO"),
            34 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO"),
            35 => Some("VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET"),
            36 => Some("VK_STRUCTURE_TYPE_COPY_DESCRIPTOR_SET"),
            37 => Some("VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO"),
            38 => Some("VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO"),
            39 => Some("VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO"),
            40 => Some("VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO"),
            41 => Some("VK_STRUCTURE_TYPE_COMMAND_BUFFER_INHERITANCE_INFO"),
            42 => Some("VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO"),
            43 => Some("VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO"),
            44 => Some("VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER"),
            45 => Some("VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER"),
            46 => Some("VK_STRUCTURE_TYPE_MEMORY_BARRIER"),
            47 => Some("VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO"),
            48 => Some("VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO"),
            1000157000 => Some("VK_STRUCTURE_TYPE_BIND_BUFFER_MEMORY_INFO"),
            1000157001 => Some("VK_STRUCTURE_TYPE_BIND_IMAGE_MEMORY_INFO"),
            1000127000 => Some("VK_STRUCTURE_TYPE_MEMORY_DEDICATED_REQUIREMENTS"),
            1000127001 => Some("VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO"),
            1000060000 => Some("VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_FLAGS_INFO"),
            1000060004 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_COMMAND_BUFFER_BEGIN_INFO"),
            1000060005 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_SUBMIT_INFO"),
            1000060006 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_BIND_SPARSE_INFO"),
            1000060013 => Some("VK_STRUCTURE_TYPE_BIND_BUFFER_MEMORY_DEVICE_GROUP_INFO"),
            1000060014 => Some("VK_STRUCTURE_TYPE_BIND_IMAGE_MEMORY_DEVICE_GROUP_INFO"),
            1000070000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_GROUP_PROPERTIES"),
            1000070001 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_DEVICE_CREATE_INFO"),
            1000146000 => Some("VK_STRUCTURE_TYPE_BUFFER_MEMORY_REQUIREMENTS_INFO_2"),
            1000146001 => Some("VK_STRUCTURE_TYPE_IMAGE_MEMORY_REQUIREMENTS_INFO_2"),
            1000146002 => Some("VK_STRUCTURE_TYPE_IMAGE_SPARSE_MEMORY_REQUIREMENTS_INFO_2"),
            1000146003 => Some("VK_STRUCTURE_TYPE_MEMORY_REQUIREMENTS_2"),
            1000146004 => Some("VK_STRUCTURE_TYPE_SPARSE_IMAGE_MEMORY_REQUIREMENTS_2"),
            1000059000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2"),
            1000059001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2"),
            1000059002 => Some("VK_STRUCTURE_TYPE_FORMAT_PROPERTIES_2"),
            1000059003 => Some("VK_STRUCTURE_TYPE_IMAGE_FORMAT_PROPERTIES_2"),
            1000059004 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_FORMAT_INFO_2"),
            1000059005 => Some("VK_STRUCTURE_TYPE_QUEUE_FAMILY_PROPERTIES_2"),
            1000059006 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_PROPERTIES_2"),
            1000059007 => Some("VK_STRUCTURE_TYPE_SPARSE_IMAGE_FORMAT_PROPERTIES_2"),
            1000059008 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SPARSE_IMAGE_FORMAT_INFO_2"),
            1000117002 => Some("VK_STRUCTURE_TYPE_IMAGE_VIEW_USAGE_CREATE_INFO"),
            1000145000 => Some("VK_STRUCTURE_TYPE_PROTECTED_SUBMIT_INFO"),
            1000145001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROTECTED_MEMORY_FEATURES"),
            1000145002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROTECTED_MEMORY_PROPERTIES"),
            1000145003 => Some("VK_STRUCTURE_TYPE_DEVICE_QUEUE_INFO_2"),
            1000071000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO"),
            1000071001 => Some("VK_STRUCTURE_TYPE_EXTERNAL_IMAGE_FORMAT_PROPERTIES"),
            1000071002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_BUFFER_INFO"),
            1000071003 => Some("VK_STRUCTURE_TYPE_EXTERNAL_BUFFER_PROPERTIES"),
            1000071004 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ID_PROPERTIES"),
            1000072000 => Some("VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_BUFFER_CREATE_INFO"),
            1000072001 => Some("VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO"),
            1000072002 => Some("VK_STRUCTURE_TYPE_EXPORT_MEMORY_ALLOCATE_INFO"),
            1000112000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_FENCE_INFO"),
            1000112001 => Some("VK_STRUCTURE_TYPE_EXTERNAL_FENCE_PROPERTIES"),
            1000113000 => Some("VK_STRUCTURE_TYPE_EXPORT_FENCE_CREATE_INFO"),
            1000077000 => Some("VK_STRUCTURE_TYPE_EXPORT_SEMAPHORE_CREATE_INFO"),
            1000076000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_SEMAPHORE_INFO"),
            1000076001 => Some("VK_STRUCTURE_TYPE_EXTERNAL_SEMAPHORE_PROPERTIES"),
            1000094000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_PROPERTIES"),
            1000083000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES"),
            1000120000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VARIABLE_POINTERS_FEATURES"),
            1000085000 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_UPDATE_TEMPLATE_CREATE_INFO"),
            1000168000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_3_PROPERTIES"),
            1000168001 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_SUPPORT"),
            1000156000 => Some("VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_CREATE_INFO"),
            1000156001 => Some("VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_INFO"),
            1000156002 => Some("VK_STRUCTURE_TYPE_BIND_IMAGE_PLANE_MEMORY_INFO"),
            1000156003 => Some("VK_STRUCTURE_TYPE_IMAGE_PLANE_MEMORY_REQUIREMENTS_INFO"),
            1000156004 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SAMPLER_YCBCR_CONVERSION_FEATURES"),
            1000156005 => Some("VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_IMAGE_FORMAT_PROPERTIES"),
            1000060003 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_RENDER_PASS_BEGIN_INFO"),
            1000117000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_POINT_CLIPPING_PROPERTIES"),
            1000117001 => Some("VK_STRUCTURE_TYPE_RENDER_PASS_INPUT_ATTACHMENT_ASPECT_CREATE_INFO"),
            1000117003 => Some("VK_STRUCTURE_TYPE_PIPELINE_TESSELLATION_DOMAIN_ORIGIN_STATE_CREATE_INFO"),
            1000053000 => Some("VK_STRUCTURE_TYPE_RENDER_PASS_MULTIVIEW_CREATE_INFO"),
            1000053001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MULTIVIEW_FEATURES"),
            1000053002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MULTIVIEW_PROPERTIES"),
            1000063000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_DRAW_PARAMETERS_FEATURES"),
            1000196000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRIVER_PROPERTIES"),
            49 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_1_FEATURES"),
            50 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_1_PROPERTIES"),
            51 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES"),
            52 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_PROPERTIES"),
            1000147000 => Some("VK_STRUCTURE_TYPE_IMAGE_FORMAT_LIST_CREATE_INFO"),
            1000211000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_MEMORY_MODEL_FEATURES"),
            1000261000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_HOST_QUERY_RESET_FEATURES"),
            1000207000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_FEATURES"),
            1000207001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_PROPERTIES"),
            1000207002 => Some("VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO"),
            1000207003 => Some("VK_STRUCTURE_TYPE_TIMELINE_SEMAPHORE_SUBMIT_INFO"),
            1000207004 => Some("VK_STRUCTURE_TYPE_SEMAPHORE_WAIT_INFO"),
            1000207005 => Some("VK_STRUCTURE_TYPE_SEMAPHORE_SIGNAL_INFO"),
            1000257000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES"),
            1000244001 => Some("VK_STRUCTURE_TYPE_BUFFER_DEVICE_ADDRESS_INFO"),
            1000257002 => Some("VK_STRUCTURE_TYPE_BUFFER_OPAQUE_CAPTURE_ADDRESS_CREATE_INFO"),
            1000257003 => Some("VK_STRUCTURE_TYPE_MEMORY_OPAQUE_CAPTURE_ADDRESS_ALLOCATE_INFO"),
            1000257004 => Some("VK_STRUCTURE_TYPE_DEVICE_MEMORY_OPAQUE_CAPTURE_ADDRESS_INFO"),
            1000177000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_8BIT_STORAGE_FEATURES"),
            1000180000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_ATOMIC_INT64_FEATURES"),
            1000082000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES"),
            1000197000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FLOAT_CONTROLS_PROPERTIES"),
            1000161000 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_BINDING_FLAGS_CREATE_INFO"),
            1000161001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_FEATURES"),
            1000161002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_PROPERTIES"),
            1000161003 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_ALLOCATE_INFO"),
            1000161004 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_LAYOUT_SUPPORT"),
            1000221000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SCALAR_BLOCK_LAYOUT_FEATURES"),
            1000130000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SAMPLER_FILTER_MINMAX_PROPERTIES"),
            1000130001 => Some("VK_STRUCTURE_TYPE_SAMPLER_REDUCTION_MODE_CREATE_INFO"),
            1000253000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_UNIFORM_BUFFER_STANDARD_LAYOUT_FEATURES"),
            1000175000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_SUBGROUP_EXTENDED_TYPES_FEATURES"),
            1000109000 => Some("VK_STRUCTURE_TYPE_ATTACHMENT_DESCRIPTION_2"),
            1000109001 => Some("VK_STRUCTURE_TYPE_ATTACHMENT_REFERENCE_2"),
            1000109002 => Some("VK_STRUCTURE_TYPE_SUBPASS_DESCRIPTION_2"),
            1000109003 => Some("VK_STRUCTURE_TYPE_SUBPASS_DEPENDENCY_2"),
            1000109004 => Some("VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO_2"),
            1000109005 => Some("VK_STRUCTURE_TYPE_SUBPASS_BEGIN_INFO"),
            1000109006 => Some("VK_STRUCTURE_TYPE_SUBPASS_END_INFO"),
            1000199000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DEPTH_STENCIL_RESOLVE_PROPERTIES"),
            1000199001 => Some("VK_STRUCTURE_TYPE_SUBPASS_DESCRIPTION_DEPTH_STENCIL_RESOLVE"),
            1000246000 => Some("VK_STRUCTURE_TYPE_IMAGE_STENCIL_USAGE_CREATE_INFO"),
            1000108000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGELESS_FRAMEBUFFER_FEATURES"),
            1000108001 => Some("VK_STRUCTURE_TYPE_FRAMEBUFFER_ATTACHMENTS_CREATE_INFO"),
            1000108002 => Some("VK_STRUCTURE_TYPE_FRAMEBUFFER_ATTACHMENT_IMAGE_INFO"),
            1000108003 => Some("VK_STRUCTURE_TYPE_RENDER_PASS_ATTACHMENT_BEGIN_INFO"),
            1000241000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SEPARATE_DEPTH_STENCIL_LAYOUTS_FEATURES"),
            1000241001 => Some("VK_STRUCTURE_TYPE_ATTACHMENT_REFERENCE_STENCIL_LAYOUT"),
            1000241002 => Some("VK_STRUCTURE_TYPE_ATTACHMENT_DESCRIPTION_STENCIL_LAYOUT"),
            53 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES"),
            54 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_PROPERTIES"),
            1000245000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TOOL_PROPERTIES"),
            1000295000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRIVATE_DATA_FEATURES"),
            1000295001 => Some("VK_STRUCTURE_TYPE_DEVICE_PRIVATE_DATA_CREATE_INFO"),
            1000295002 => Some("VK_STRUCTURE_TYPE_PRIVATE_DATA_SLOT_CREATE_INFO"),
            1000314000 => Some("VK_STRUCTURE_TYPE_MEMORY_BARRIER_2"),
            1000314001 => Some("VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER_2"),
            1000314002 => Some("VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2"),
            1000314003 => Some("VK_STRUCTURE_TYPE_DEPENDENCY_INFO"),
            1000314004 => Some("VK_STRUCTURE_TYPE_SUBMIT_INFO_2"),
            1000314005 => Some("VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO"),
            1000314006 => Some("VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO"),
            1000314007 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES"),
            1000337000 => Some("VK_STRUCTURE_TYPE_COPY_BUFFER_INFO_2"),
            1000337001 => Some("VK_STRUCTURE_TYPE_COPY_IMAGE_INFO_2"),
            1000337002 => Some("VK_STRUCTURE_TYPE_COPY_BUFFER_TO_IMAGE_INFO_2"),
            1000337003 => Some("VK_STRUCTURE_TYPE_COPY_IMAGE_TO_BUFFER_INFO_2"),
            1000337006 => Some("VK_STRUCTURE_TYPE_BUFFER_COPY_2"),
            1000337007 => Some("VK_STRUCTURE_TYPE_IMAGE_COPY_2"),
            1000337009 => Some("VK_STRUCTURE_TYPE_BUFFER_IMAGE_COPY_2"),
            1000066000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TEXTURE_COMPRESSION_ASTC_HDR_FEATURES"),
            1000360000 => Some("VK_STRUCTURE_TYPE_FORMAT_PROPERTIES_3"),
            1000413000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_4_FEATURES"),
            1000413001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_4_PROPERTIES"),
            1000413002 => Some("VK_STRUCTURE_TYPE_DEVICE_BUFFER_MEMORY_REQUIREMENTS"),
            1000413003 => Some("VK_STRUCTURE_TYPE_DEVICE_IMAGE_MEMORY_REQUIREMENTS"),
            1000192000 => Some("VK_STRUCTURE_TYPE_PIPELINE_CREATION_FEEDBACK_CREATE_INFO"),
            1000215000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_TERMINATE_INVOCATION_FEATURES"),
            1000276000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_DEMOTE_TO_HELPER_INVOCATION_FEATURES"),
            1000297000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_CREATION_CACHE_CONTROL_FEATURES"),
            1000325000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ZERO_INITIALIZE_WORKGROUP_MEMORY_FEATURES"),
            1000335000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_ROBUSTNESS_FEATURES"),
            1000225000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_PROPERTIES"),
            1000225001 => Some("VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_REQUIRED_SUBGROUP_SIZE_CREATE_INFO"),
            1000225002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES"),
            1000138000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_FEATURES"),
            1000138001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_PROPERTIES"),
            1000138002 => Some("VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET_INLINE_UNIFORM_BLOCK"),
            1000138003 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_INLINE_UNIFORM_BLOCK_CREATE_INFO"),
            1000280000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_FEATURES"),
            1000280001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_PROPERTIES"),
            1000281001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TEXEL_BUFFER_ALIGNMENT_PROPERTIES"),
            1000337004 => Some("VK_STRUCTURE_TYPE_BLIT_IMAGE_INFO_2"),
            1000337005 => Some("VK_STRUCTURE_TYPE_RESOLVE_IMAGE_INFO_2"),
            1000337008 => Some("VK_STRUCTURE_TYPE_IMAGE_BLIT_2"),
            1000337010 => Some("VK_STRUCTURE_TYPE_IMAGE_RESOLVE_2"),
            1000044000 => Some("VK_STRUCTURE_TYPE_RENDERING_INFO"),
            1000044001 => Some("VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO"),
            1000044002 => Some("VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO"),
            1000044003 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DYNAMIC_RENDERING_FEATURES"),
            1000044004 => Some("VK_STRUCTURE_TYPE_COMMAND_BUFFER_INHERITANCE_RENDERING_INFO"),
            55 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_4_FEATURES"),
            56 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_4_PROPERTIES"),
            1000174000 => Some("VK_STRUCTURE_TYPE_DEVICE_QUEUE_GLOBAL_PRIORITY_CREATE_INFO"),
            1000388000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_GLOBAL_PRIORITY_QUERY_FEATURES"),
            1000388001 => Some("VK_STRUCTURE_TYPE_QUEUE_FAMILY_GLOBAL_PRIORITY_PROPERTIES"),
            1000265000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_INDEX_TYPE_UINT8_FEATURES"),
            1000271000 => Some("VK_STRUCTURE_TYPE_MEMORY_MAP_INFO"),
            1000271001 => Some("VK_STRUCTURE_TYPE_MEMORY_UNMAP_INFO"),
            1000470000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_5_FEATURES"),
            1000470001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_5_PROPERTIES"),
            1000470004 => Some("VK_STRUCTURE_TYPE_DEVICE_IMAGE_SUBRESOURCE_INFO"),
            1000338002 => Some("VK_STRUCTURE_TYPE_SUBRESOURCE_LAYOUT_2"),
            1000338003 => Some("VK_STRUCTURE_TYPE_IMAGE_SUBRESOURCE_2"),
            1000470006 => Some("VK_STRUCTURE_TYPE_BUFFER_USAGE_FLAGS_2_CREATE_INFO"),
            1000545000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_6_FEATURES"),
            1000545001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_6_PROPERTIES"),
            1000545002 => Some("VK_STRUCTURE_TYPE_BIND_MEMORY_STATUS"),
            1000270000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_HOST_IMAGE_COPY_FEATURES"),
            1000270001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_HOST_IMAGE_COPY_PROPERTIES"),
            1000270002 => Some("VK_STRUCTURE_TYPE_MEMORY_TO_IMAGE_COPY"),
            1000270003 => Some("VK_STRUCTURE_TYPE_IMAGE_TO_MEMORY_COPY"),
            1000270004 => Some("VK_STRUCTURE_TYPE_COPY_IMAGE_TO_MEMORY_INFO"),
            1000270005 => Some("VK_STRUCTURE_TYPE_COPY_MEMORY_TO_IMAGE_INFO"),
            1000270006 => Some("VK_STRUCTURE_TYPE_HOST_IMAGE_LAYOUT_TRANSITION_INFO"),
            1000270007 => Some("VK_STRUCTURE_TYPE_COPY_IMAGE_TO_IMAGE_INFO"),
            1000270008 => Some("VK_STRUCTURE_TYPE_SUBRESOURCE_HOST_MEMCPY_SIZE"),
            1000270009 => Some("VK_STRUCTURE_TYPE_HOST_IMAGE_COPY_DEVICE_PERFORMANCE_QUERY"),
            1000416000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_SUBGROUP_ROTATE_FEATURES"),
            1000528000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_FLOAT_CONTROLS_2_FEATURES"),
            1000544000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_EXPECT_ASSUME_FEATURES"),
            1000470005 => Some("VK_STRUCTURE_TYPE_PIPELINE_CREATE_FLAGS_2_CREATE_INFO"),
            1000080000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PUSH_DESCRIPTOR_PROPERTIES"),
            1000545003 => Some("VK_STRUCTURE_TYPE_BIND_DESCRIPTOR_SETS_INFO"),
            1000545004 => Some("VK_STRUCTURE_TYPE_PUSH_CONSTANTS_INFO"),
            1000545005 => Some("VK_STRUCTURE_TYPE_PUSH_DESCRIPTOR_SET_INFO"),
            1000545006 => Some("VK_STRUCTURE_TYPE_PUSH_DESCRIPTOR_SET_WITH_TEMPLATE_INFO"),
            1000466000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_PROTECTED_ACCESS_FEATURES"),
            1000068000 => Some("VK_STRUCTURE_TYPE_PIPELINE_ROBUSTNESS_CREATE_INFO"),
            1000068001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_FEATURES"),
            1000068002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_PROPERTIES"),
            1000259000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_LINE_RASTERIZATION_FEATURES"),
            1000259001 => Some("VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_LINE_STATE_CREATE_INFO"),
            1000259002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_LINE_RASTERIZATION_PROPERTIES"),
            1000525000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_PROPERTIES"),
            1000190001 => Some("VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_DIVISOR_STATE_CREATE_INFO"),
            1000190002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_FEATURES"),
            1000470003 => Some("VK_STRUCTURE_TYPE_RENDERING_AREA_INFO"),
            1000232000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DYNAMIC_RENDERING_LOCAL_READ_FEATURES"),
            1000232001 => Some("VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_LOCATION_INFO"),
            1000232002 => Some("VK_STRUCTURE_TYPE_RENDERING_INPUT_ATTACHMENT_INDEX_INFO"),
            1000006000 => Some("VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR"),
            1000001000 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR"),
            1000001001 => Some("VK_STRUCTURE_TYPE_PRESENT_INFO_KHR"),
            1000060007 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_PRESENT_CAPABILITIES_KHR"),
            1000060008 => Some("VK_STRUCTURE_TYPE_IMAGE_SWAPCHAIN_CREATE_INFO_KHR"),
            1000060009 => Some("VK_STRUCTURE_TYPE_BIND_IMAGE_MEMORY_SWAPCHAIN_INFO_KHR"),
            1000060010 => Some("VK_STRUCTURE_TYPE_ACQUIRE_NEXT_IMAGE_INFO_KHR"),
            1000060011 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_PRESENT_INFO_KHR"),
            1000060012 => Some("VK_STRUCTURE_TYPE_DEVICE_GROUP_SWAPCHAIN_CREATE_INFO_KHR"),
            1000119000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SURFACE_INFO_2_KHR"),
            1000119001 => Some("VK_STRUCTURE_TYPE_SURFACE_CAPABILITIES_2_KHR"),
            1000119002 => Some("VK_STRUCTURE_TYPE_SURFACE_FORMAT_2_KHR"),
            1000274000 => Some("VK_STRUCTURE_TYPE_SURFACE_PRESENT_MODE_KHR"),
            1000274001 => Some("VK_STRUCTURE_TYPE_SURFACE_PRESENT_SCALING_CAPABILITIES_KHR"),
            1000274002 => Some("VK_STRUCTURE_TYPE_SURFACE_PRESENT_MODE_COMPATIBILITY_KHR"),
            1000275000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_KHR"),
            1000275001 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_FENCE_INFO_KHR"),
            1000275002 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_MODES_CREATE_INFO_KHR"),
            1000275003 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_MODE_INFO_KHR"),
            1000275004 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_SCALING_CREATE_INFO_KHR"),
            1000275005 => Some("VK_STRUCTURE_TYPE_RELEASE_SWAPCHAIN_IMAGES_INFO_KHR"),
            1000105000 => Some("VK_STRUCTURE_TYPE_HDR_METADATA_EXT"),
            1000294000 => Some("VK_STRUCTURE_TYPE_PRESENT_ID_KHR"),
            1000294001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR"),
            1000248000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR"),
            1000479000 => Some("VK_STRUCTURE_TYPE_SURFACE_CAPABILITIES_PRESENT_ID_2_KHR"),
            1000479001 => Some("VK_STRUCTURE_TYPE_PRESENT_ID_2_KHR"),
            1000479002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_ID_2_FEATURES_KHR"),
            1000480000 => Some("VK_STRUCTURE_TYPE_SURFACE_CAPABILITIES_PRESENT_WAIT_2_KHR"),
            1000480001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_WAIT_2_FEATURES_KHR"),
            1000480002 => Some("VK_STRUCTURE_TYPE_PRESENT_WAIT_2_INFO_KHR"),
            1000208000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_TIMING_FEATURES_EXT"),
            1000208001 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_TIMING_PROPERTIES_EXT"),
            1000208002 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_TIME_DOMAIN_PROPERTIES_EXT"),
            1000208003 => Some("VK_STRUCTURE_TYPE_PRESENT_TIMINGS_INFO_EXT"),
            1000208004 => Some("VK_STRUCTURE_TYPE_PRESENT_TIMING_INFO_EXT"),
            1000208005 => Some("VK_STRUCTURE_TYPE_PAST_PRESENTATION_TIMING_INFO_EXT"),
            1000208006 => Some("VK_STRUCTURE_TYPE_PAST_PRESENTATION_TIMING_PROPERTIES_EXT"),
            1000208007 => Some("VK_STRUCTURE_TYPE_PAST_PRESENTATION_TIMING_EXT"),
            1000208008 => Some("VK_STRUCTURE_TYPE_PRESENT_TIMING_SURFACE_CAPABILITIES_EXT"),
            1000208009 => Some("VK_STRUCTURE_TYPE_SWAPCHAIN_CALIBRATED_TIMESTAMP_INFO_EXT"),
            1000184000 => Some("VK_STRUCTURE_TYPE_CALIBRATED_TIMESTAMP_INFO_KHR"),
            1000476000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ANTI_LAG_FEATURES_AMD"),
            1000476001 => Some("VK_STRUCTURE_TYPE_ANTI_LAG_DATA_AMD"),
            1000476002 => Some("VK_STRUCTURE_TYPE_ANTI_LAG_PRESENTATION_INFO_AMD"),
            1000135000 => Some("VK_STRUCTURE_TYPE_TEXEL_BUFFER_DESCRIPTOR_INFO_EXT"),
            1000135001 => Some("VK_STRUCTURE_TYPE_IMAGE_DESCRIPTOR_INFO_EXT"),
            1000135002 => Some("VK_STRUCTURE_TYPE_RESOURCE_DESCRIPTOR_INFO_EXT"),
            1000135003 => Some("VK_STRUCTURE_TYPE_BIND_HEAP_INFO_EXT"),
            1000135004 => Some("VK_STRUCTURE_TYPE_PUSH_DATA_INFO_EXT"),
            1000135005 => Some("VK_STRUCTURE_TYPE_DESCRIPTOR_SET_AND_BINDING_MAPPING_EXT"),
            1000135006 => Some("VK_STRUCTURE_TYPE_SHADER_DESCRIPTOR_SET_AND_BINDING_MAPPING_INFO_EXT"),
            1000135007 => Some("VK_STRUCTURE_TYPE_OPAQUE_CAPTURE_DATA_CREATE_INFO_EXT"),
            1000135008 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DESCRIPTOR_HEAP_PROPERTIES_EXT"),
            1000135009 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DESCRIPTOR_HEAP_FEATURES_EXT"),
            1000135010 => Some("VK_STRUCTURE_TYPE_COMMAND_BUFFER_INHERITANCE_DESCRIPTOR_HEAP_INFO_EXT"),
            1000527000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_UNIFIED_IMAGE_LAYOUTS_FEATURES_KHR"),
            1000483000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_BINARY_FEATURES_KHR"),
            1000483001 => Some("VK_STRUCTURE_TYPE_PIPELINE_BINARY_CREATE_INFO_KHR"),
            1000483002 => Some("VK_STRUCTURE_TYPE_PIPELINE_BINARY_INFO_KHR"),
            1000483003 => Some("VK_STRUCTURE_TYPE_PIPELINE_BINARY_KEY_KHR"),
            1000483004 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_BINARY_PROPERTIES_KHR"),
            1000483005 => Some("VK_STRUCTURE_TYPE_RELEASE_CAPTURED_PIPELINE_DATA_INFO_KHR"),
            1000483006 => Some("VK_STRUCTURE_TYPE_PIPELINE_BINARY_DATA_INFO_KHR"),
            1000483007 => Some("VK_STRUCTURE_TYPE_PIPELINE_CREATE_INFO_KHR"),
            1000483008 => Some("VK_STRUCTURE_TYPE_DEVICE_PIPELINE_BINARY_INTERNAL_CACHE_CONTROL_KHR"),
            1000483009 => Some("VK_STRUCTURE_TYPE_PIPELINE_BINARY_HANDLES_INFO_KHR"),
            1000353000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRM_PROPERTIES_EXT"),
            1000128000 => Some("VK_STRUCTURE_TYPE_DEBUG_UTILS_OBJECT_NAME_INFO_EXT"),
            1000128001 => Some("VK_STRUCTURE_TYPE_DEBUG_UTILS_OBJECT_TAG_INFO_EXT"),
            1000128002 => Some("VK_STRUCTURE_TYPE_DEBUG_UTILS_LABEL_EXT"),
            1000128003 => Some("VK_STRUCTURE_TYPE_DEBUG_UTILS_MESSENGER_CALLBACK_DATA_EXT"),
            1000128004 => Some("VK_STRUCTURE_TYPE_DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT"),
            1000074000 => Some("VK_STRUCTURE_TYPE_IMPORT_MEMORY_FD_INFO_KHR"),
            1000074001 => Some("VK_STRUCTURE_TYPE_MEMORY_FD_PROPERTIES_KHR"),
            1000074002 => Some("VK_STRUCTURE_TYPE_MEMORY_GET_FD_INFO_KHR"),
            1000158000 => Some("VK_STRUCTURE_TYPE_DRM_FORMAT_MODIFIER_PROPERTIES_LIST_EXT"),
            1000158002 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_DRM_FORMAT_MODIFIER_INFO_EXT"),
            1000158003 => Some("VK_STRUCTURE_TYPE_IMAGE_DRM_FORMAT_MODIFIER_LIST_CREATE_INFO_EXT"),
            1000158004 => Some("VK_STRUCTURE_TYPE_IMAGE_DRM_FORMAT_MODIFIER_EXPLICIT_CREATE_INFO_EXT"),
            1000158005 => Some("VK_STRUCTURE_TYPE_IMAGE_DRM_FORMAT_MODIFIER_PROPERTIES_EXT"),
            1000158006 => Some("VK_STRUCTURE_TYPE_DRM_FORMAT_MODIFIER_PROPERTIES_LIST_2_EXT"),
            1000079000 => Some("VK_STRUCTURE_TYPE_IMPORT_SEMAPHORE_FD_INFO_KHR"),
            1000079001 => Some("VK_STRUCTURE_TYPE_SEMAPHORE_GET_FD_INFO_KHR"),
            1000328000 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MESH_SHADER_FEATURES_EXT"),
            1000328001 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MESH_SHADER_PROPERTIES_EXT"),
            1000348013 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_RAY_QUERY_FEATURES_KHR"),
            1000150007 => Some("VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET_ACCELERATION_STRUCTURE_KHR"),
            1000150000 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_BUILD_GEOMETRY_INFO_KHR"),
            1000150002 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_DEVICE_ADDRESS_INFO_KHR"),
            1000150003 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_GEOMETRY_AABBS_DATA_KHR"),
            1000150004 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_GEOMETRY_INSTANCES_DATA_KHR"),
            1000150005 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_GEOMETRY_TRIANGLES_DATA_KHR"),
            1000150006 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_GEOMETRY_KHR"),
            1000150009 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_VERSION_INFO_KHR"),
            1000150010 => Some("VK_STRUCTURE_TYPE_COPY_ACCELERATION_STRUCTURE_INFO_KHR"),
            1000150011 => Some("VK_STRUCTURE_TYPE_COPY_ACCELERATION_STRUCTURE_TO_MEMORY_INFO_KHR"),
            1000150012 => Some("VK_STRUCTURE_TYPE_COPY_MEMORY_TO_ACCELERATION_STRUCTURE_INFO_KHR"),
            1000150013 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ACCELERATION_STRUCTURE_FEATURES_KHR"),
            1000150014 => Some("VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ACCELERATION_STRUCTURE_PROPERTIES_KHR"),
            1000150017 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_CREATE_INFO_KHR"),
            1000150020 => Some("VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_BUILD_SIZES_INFO_KHR"),
            1000460001 => Some("VK_STRUCTURE_TYPE_TENSOR_VIEW_CREATE_INFO_ARM"),
            _ => None,
        }
    }
}
vk_enum!(VkSystemAllocationScope);
impl VkSystemAllocationScope {
    pub const COMMAND: Self = Self(0);
    pub const OBJECT: Self = Self(1);
    pub const CACHE: Self = Self(2);
    pub const DEVICE: Self = Self(3);
    pub const INSTANCE: Self = Self(4);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SYSTEM_ALLOCATION_SCOPE_COMMAND"),
            1 => Some("VK_SYSTEM_ALLOCATION_SCOPE_OBJECT"),
            2 => Some("VK_SYSTEM_ALLOCATION_SCOPE_CACHE"),
            3 => Some("VK_SYSTEM_ALLOCATION_SCOPE_DEVICE"),
            4 => Some("VK_SYSTEM_ALLOCATION_SCOPE_INSTANCE"),
            _ => None,
        }
    }
}
vk_enum!(VkInternalAllocationType);
impl VkInternalAllocationType {
    pub const EXECUTABLE: Self = Self(0);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_INTERNAL_ALLOCATION_TYPE_EXECUTABLE"),
            _ => None,
        }
    }
}
vk_enum!(VkSamplerAddressMode);
impl VkSamplerAddressMode {
    pub const REPEAT: Self = Self(0);
    pub const MIRRORED_REPEAT: Self = Self(1);
    pub const CLAMP_TO_EDGE: Self = Self(2);
    pub const CLAMP_TO_BORDER: Self = Self(3);
    pub const MIRROR_CLAMP_TO_EDGE: Self = Self(4);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SAMPLER_ADDRESS_MODE_REPEAT"),
            1 => Some("VK_SAMPLER_ADDRESS_MODE_MIRRORED_REPEAT"),
            2 => Some("VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE"),
            3 => Some("VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_BORDER"),
            4 => Some("VK_SAMPLER_ADDRESS_MODE_MIRROR_CLAMP_TO_EDGE"),
            _ => None,
        }
    }
}
vk_enum!(VkFilter);
impl VkFilter {
    pub const NEAREST: Self = Self(0);
    pub const LINEAR: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_FILTER_NEAREST"),
            1 => Some("VK_FILTER_LINEAR"),
            _ => None,
        }
    }
}
vk_enum!(VkSamplerMipmapMode);
impl VkSamplerMipmapMode {
    pub const NEAREST: Self = Self(0);
    pub const LINEAR: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SAMPLER_MIPMAP_MODE_NEAREST"),
            1 => Some("VK_SAMPLER_MIPMAP_MODE_LINEAR"),
            _ => None,
        }
    }
}
vk_enum!(VkVertexInputRate);
impl VkVertexInputRate {
    pub const VERTEX: Self = Self(0);
    pub const INSTANCE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_VERTEX_INPUT_RATE_VERTEX"),
            1 => Some("VK_VERTEX_INPUT_RATE_INSTANCE"),
            _ => None,
        }
    }
}
vk_enum!(VkObjectType);
impl VkObjectType {
    pub const UNKNOWN: Self = Self(0);
    pub const INSTANCE: Self = Self(1);
    pub const PHYSICAL_DEVICE: Self = Self(2);
    pub const DEVICE: Self = Self(3);
    pub const QUEUE: Self = Self(4);
    pub const SEMAPHORE: Self = Self(5);
    pub const COMMAND_BUFFER: Self = Self(6);
    pub const FENCE: Self = Self(7);
    pub const DEVICE_MEMORY: Self = Self(8);
    pub const BUFFER: Self = Self(9);
    pub const IMAGE: Self = Self(10);
    pub const EVENT: Self = Self(11);
    pub const QUERY_POOL: Self = Self(12);
    pub const BUFFER_VIEW: Self = Self(13);
    pub const IMAGE_VIEW: Self = Self(14);
    pub const SHADER_MODULE: Self = Self(15);
    pub const PIPELINE_CACHE: Self = Self(16);
    pub const PIPELINE_LAYOUT: Self = Self(17);
    pub const RENDER_PASS: Self = Self(18);
    pub const PIPELINE: Self = Self(19);
    pub const DESCRIPTOR_SET_LAYOUT: Self = Self(20);
    pub const SAMPLER: Self = Self(21);
    pub const DESCRIPTOR_POOL: Self = Self(22);
    pub const DESCRIPTOR_SET: Self = Self(23);
    pub const FRAMEBUFFER: Self = Self(24);
    pub const COMMAND_POOL: Self = Self(25);
    pub const DESCRIPTOR_UPDATE_TEMPLATE: Self = Self(1000085000);
    pub const SAMPLER_YCBCR_CONVERSION: Self = Self(1000156000);
    pub const PRIVATE_DATA_SLOT: Self = Self(1000295000);
    pub const SURFACE_KHR: Self = Self(1000000000);
    pub const SWAPCHAIN_KHR: Self = Self(1000001000);
    pub const PIPELINE_BINARY_KHR: Self = Self(1000483000);
    pub const DEBUG_UTILS_MESSENGER_EXT: Self = Self(1000128000);
    pub const ACCELERATION_STRUCTURE_KHR: Self = Self(1000150000);
    pub const DEFERRED_OPERATION_KHR: Self = Self(1000268000);
    pub const TENSOR_ARM: Self = Self(1000460000);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_OBJECT_TYPE_UNKNOWN"),
            1 => Some("VK_OBJECT_TYPE_INSTANCE"),
            2 => Some("VK_OBJECT_TYPE_PHYSICAL_DEVICE"),
            3 => Some("VK_OBJECT_TYPE_DEVICE"),
            4 => Some("VK_OBJECT_TYPE_QUEUE"),
            5 => Some("VK_OBJECT_TYPE_SEMAPHORE"),
            6 => Some("VK_OBJECT_TYPE_COMMAND_BUFFER"),
            7 => Some("VK_OBJECT_TYPE_FENCE"),
            8 => Some("VK_OBJECT_TYPE_DEVICE_MEMORY"),
            9 => Some("VK_OBJECT_TYPE_BUFFER"),
            10 => Some("VK_OBJECT_TYPE_IMAGE"),
            11 => Some("VK_OBJECT_TYPE_EVENT"),
            12 => Some("VK_OBJECT_TYPE_QUERY_POOL"),
            13 => Some("VK_OBJECT_TYPE_BUFFER_VIEW"),
            14 => Some("VK_OBJECT_TYPE_IMAGE_VIEW"),
            15 => Some("VK_OBJECT_TYPE_SHADER_MODULE"),
            16 => Some("VK_OBJECT_TYPE_PIPELINE_CACHE"),
            17 => Some("VK_OBJECT_TYPE_PIPELINE_LAYOUT"),
            18 => Some("VK_OBJECT_TYPE_RENDER_PASS"),
            19 => Some("VK_OBJECT_TYPE_PIPELINE"),
            20 => Some("VK_OBJECT_TYPE_DESCRIPTOR_SET_LAYOUT"),
            21 => Some("VK_OBJECT_TYPE_SAMPLER"),
            22 => Some("VK_OBJECT_TYPE_DESCRIPTOR_POOL"),
            23 => Some("VK_OBJECT_TYPE_DESCRIPTOR_SET"),
            24 => Some("VK_OBJECT_TYPE_FRAMEBUFFER"),
            25 => Some("VK_OBJECT_TYPE_COMMAND_POOL"),
            1000085000 => Some("VK_OBJECT_TYPE_DESCRIPTOR_UPDATE_TEMPLATE"),
            1000156000 => Some("VK_OBJECT_TYPE_SAMPLER_YCBCR_CONVERSION"),
            1000295000 => Some("VK_OBJECT_TYPE_PRIVATE_DATA_SLOT"),
            1000000000 => Some("VK_OBJECT_TYPE_SURFACE_KHR"),
            1000001000 => Some("VK_OBJECT_TYPE_SWAPCHAIN_KHR"),
            1000483000 => Some("VK_OBJECT_TYPE_PIPELINE_BINARY_KHR"),
            1000128000 => Some("VK_OBJECT_TYPE_DEBUG_UTILS_MESSENGER_EXT"),
            1000150000 => Some("VK_OBJECT_TYPE_ACCELERATION_STRUCTURE_KHR"),
            1000268000 => Some("VK_OBJECT_TYPE_DEFERRED_OPERATION_KHR"),
            1000460000 => Some("VK_OBJECT_TYPE_TENSOR_ARM"),
            _ => None,
        }
    }
}
vk_enum!(VkDescriptorUpdateTemplateType);
impl VkDescriptorUpdateTemplateType {
    pub const DESCRIPTOR_SET: Self = Self(0);
    pub const PUSH_DESCRIPTORS: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_DESCRIPTOR_UPDATE_TEMPLATE_TYPE_DESCRIPTOR_SET"),
            1 => Some("VK_DESCRIPTOR_UPDATE_TEMPLATE_TYPE_PUSH_DESCRIPTORS"),
            _ => None,
        }
    }
}
vk_enum!(VkPointClippingBehavior);
impl VkPointClippingBehavior {
    pub const ALL_CLIP_PLANES: Self = Self(0);
    pub const USER_CLIP_PLANES_ONLY: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_POINT_CLIPPING_BEHAVIOR_ALL_CLIP_PLANES"),
            1 => Some("VK_POINT_CLIPPING_BEHAVIOR_USER_CLIP_PLANES_ONLY"),
            _ => None,
        }
    }
}
vk_enum!(VkQueueGlobalPriority);
impl VkQueueGlobalPriority {
    pub const LOW: Self = Self(128);
    pub const MEDIUM: Self = Self(256);
    pub const HIGH: Self = Self(512);
    pub const REALTIME: Self = Self(1024);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            128 => Some("VK_QUEUE_GLOBAL_PRIORITY_LOW"),
            256 => Some("VK_QUEUE_GLOBAL_PRIORITY_MEDIUM"),
            512 => Some("VK_QUEUE_GLOBAL_PRIORITY_HIGH"),
            1024 => Some("VK_QUEUE_GLOBAL_PRIORITY_REALTIME"),
            _ => None,
        }
    }
}
vk_enum!(VkTimeDomainKHR);
impl VkTimeDomainKHR {
    pub const DEVICE: Self = Self(0);
    pub const CLOCK_MONOTONIC: Self = Self(1);
    pub const CLOCK_MONOTONIC_RAW: Self = Self(2);
    pub const QUERY_PERFORMANCE_COUNTER: Self = Self(3);
    pub const PRESENT_STAGE_LOCAL_EXT: Self = Self(1000208000);
    pub const SWAPCHAIN_LOCAL_EXT: Self = Self(1000208001);
    pub const DEVICE_EXT: Self = Self::DEVICE;
    pub const CLOCK_MONOTONIC_EXT: Self = Self::CLOCK_MONOTONIC;
    pub const CLOCK_MONOTONIC_RAW_EXT: Self = Self::CLOCK_MONOTONIC_RAW;
    pub const QUERY_PERFORMANCE_COUNTER_EXT: Self = Self::QUERY_PERFORMANCE_COUNTER;
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_TIME_DOMAIN_DEVICE_KHR"),
            1 => Some("VK_TIME_DOMAIN_CLOCK_MONOTONIC_KHR"),
            2 => Some("VK_TIME_DOMAIN_CLOCK_MONOTONIC_RAW_KHR"),
            3 => Some("VK_TIME_DOMAIN_QUERY_PERFORMANCE_COUNTER_KHR"),
            1000208000 => Some("VK_TIME_DOMAIN_PRESENT_STAGE_LOCAL_EXT"),
            1000208001 => Some("VK_TIME_DOMAIN_SWAPCHAIN_LOCAL_EXT"),
            _ => None,
        }
    }
}
vk_enum!(VkSemaphoreType);
impl VkSemaphoreType {
    pub const BINARY: Self = Self(0);
    pub const TIMELINE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SEMAPHORE_TYPE_BINARY"),
            1 => Some("VK_SEMAPHORE_TYPE_TIMELINE"),
            _ => None,
        }
    }
}
vk_enum!(VkBuildAccelerationStructureModeKHR);
impl VkBuildAccelerationStructureModeKHR {
    pub const BUILD: Self = Self(0);
    pub const UPDATE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_BUILD_ACCELERATION_STRUCTURE_MODE_BUILD_KHR"),
            1 => Some("VK_BUILD_ACCELERATION_STRUCTURE_MODE_UPDATE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkCopyAccelerationStructureModeKHR);
impl VkCopyAccelerationStructureModeKHR {
    pub const CLONE: Self = Self(0);
    pub const COMPACT: Self = Self(1);
    pub const SERIALIZE: Self = Self(2);
    pub const DESERIALIZE: Self = Self(3);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_COPY_ACCELERATION_STRUCTURE_MODE_CLONE_KHR"),
            1 => Some("VK_COPY_ACCELERATION_STRUCTURE_MODE_COMPACT_KHR"),
            2 => Some("VK_COPY_ACCELERATION_STRUCTURE_MODE_SERIALIZE_KHR"),
            3 => Some("VK_COPY_ACCELERATION_STRUCTURE_MODE_DESERIALIZE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkAccelerationStructureTypeKHR);
impl VkAccelerationStructureTypeKHR {
    pub const TOP_LEVEL: Self = Self(0);
    pub const BOTTOM_LEVEL: Self = Self(1);
    pub const GENERIC: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL_KHR"),
            1 => Some("VK_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL_KHR"),
            2 => Some("VK_ACCELERATION_STRUCTURE_TYPE_GENERIC_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkGeometryTypeKHR);
impl VkGeometryTypeKHR {
    pub const TRIANGLES: Self = Self(0);
    pub const AABBS: Self = Self(1);
    pub const INSTANCES: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_GEOMETRY_TYPE_TRIANGLES_KHR"),
            1 => Some("VK_GEOMETRY_TYPE_AABBS_KHR"),
            2 => Some("VK_GEOMETRY_TYPE_INSTANCES_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkAccelerationStructureBuildTypeKHR);
impl VkAccelerationStructureBuildTypeKHR {
    pub const HOST: Self = Self(0);
    pub const DEVICE: Self = Self(1);
    pub const HOST_OR_DEVICE: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ACCELERATION_STRUCTURE_BUILD_TYPE_HOST_KHR"),
            1 => Some("VK_ACCELERATION_STRUCTURE_BUILD_TYPE_DEVICE_KHR"),
            2 => Some("VK_ACCELERATION_STRUCTURE_BUILD_TYPE_HOST_OR_DEVICE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkAccelerationStructureCompatibilityKHR);
impl VkAccelerationStructureCompatibilityKHR {
    pub const COMPATIBLE: Self = Self(0);
    pub const INCOMPATIBLE: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ACCELERATION_STRUCTURE_COMPATIBILITY_COMPATIBLE_KHR"),
            1 => Some("VK_ACCELERATION_STRUCTURE_COMPATIBILITY_INCOMPATIBLE_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkLineRasterizationMode);
impl VkLineRasterizationMode {
    pub const DEFAULT: Self = Self(0);
    pub const RECTANGULAR: Self = Self(1);
    pub const BRESENHAM: Self = Self(2);
    pub const RECTANGULAR_SMOOTH: Self = Self(3);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_LINE_RASTERIZATION_MODE_DEFAULT"),
            1 => Some("VK_LINE_RASTERIZATION_MODE_RECTANGULAR"),
            2 => Some("VK_LINE_RASTERIZATION_MODE_BRESENHAM"),
            3 => Some("VK_LINE_RASTERIZATION_MODE_RECTANGULAR_SMOOTH"),
            _ => None,
        }
    }
}
vk_enum!(VkPipelineRobustnessBufferBehavior);
impl VkPipelineRobustnessBufferBehavior {
    pub const DEVICE_DEFAULT: Self = Self(0);
    pub const DISABLED: Self = Self(1);
    pub const ROBUST_BUFFER_ACCESS: Self = Self(2);
    pub const ROBUST_BUFFER_ACCESS_2: Self = Self(3);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_DEVICE_DEFAULT"),
            1 => Some("VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_DISABLED"),
            2 => Some("VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS"),
            3 => Some("VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2"),
            _ => None,
        }
    }
}
vk_enum!(VkPipelineRobustnessImageBehavior);
impl VkPipelineRobustnessImageBehavior {
    pub const DEVICE_DEFAULT: Self = Self(0);
    pub const DISABLED: Self = Self(1);
    pub const ROBUST_IMAGE_ACCESS: Self = Self(2);
    pub const ROBUST_IMAGE_ACCESS_2: Self = Self(3);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_PIPELINE_ROBUSTNESS_IMAGE_BEHAVIOR_DEVICE_DEFAULT"),
            1 => Some("VK_PIPELINE_ROBUSTNESS_IMAGE_BEHAVIOR_DISABLED"),
            2 => Some("VK_PIPELINE_ROBUSTNESS_IMAGE_BEHAVIOR_ROBUST_IMAGE_ACCESS"),
            3 => Some("VK_PIPELINE_ROBUSTNESS_IMAGE_BEHAVIOR_ROBUST_IMAGE_ACCESS_2"),
            _ => None,
        }
    }
}
vk_enum!(VkAntiLagModeAMD);
impl VkAntiLagModeAMD {
    pub const DRIVER_CONTROL: Self = Self(0);
    pub const ON: Self = Self(1);
    pub const OFF: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ANTI_LAG_MODE_DRIVER_CONTROL_AMD"),
            1 => Some("VK_ANTI_LAG_MODE_ON_AMD"),
            2 => Some("VK_ANTI_LAG_MODE_OFF_AMD"),
            _ => None,
        }
    }
}
vk_enum!(VkAntiLagStageAMD);
impl VkAntiLagStageAMD {
    pub const INPUT: Self = Self(0);
    pub const PRESENT: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_ANTI_LAG_STAGE_INPUT_AMD"),
            1 => Some("VK_ANTI_LAG_STAGE_PRESENT_AMD"),
            _ => None,
        }
    }
}
vk_enum!(VkDescriptorMappingSourceEXT);
impl VkDescriptorMappingSourceEXT {
    pub const HEAP_WITH_CONSTANT_OFFSET: Self = Self(0);
    pub const HEAP_WITH_PUSH_INDEX: Self = Self(1);
    pub const HEAP_WITH_INDIRECT_INDEX: Self = Self(2);
    pub const HEAP_WITH_INDIRECT_INDEX_ARRAY: Self = Self(3);
    pub const RESOURCE_HEAP_DATA: Self = Self(4);
    pub const PUSH_DATA: Self = Self(5);
    pub const PUSH_ADDRESS: Self = Self(6);
    pub const INDIRECT_ADDRESS: Self = Self(7);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_CONSTANT_OFFSET_EXT"),
            1 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT"),
            2 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT"),
            3 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT"),
            4 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT"),
            5 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT"),
            6 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT"),
            7 => Some("VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT"),
            _ => None,
        }
    }
}
vk_enum!(VkColorSpaceKHR);
impl VkColorSpaceKHR {
    pub const SRGB_NONLINEAR: Self = Self(0);
    pub const COLORSPACE_SRGB_NONLINEAR: Self = Self::SRGB_NONLINEAR;
    pub const DISPLAY_P3_NONLINEAR_EXT: Self = Self(1000104001);
    pub const EXTENDED_SRGB_LINEAR_EXT: Self = Self(1000104002);
    pub const DISPLAY_P3_LINEAR_EXT: Self = Self(1000104003);
    pub const DCI_P3_NONLINEAR_EXT: Self = Self(1000104004);
    pub const BT709_LINEAR_EXT: Self = Self(1000104005);
    pub const BT709_NONLINEAR_EXT: Self = Self(1000104006);
    pub const BT2020_LINEAR_EXT: Self = Self(1000104007);
    pub const HDR10_ST2084_EXT: Self = Self(1000104008);
    pub const DOLBYVISION_EXT: Self = Self(1000104009);
    pub const HDR10_HLG_EXT: Self = Self(1000104010);
    pub const ADOBERGB_LINEAR_EXT: Self = Self(1000104011);
    pub const ADOBERGB_NONLINEAR_EXT: Self = Self(1000104012);
    pub const PASS_THROUGH_EXT: Self = Self(1000104013);
    pub const EXTENDED_SRGB_NONLINEAR_EXT: Self = Self(1000104014);
    pub const DCI_P3_LINEAR_EXT: Self = Self::DISPLAY_P3_LINEAR_EXT;
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_COLOR_SPACE_SRGB_NONLINEAR_KHR"),
            1000104001 => Some("VK_COLOR_SPACE_DISPLAY_P3_NONLINEAR_EXT"),
            1000104002 => Some("VK_COLOR_SPACE_EXTENDED_SRGB_LINEAR_EXT"),
            1000104003 => Some("VK_COLOR_SPACE_DISPLAY_P3_LINEAR_EXT"),
            1000104004 => Some("VK_COLOR_SPACE_DCI_P3_NONLINEAR_EXT"),
            1000104005 => Some("VK_COLOR_SPACE_BT709_LINEAR_EXT"),
            1000104006 => Some("VK_COLOR_SPACE_BT709_NONLINEAR_EXT"),
            1000104007 => Some("VK_COLOR_SPACE_BT2020_LINEAR_EXT"),
            1000104008 => Some("VK_COLOR_SPACE_HDR10_ST2084_EXT"),
            1000104009 => Some("VK_COLOR_SPACE_DOLBYVISION_EXT"),
            1000104010 => Some("VK_COLOR_SPACE_HDR10_HLG_EXT"),
            1000104011 => Some("VK_COLOR_SPACE_ADOBERGB_LINEAR_EXT"),
            1000104012 => Some("VK_COLOR_SPACE_ADOBERGB_NONLINEAR_EXT"),
            1000104013 => Some("VK_COLOR_SPACE_PASS_THROUGH_EXT"),
            1000104014 => Some("VK_COLOR_SPACE_EXTENDED_SRGB_NONLINEAR_EXT"),
            _ => None,
        }
    }
}
vk_enum!(VkPresentModeKHR);
impl VkPresentModeKHR {
    pub const IMMEDIATE: Self = Self(0);
    pub const MAILBOX: Self = Self(1);
    pub const FIFO: Self = Self(2);
    pub const FIFO_RELAXED: Self = Self(3);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_PRESENT_MODE_IMMEDIATE_KHR"),
            1 => Some("VK_PRESENT_MODE_MAILBOX_KHR"),
            2 => Some("VK_PRESENT_MODE_FIFO_KHR"),
            3 => Some("VK_PRESENT_MODE_FIFO_RELAXED_KHR"),
            _ => None,
        }
    }
}
vk_enum!(VkTessellationDomainOrigin);
impl VkTessellationDomainOrigin {
    pub const UPPER_LEFT: Self = Self(0);
    pub const LOWER_LEFT: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_TESSELLATION_DOMAIN_ORIGIN_UPPER_LEFT"),
            1 => Some("VK_TESSELLATION_DOMAIN_ORIGIN_LOWER_LEFT"),
            _ => None,
        }
    }
}
vk_enum!(VkSamplerYcbcrModelConversion);
impl VkSamplerYcbcrModelConversion {
    pub const RGB_IDENTITY: Self = Self(0);
    pub const YCBCR_IDENTITY: Self = Self(1);
    pub const YCBCR_709: Self = Self(2);
    pub const YCBCR_601: Self = Self(3);
    pub const YCBCR_2020: Self = Self(4);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SAMPLER_YCBCR_MODEL_CONVERSION_RGB_IDENTITY"),
            1 => Some("VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_IDENTITY"),
            2 => Some("VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_709"),
            3 => Some("VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_601"),
            4 => Some("VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_2020"),
            _ => None,
        }
    }
}
vk_enum!(VkSamplerYcbcrRange);
impl VkSamplerYcbcrRange {
    pub const ITU_FULL: Self = Self(0);
    pub const ITU_NARROW: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SAMPLER_YCBCR_RANGE_ITU_FULL"),
            1 => Some("VK_SAMPLER_YCBCR_RANGE_ITU_NARROW"),
            _ => None,
        }
    }
}
vk_enum!(VkChromaLocation);
impl VkChromaLocation {
    pub const COSITED_EVEN: Self = Self(0);
    pub const MIDPOINT: Self = Self(1);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_CHROMA_LOCATION_COSITED_EVEN"),
            1 => Some("VK_CHROMA_LOCATION_MIDPOINT"),
            _ => None,
        }
    }
}
vk_enum!(VkSamplerReductionMode);
impl VkSamplerReductionMode {
    pub const WEIGHTED_AVERAGE: Self = Self(0);
    pub const MIN: Self = Self(1);
    pub const MAX: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE"),
            1 => Some("VK_SAMPLER_REDUCTION_MODE_MIN"),
            2 => Some("VK_SAMPLER_REDUCTION_MODE_MAX"),
            _ => None,
        }
    }
}
vk_enum!(VkShaderFloatControlsIndependence);
impl VkShaderFloatControlsIndependence {
    pub const INDEPENDENCE_32_BIT_ONLY: Self = Self(0);
    pub const ALL: Self = Self(1);
    pub const NONE: Self = Self(2);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            0 => Some("VK_SHADER_FLOAT_CONTROLS_INDEPENDENCE_32_BIT_ONLY"),
            1 => Some("VK_SHADER_FLOAT_CONTROLS_INDEPENDENCE_ALL"),
            2 => Some("VK_SHADER_FLOAT_CONTROLS_INDEPENDENCE_NONE"),
            _ => None,
        }
    }
}
vk_enum!(VkVendorId);
impl VkVendorId {
    pub const KHRONOS: Self = Self(65536);
    pub const VIV: Self = Self(65537);
    pub const VSI: Self = Self(65538);
    pub const KAZAN: Self = Self(65539);
    pub const CODEPLAY: Self = Self(65540);
    pub const MESA: Self = Self(65541);
    pub const POCL: Self = Self(65542);
    pub const MOBILEYE: Self = Self(65543);
    pub const APE: Self = Self(65544);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            65536 => Some("VK_VENDOR_ID_KHRONOS"),
            65537 => Some("VK_VENDOR_ID_VIV"),
            65538 => Some("VK_VENDOR_ID_VSI"),
            65539 => Some("VK_VENDOR_ID_KAZAN"),
            65540 => Some("VK_VENDOR_ID_CODEPLAY"),
            65541 => Some("VK_VENDOR_ID_MESA"),
            65542 => Some("VK_VENDOR_ID_POCL"),
            65543 => Some("VK_VENDOR_ID_MOBILEYE"),
            65544 => Some("VK_VENDOR_ID_APE"),
            _ => None,
        }
    }
}
vk_enum!(VkDriverId);
impl VkDriverId {
    pub const AMD_PROPRIETARY: Self = Self(1);
    pub const AMD_OPEN_SOURCE: Self = Self(2);
    pub const MESA_RADV: Self = Self(3);
    pub const NVIDIA_PROPRIETARY: Self = Self(4);
    pub const INTEL_PROPRIETARY_WINDOWS: Self = Self(5);
    pub const INTEL_OPEN_SOURCE_MESA: Self = Self(6);
    pub const IMAGINATION_PROPRIETARY: Self = Self(7);
    pub const QUALCOMM_PROPRIETARY: Self = Self(8);
    pub const ARM_PROPRIETARY: Self = Self(9);
    pub const GOOGLE_SWIFTSHADER: Self = Self(10);
    pub const GGP_PROPRIETARY: Self = Self(11);
    pub const BROADCOM_PROPRIETARY: Self = Self(12);
    pub const MESA_LLVMPIPE: Self = Self(13);
    pub const MOLTENVK: Self = Self(14);
    pub const COREAVI_PROPRIETARY: Self = Self(15);
    pub const JUICE_PROPRIETARY: Self = Self(16);
    pub const VERISILICON_PROPRIETARY: Self = Self(17);
    pub const MESA_TURNIP: Self = Self(18);
    pub const MESA_V3DV: Self = Self(19);
    pub const MESA_PANVK: Self = Self(20);
    pub const SAMSUNG_PROPRIETARY: Self = Self(21);
    pub const MESA_VENUS: Self = Self(22);
    pub const MESA_DOZEN: Self = Self(23);
    pub const MESA_NVK: Self = Self(24);
    pub const IMAGINATION_OPEN_SOURCE_MESA: Self = Self(25);
    pub const MESA_HONEYKRISP: Self = Self(26);
    pub const VULKAN_SC_EMULATION_ON_VULKAN: Self = Self(27);
    pub const MESA_KOSMICKRISP: Self = Self(28);
    pub const MESA_GFXSTREAM: Self = Self(29);
    pub const APE_SOFT: Self = Self(30);
    pub const RESERVED_31: Self = Self(31);
    pub const fn name(self) -> Option<&'static str> {
        match self.0 {
            1 => Some("VK_DRIVER_ID_AMD_PROPRIETARY"),
            2 => Some("VK_DRIVER_ID_AMD_OPEN_SOURCE"),
            3 => Some("VK_DRIVER_ID_MESA_RADV"),
            4 => Some("VK_DRIVER_ID_NVIDIA_PROPRIETARY"),
            5 => Some("VK_DRIVER_ID_INTEL_PROPRIETARY_WINDOWS"),
            6 => Some("VK_DRIVER_ID_INTEL_OPEN_SOURCE_MESA"),
            7 => Some("VK_DRIVER_ID_IMAGINATION_PROPRIETARY"),
            8 => Some("VK_DRIVER_ID_QUALCOMM_PROPRIETARY"),
            9 => Some("VK_DRIVER_ID_ARM_PROPRIETARY"),
            10 => Some("VK_DRIVER_ID_GOOGLE_SWIFTSHADER"),
            11 => Some("VK_DRIVER_ID_GGP_PROPRIETARY"),
            12 => Some("VK_DRIVER_ID_BROADCOM_PROPRIETARY"),
            13 => Some("VK_DRIVER_ID_MESA_LLVMPIPE"),
            14 => Some("VK_DRIVER_ID_MOLTENVK"),
            15 => Some("VK_DRIVER_ID_COREAVI_PROPRIETARY"),
            16 => Some("VK_DRIVER_ID_JUICE_PROPRIETARY"),
            17 => Some("VK_DRIVER_ID_VERISILICON_PROPRIETARY"),
            18 => Some("VK_DRIVER_ID_MESA_TURNIP"),
            19 => Some("VK_DRIVER_ID_MESA_V3DV"),
            20 => Some("VK_DRIVER_ID_MESA_PANVK"),
            21 => Some("VK_DRIVER_ID_SAMSUNG_PROPRIETARY"),
            22 => Some("VK_DRIVER_ID_MESA_VENUS"),
            23 => Some("VK_DRIVER_ID_MESA_DOZEN"),
            24 => Some("VK_DRIVER_ID_MESA_NVK"),
            25 => Some("VK_DRIVER_ID_IMAGINATION_OPEN_SOURCE_MESA"),
            26 => Some("VK_DRIVER_ID_MESA_HONEYKRISP"),
            27 => Some("VK_DRIVER_ID_VULKAN_SC_EMULATION_ON_VULKAN"),
            28 => Some("VK_DRIVER_ID_MESA_KOSMICKRISP"),
            29 => Some("VK_DRIVER_ID_MESA_GFXSTREAM"),
            30 => Some("VK_DRIVER_ID_APE_SOFT"),
            31 => Some("VK_DRIVER_ID_RESERVED_31"),
            _ => None,
        }
    }
}
