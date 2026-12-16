//! Behaviour of the hand-written and generated API that needs no Vulkan
//! driver: version helpers, enum/bitmask newtypes, defaults, generated values.

use aion_vk_sys::*;

/// One value of each group of promoted-extension interactions (review F2).
#[test]
fn promoted_extension_interaction_bits() {
    // VK_KHR_synchronization2 + VK_EXT_mesh_shader
    assert_eq!(VkPipelineStageFlags2::TASK_SHADER_BIT_EXT.0, 1 << 19);
    assert_eq!(VkPipelineStageFlags2::MESH_SHADER_BIT_EXT.0, 1 << 20);
    // VK_KHR_synchronization2 + VK_KHR_acceleration_structure
    assert_eq!(
        VkPipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_BIT_KHR.0,
        1 << 25
    );
    assert_eq!(
        VkAccessFlags2::ACCELERATION_STRUCTURE_READ_BIT_KHR.0,
        1 << 21
    );
    assert_eq!(
        VkAccessFlags2::ACCELERATION_STRUCTURE_WRITE_BIT_KHR.0,
        1 << 22
    );
    // VK_KHR_maintenance5 + VK_KHR_acceleration_structure
    assert_eq!(
        VkBufferUsageFlags2::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_BIT_KHR.0,
        1 << 19
    );
    assert_eq!(
        VkBufferUsageFlags2::ACCELERATION_STRUCTURE_STORAGE_BIT_KHR.0,
        1 << 20
    );
    // VK_EXT_tooling_info + VK_EXT_debug_utils
    assert_eq!(VkToolPurposeFlags::DEBUG_REPORTING_BIT_EXT.0, 1 << 5);
    assert_eq!(VkToolPurposeFlags::DEBUG_MARKERS_BIT_EXT.0, 1 << 6);
}

/// VKG-04: a tagged struct embedded by value gets its own `sType`.
#[test]
fn embedded_tagged_struct_has_its_own_stype() {
    let info = VkComputePipelineCreateInfo::default();
    assert_eq!(info.sType, VkStructureType::COMPUTE_PIPELINE_CREATE_INFO);
    assert_eq!(
        info.stage.sType,
        VkStructureType::PIPELINE_SHADER_STAGE_CREATE_INFO
    );
    assert!(info.stage.pNext.is_null());
}

/// Every by-value struct member whose type needs a non-zero default, as
/// listed by the generator (`tests/generated/nested_defaults.rs`), equals that
/// type's own default.
#[test]
fn every_embedded_struct_member_uses_its_own_default() {
    let mut checked = 0;
    macro_rules! nested_default {
        ($outer:ident, $field:ident, $ty:ty) => {
            let outer = <$outer as Default>::default();
            let inner: $ty = Default::default();
            assert_eq!(
                format!("{:?}", outer.$field),
                format!("{:?}", inner),
                "{}::{}",
                stringify!($outer),
                stringify!($field)
            );
            checked += 1;
        };
    }
    include!("generated/nested_defaults.rs");
    assert!(
        checked >= 1,
        "the generator listed no embedded struct members"
    );
}

#[test]
fn version_helpers_match_the_c_macros() {
    let v = VK_MAKE_API_VERSION(0, 1, 4, 363);
    assert_eq!(v, (1 << 22) | (4 << 12) | 363);
    assert_eq!(VK_API_VERSION_VARIANT(v), 0);
    assert_eq!(VK_API_VERSION_MAJOR(v), 1);
    assert_eq!(VK_API_VERSION_MINOR(v), 4);
    assert_eq!(VK_API_VERSION_PATCH(v), 363);
    let odd = VK_MAKE_API_VERSION(7, 127, 1023, 4095);
    assert_eq!(VK_API_VERSION_VARIANT(odd), 7);
    assert_eq!(VK_API_VERSION_MAJOR(odd), 127);
    assert_eq!(VK_API_VERSION_MINOR(odd), 1023);
    assert_eq!(VK_API_VERSION_PATCH(odd), 4095);
    assert_eq!(VK_API_VERSION_1_0, 0x0040_0000);
    assert_eq!(VK_API_VERSION_1_3, 0x0040_3000);
    assert_eq!(VK_API_VERSION_1_4, 0x0040_4000);
    assert!(VK_API_VERSION_1_3 < VK_API_VERSION_1_4);
    assert_eq!(VK_HEADER_VERSION, 363);
    assert_eq!(
        VK_HEADER_VERSION_COMPLETE,
        VK_MAKE_API_VERSION(0, 1, 4, VK_HEADER_VERSION)
    );
}

#[test]
fn bitmask_operators() {
    type F = VkImageUsageFlags;
    let a = F::TRANSFER_SRC | F::SAMPLED;
    assert_eq!(a.bits(), 0x1 | 0x4);
    assert!(a.contains(F::SAMPLED));
    assert!(!a.contains(F::SAMPLED | F::STORAGE));
    assert!(a.intersects(F::SAMPLED | F::STORAGE));
    assert!(!a.intersects(F::STORAGE));
    assert_eq!(a & F::SAMPLED, F::SAMPLED);
    assert_eq!(a ^ F::SAMPLED, F::TRANSFER_SRC);
    assert_eq!((!F::empty()).bits(), u32::MAX);
    assert!(F::empty().is_empty() && F::default().is_empty());
    let mut b = F::empty();
    b |= F::STORAGE;
    b &= F::STORAGE | F::SAMPLED;
    assert_eq!(b, F::STORAGE);
    assert_eq!(format!("{b:?}"), "VkImageUsageFlags(0x8)");
    // 64-bit flags keep the high bits.
    let high = VkPipelineStageFlags2::TASK_SHADER_BIT_EXT | VkPipelineStageFlags2(1 << 40);
    assert_eq!(high.bits() >> 40, 1);
    // FlagBits is the same type as Flags.
    let bit: VkImageUsageFlagBits = F::SAMPLED;
    assert_eq!(bit, F::SAMPLED);
}

#[test]
fn enum_names_and_debug() {
    assert_eq!(VkFormat::R8G8B8A8_UNORM.0, 37);
    assert_eq!(
        VkFormat::R8G8B8A8_UNORM.name(),
        Some("VK_FORMAT_R8G8B8A8_UNORM")
    );
    assert_eq!(
        format!("{:?}", VkPresentModeKHR::FIFO),
        "VK_PRESENT_MODE_FIFO_KHR"
    );
    assert_eq!(VkResult::ERROR_OUT_OF_DATE_KHR.0, -1_000_001_004);
    // Unknown values print the type and the number.
    assert_eq!(VkFormat(0x7fff_0000).name(), None);
    assert_eq!(
        format!("{:?}", VkFormat(0x7fff_0000)),
        "VkFormat(2147418112)"
    );
    assert_eq!(VkFormat::default(), VkFormat::UNDEFINED);
}

#[test]
fn handles_are_null_by_default() {
    assert!(VkInstance::default().is_null());
    assert!(VkBuffer::default().is_null());
    assert_eq!(VkBuffer(0x1234).as_raw(), 0x1234);
    assert_eq!(<VkBuffer as VkHandle>::OBJECT_TYPE, VkObjectType::BUFFER);
    assert_eq!(format!("{:?}", VkBuffer(0x1234)), "VkBuffer(0x1234)");
}
