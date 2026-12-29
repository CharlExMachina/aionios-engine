#include <stdint.h>

typedef int32_t VkResult;
typedef struct VkDevice_T *VkDevice;
typedef struct VkAccelerationStructureCreateInfoKHR VkAccelerationStructureCreateInfoKHR;
typedef struct VkAllocationCallbacks VkAllocationCallbacks;
typedef struct VkAccelerationStructureKHR_T *VkAccelerationStructureKHR;
typedef int32_t VkAccelerationStructureBuildTypeKHR;
typedef struct VkAccelerationStructureBuildGeometryInfoKHR VkAccelerationStructureBuildGeometryInfoKHR;
typedef struct VkAccelerationStructureBuildSizesInfoKHR VkAccelerationStructureBuildSizesInfoKHR;
typedef uint64_t VkDeviceAddress;
typedef struct VkAccelerationStructureDeviceAddressInfoKHR VkAccelerationStructureDeviceAddressInfoKHR;
typedef struct VkCommandBuffer_T *VkCommandBuffer;
typedef struct VkAccelerationStructureBuildRangeInfoKHR VkAccelerationStructureBuildRangeInfoKHR;

typedef void (*Proc)(void);
extern Proc vkGetDeviceProcAddr(VkDevice, const char *);

typedef VkResult (*PFN_vkCreateAccelerationStructureKHR)(VkDevice, const VkAccelerationStructureCreateInfoKHR *, const VkAllocationCallbacks *, VkAccelerationStructureKHR *);
typedef void (*PFN_vkDestroyAccelerationStructureKHR)(VkDevice, VkAccelerationStructureKHR, const VkAllocationCallbacks *);
typedef void (*PFN_vkGetAccelerationStructureBuildSizesKHR)(VkDevice, VkAccelerationStructureBuildTypeKHR, const VkAccelerationStructureBuildGeometryInfoKHR *, const uint32_t *, VkAccelerationStructureBuildSizesInfoKHR *);
typedef VkDeviceAddress (*PFN_vkGetAccelerationStructureDeviceAddressKHR)(VkDevice, const VkAccelerationStructureDeviceAddressInfoKHR *);
typedef void (*PFN_vkCmdBuildAccelerationStructuresKHR)(VkCommandBuffer, uint32_t, const VkAccelerationStructureBuildGeometryInfoKHR *, const VkAccelerationStructureBuildRangeInfoKHR *const *);

typedef struct {
    VkDevice device;
    PFN_vkCreateAccelerationStructureKHR vkCreateAccelerationStructureKHR;
    PFN_vkDestroyAccelerationStructureKHR vkDestroyAccelerationStructureKHR;
    PFN_vkGetAccelerationStructureBuildSizesKHR vkGetAccelerationStructureBuildSizesKHR;
    PFN_vkGetAccelerationStructureDeviceAddressKHR vkGetAccelerationStructureDeviceAddressKHR;
    PFN_vkCmdBuildAccelerationStructuresKHR vkCmdBuildAccelerationStructuresKHR;
} Acceleration;

Acceleration aion_vk_rays_load(VkDevice device) {
    Acceleration table = { .device = device };
    table.vkCreateAccelerationStructureKHR = (PFN_vkCreateAccelerationStructureKHR)vkGetDeviceProcAddr(device, "vkCreateAccelerationStructureKHR");
    table.vkDestroyAccelerationStructureKHR = (PFN_vkDestroyAccelerationStructureKHR)vkGetDeviceProcAddr(device, "vkDestroyAccelerationStructureKHR");
    table.vkGetAccelerationStructureBuildSizesKHR = (PFN_vkGetAccelerationStructureBuildSizesKHR)vkGetDeviceProcAddr(device, "vkGetAccelerationStructureBuildSizesKHR");
    table.vkGetAccelerationStructureDeviceAddressKHR = (PFN_vkGetAccelerationStructureDeviceAddressKHR)vkGetDeviceProcAddr(device, "vkGetAccelerationStructureDeviceAddressKHR");
    table.vkCmdBuildAccelerationStructuresKHR = (PFN_vkCmdBuildAccelerationStructuresKHR)vkGetDeviceProcAddr(device, "vkCmdBuildAccelerationStructuresKHR");
    if (!table.vkCreateAccelerationStructureKHR ||
        !table.vkDestroyAccelerationStructureKHR ||
        !table.vkGetAccelerationStructureBuildSizesKHR ||
        !table.vkGetAccelerationStructureDeviceAddressKHR ||
        !table.vkCmdBuildAccelerationStructuresKHR) return (Acceleration){0};
    return table;
}

VkResult aion_vk_rays_create_acceleration_structure(const Acceleration *table, const VkAccelerationStructureCreateInfoKHR * pCreateInfo, const VkAllocationCallbacks * pAllocator, VkAccelerationStructureKHR * pAccelerationStructure) {
    return table->vkCreateAccelerationStructureKHR(table->device, pCreateInfo, pAllocator, pAccelerationStructure);
}

void aion_vk_rays_destroy_acceleration_structure(const Acceleration *table, VkAccelerationStructureKHR accelerationStructure, const VkAllocationCallbacks * pAllocator) {
    table->vkDestroyAccelerationStructureKHR(table->device, accelerationStructure, pAllocator);
}

void aion_vk_rays_get_acceleration_structure_build_sizes(const Acceleration *table, VkAccelerationStructureBuildTypeKHR buildType, const VkAccelerationStructureBuildGeometryInfoKHR * pBuildInfo, const uint32_t * pMaxPrimitiveCounts, VkAccelerationStructureBuildSizesInfoKHR * pSizeInfo) {
    table->vkGetAccelerationStructureBuildSizesKHR(table->device, buildType, pBuildInfo, pMaxPrimitiveCounts, pSizeInfo);
}

VkDeviceAddress aion_vk_rays_get_acceleration_structure_device_address(const Acceleration *table, const VkAccelerationStructureDeviceAddressInfoKHR * pInfo) {
    return table->vkGetAccelerationStructureDeviceAddressKHR(table->device, pInfo);
}

void aion_vk_rays_cmd_build_acceleration_structures(const Acceleration *table, VkCommandBuffer commandBuffer, uint32_t infoCount, const VkAccelerationStructureBuildGeometryInfoKHR * pInfos, const VkAccelerationStructureBuildRangeInfoKHR *const * ppBuildRangeInfos) {
    table->vkCmdBuildAccelerationStructuresKHR(commandBuffer, infoCount, pInfos, ppBuildRangeInfos);
}
