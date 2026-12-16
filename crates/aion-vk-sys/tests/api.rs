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
