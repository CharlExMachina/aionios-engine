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
