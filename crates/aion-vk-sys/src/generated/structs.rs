use crate::*;

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBaseOutStructure {
    pub sType: VkStructureType,
    pub pNext: *mut VkBaseOutStructure,
}
vk_zeroed_default!(VkBaseOutStructure);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBaseInStructure {
    pub sType: VkStructureType,
    pub pNext: *const VkBaseInStructure,
}
vk_zeroed_default!(VkBaseInStructure);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkOffset2D {
    pub x: i32,
    pub y: i32,
}
vk_zeroed_default!(VkOffset2D);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkOffset3D {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}
vk_zeroed_default!(VkOffset3D);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExtent2D {
    pub width: u32,
    pub height: u32,
}
vk_zeroed_default!(VkExtent2D);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExtent3D {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
}
vk_zeroed_default!(VkExtent3D);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkViewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub minDepth: f32,
    pub maxDepth: f32,
}
vk_zeroed_default!(VkViewport);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRect2D {
    pub offset: VkOffset2D,
    pub extent: VkExtent2D,
}
vk_zeroed_default!(VkRect2D);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkClearRect {
    pub rect: VkRect2D,
    pub baseArrayLayer: u32,
    pub layerCount: u32,
}
vk_zeroed_default!(VkClearRect);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkComponentMapping {
    pub r: VkComponentSwizzle,
    pub g: VkComponentSwizzle,
    pub b: VkComponentSwizzle,
    pub a: VkComponentSwizzle,
}
vk_zeroed_default!(VkComponentMapping);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceProperties {
    pub apiVersion: u32,
    pub driverVersion: u32,
    pub vendorID: u32,
    pub deviceID: u32,
    pub deviceType: VkPhysicalDeviceType,
    pub deviceName: [c_char; VK_MAX_PHYSICAL_DEVICE_NAME_SIZE as usize],
    pub pipelineCacheUUID: [u8; VK_UUID_SIZE as usize],
    pub limits: VkPhysicalDeviceLimits,
    pub sparseProperties: VkPhysicalDeviceSparseProperties,
}
vk_zeroed_default!(VkPhysicalDeviceProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExtensionProperties {
    pub extensionName: [c_char; VK_MAX_EXTENSION_NAME_SIZE as usize],
    pub specVersion: u32,
}
vk_zeroed_default!(VkExtensionProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkLayerProperties {
    pub layerName: [c_char; VK_MAX_EXTENSION_NAME_SIZE as usize],
    pub specVersion: u32,
    pub implementationVersion: u32,
    pub description: [c_char; VK_MAX_DESCRIPTION_SIZE as usize],
}
vk_zeroed_default!(VkLayerProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkApplicationInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pApplicationName: *const c_char,
    pub applicationVersion: u32,
    pub pEngineName: *const c_char,
    pub engineVersion: u32,
    pub apiVersion: u32,
}
vk_tagged!(VkApplicationInfo, VkStructureType::APPLICATION_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAllocationCallbacks {
    pub pUserData: *mut c_void,
    pub pfnAllocation: Option<PFN_vkAllocationFunction>,
    pub pfnReallocation: Option<PFN_vkReallocationFunction>,
    pub pfnFree: Option<PFN_vkFreeFunction>,
    pub pfnInternalAllocation: Option<PFN_vkInternalAllocationNotification>,
    pub pfnInternalFree: Option<PFN_vkInternalFreeNotification>,
}
vk_zeroed_default!(VkAllocationCallbacks);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceQueueCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDeviceQueueCreateFlags,
    pub queueFamilyIndex: u32,
    pub queueCount: u32,
    pub pQueuePriorities: *const f32,
}
vk_tagged!(VkDeviceQueueCreateInfo, VkStructureType::DEVICE_QUEUE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDeviceCreateFlags,
    pub queueCreateInfoCount: u32,
    pub pQueueCreateInfos: *const VkDeviceQueueCreateInfo,
    pub enabledLayerCount: u32,
    pub ppEnabledLayerNames: *const *const c_char,
    pub enabledExtensionCount: u32,
    pub ppEnabledExtensionNames: *const *const c_char,
    pub pEnabledFeatures: *const VkPhysicalDeviceFeatures,
}
vk_tagged!(VkDeviceCreateInfo, VkStructureType::DEVICE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkInstanceCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkInstanceCreateFlags,
    pub pApplicationInfo: *const VkApplicationInfo,
    pub enabledLayerCount: u32,
    pub ppEnabledLayerNames: *const *const c_char,
    pub enabledExtensionCount: u32,
    pub ppEnabledExtensionNames: *const *const c_char,
}
vk_tagged!(VkInstanceCreateInfo, VkStructureType::INSTANCE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkQueueFamilyProperties {
    pub queueFlags: VkQueueFlags,
    pub queueCount: u32,
    pub timestampValidBits: u32,
    pub minImageTransferGranularity: VkExtent3D,
}
vk_zeroed_default!(VkQueueFamilyProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMemoryProperties {
    pub memoryTypeCount: u32,
    pub memoryTypes: [VkMemoryType; VK_MAX_MEMORY_TYPES as usize],
    pub memoryHeapCount: u32,
    pub memoryHeaps: [VkMemoryHeap; VK_MAX_MEMORY_HEAPS as usize],
}
vk_zeroed_default!(VkPhysicalDeviceMemoryProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub allocationSize: VkDeviceSize,
    pub memoryTypeIndex: u32,
}
vk_tagged!(VkMemoryAllocateInfo, VkStructureType::MEMORY_ALLOCATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryRequirements {
    pub size: VkDeviceSize,
    pub alignment: VkDeviceSize,
    pub memoryTypeBits: u32,
}
vk_zeroed_default!(VkMemoryRequirements);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageFormatProperties {
    pub aspectMask: VkImageAspectFlags,
    pub imageGranularity: VkExtent3D,
    pub flags: VkSparseImageFormatFlags,
}
vk_zeroed_default!(VkSparseImageFormatProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageMemoryRequirements {
    pub formatProperties: VkSparseImageFormatProperties,
    pub imageMipTailFirstLod: u32,
    pub imageMipTailSize: VkDeviceSize,
    pub imageMipTailOffset: VkDeviceSize,
    pub imageMipTailStride: VkDeviceSize,
}
vk_zeroed_default!(VkSparseImageMemoryRequirements);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryType {
    pub propertyFlags: VkMemoryPropertyFlags,
    pub heapIndex: u32,
}
vk_zeroed_default!(VkMemoryType);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryHeap {
    pub size: VkDeviceSize,
    pub flags: VkMemoryHeapFlags,
}
vk_zeroed_default!(VkMemoryHeap);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMappedMemoryRange {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub memory: VkDeviceMemory,
    pub offset: VkDeviceSize,
    pub size: VkDeviceSize,
}
vk_tagged!(VkMappedMemoryRange, VkStructureType::MAPPED_MEMORY_RANGE);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFormatProperties {
    pub linearTilingFeatures: VkFormatFeatureFlags,
    pub optimalTilingFeatures: VkFormatFeatureFlags,
    pub bufferFeatures: VkFormatFeatureFlags,
}
vk_zeroed_default!(VkFormatProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageFormatProperties {
    pub maxExtent: VkExtent3D,
    pub maxMipLevels: u32,
    pub maxArrayLayers: u32,
    pub sampleCounts: VkSampleCountFlags,
    pub maxResourceSize: VkDeviceSize,
}
vk_zeroed_default!(VkImageFormatProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorBufferInfo {
    pub buffer: VkBuffer,
    pub offset: VkDeviceSize,
    pub range: VkDeviceSize,
}
vk_zeroed_default!(VkDescriptorBufferInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorImageInfo {
    pub sampler: VkSampler,
    pub imageView: VkImageView,
    pub imageLayout: VkImageLayout,
}
vk_zeroed_default!(VkDescriptorImageInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkWriteDescriptorSet {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub dstSet: VkDescriptorSet,
    pub dstBinding: u32,
    pub dstArrayElement: u32,
    pub descriptorCount: u32,
    pub descriptorType: VkDescriptorType,
    pub pImageInfo: *const VkDescriptorImageInfo,
    pub pBufferInfo: *const VkDescriptorBufferInfo,
    pub pTexelBufferView: *const VkBufferView,
}
vk_tagged!(VkWriteDescriptorSet, VkStructureType::WRITE_DESCRIPTOR_SET);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyDescriptorSet {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcSet: VkDescriptorSet,
    pub srcBinding: u32,
    pub srcArrayElement: u32,
    pub dstSet: VkDescriptorSet,
    pub dstBinding: u32,
    pub dstArrayElement: u32,
    pub descriptorCount: u32,
}
vk_tagged!(VkCopyDescriptorSet, VkStructureType::COPY_DESCRIPTOR_SET);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferUsageFlags2CreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub usage: VkBufferUsageFlags2,
}
vk_tagged!(VkBufferUsageFlags2CreateInfo, VkStructureType::BUFFER_USAGE_FLAGS_2_CREATE_INFO);
vk_extends!(VkBufferUsageFlags2CreateInfo, VkBufferViewCreateInfo);
vk_extends!(VkBufferUsageFlags2CreateInfo, VkBufferCreateInfo);
vk_extends!(VkBufferUsageFlags2CreateInfo, VkPhysicalDeviceExternalBufferInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkBufferCreateFlags,
    pub size: VkDeviceSize,
    pub usage: VkBufferUsageFlags,
    pub sharingMode: VkSharingMode,
    pub queueFamilyIndexCount: u32,
    pub pQueueFamilyIndices: *const u32,
}
vk_tagged!(VkBufferCreateInfo, VkStructureType::BUFFER_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferViewCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkBufferViewCreateFlags,
    pub buffer: VkBuffer,
    pub format: VkFormat,
    pub offset: VkDeviceSize,
    pub range: VkDeviceSize,
}
vk_tagged!(VkBufferViewCreateInfo, VkStructureType::BUFFER_VIEW_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageSubresource {
    pub aspectMask: VkImageAspectFlags,
    pub mipLevel: u32,
    pub arrayLayer: u32,
}
vk_zeroed_default!(VkImageSubresource);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageSubresourceLayers {
    pub aspectMask: VkImageAspectFlags,
    pub mipLevel: u32,
    pub baseArrayLayer: u32,
    pub layerCount: u32,
}
vk_zeroed_default!(VkImageSubresourceLayers);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageSubresourceRange {
    pub aspectMask: VkImageAspectFlags,
    pub baseMipLevel: u32,
    pub levelCount: u32,
    pub baseArrayLayer: u32,
    pub layerCount: u32,
}
vk_zeroed_default!(VkImageSubresourceRange);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryBarrier {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcAccessMask: VkAccessFlags,
    pub dstAccessMask: VkAccessFlags,
}
vk_tagged!(VkMemoryBarrier, VkStructureType::MEMORY_BARRIER);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferMemoryBarrier {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcAccessMask: VkAccessFlags,
    pub dstAccessMask: VkAccessFlags,
    pub srcQueueFamilyIndex: u32,
    pub dstQueueFamilyIndex: u32,
    pub buffer: VkBuffer,
    pub offset: VkDeviceSize,
    pub size: VkDeviceSize,
}
vk_tagged!(VkBufferMemoryBarrier, VkStructureType::BUFFER_MEMORY_BARRIER);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageMemoryBarrier {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcAccessMask: VkAccessFlags,
    pub dstAccessMask: VkAccessFlags,
    pub oldLayout: VkImageLayout,
    pub newLayout: VkImageLayout,
    pub srcQueueFamilyIndex: u32,
    pub dstQueueFamilyIndex: u32,
    pub image: VkImage,
    pub subresourceRange: VkImageSubresourceRange,
}
vk_tagged!(VkImageMemoryBarrier, VkStructureType::IMAGE_MEMORY_BARRIER);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkImageCreateFlags,
    pub imageType: VkImageType,
    pub format: VkFormat,
    pub extent: VkExtent3D,
    pub mipLevels: u32,
    pub arrayLayers: u32,
    pub samples: VkSampleCountFlagBits,
    pub tiling: VkImageTiling,
    pub usage: VkImageUsageFlags,
    pub sharingMode: VkSharingMode,
    pub queueFamilyIndexCount: u32,
    pub pQueueFamilyIndices: *const u32,
    pub initialLayout: VkImageLayout,
}
vk_tagged!(VkImageCreateInfo, VkStructureType::IMAGE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubresourceLayout {
    pub offset: VkDeviceSize,
    pub size: VkDeviceSize,
    pub rowPitch: VkDeviceSize,
    pub arrayPitch: VkDeviceSize,
    pub depthPitch: VkDeviceSize,
}
vk_zeroed_default!(VkSubresourceLayout);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageViewCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkImageViewCreateFlags,
    pub image: VkImage,
    pub viewType: VkImageViewType,
    pub format: VkFormat,
    pub components: VkComponentMapping,
    pub subresourceRange: VkImageSubresourceRange,
}
vk_tagged!(VkImageViewCreateInfo, VkStructureType::IMAGE_VIEW_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferCopy {
    pub srcOffset: VkDeviceSize,
    pub dstOffset: VkDeviceSize,
    pub size: VkDeviceSize,
}
vk_zeroed_default!(VkBufferCopy);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseMemoryBind {
    pub resourceOffset: VkDeviceSize,
    pub size: VkDeviceSize,
    pub memory: VkDeviceMemory,
    pub memoryOffset: VkDeviceSize,
    pub flags: VkSparseMemoryBindFlags,
}
vk_zeroed_default!(VkSparseMemoryBind);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageMemoryBind {
    pub subresource: VkImageSubresource,
    pub offset: VkOffset3D,
    pub extent: VkExtent3D,
    pub memory: VkDeviceMemory,
    pub memoryOffset: VkDeviceSize,
    pub flags: VkSparseMemoryBindFlags,
}
vk_zeroed_default!(VkSparseImageMemoryBind);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseBufferMemoryBindInfo {
    pub buffer: VkBuffer,
    pub bindCount: u32,
    pub pBinds: *const VkSparseMemoryBind,
}
vk_zeroed_default!(VkSparseBufferMemoryBindInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageOpaqueMemoryBindInfo {
    pub image: VkImage,
    pub bindCount: u32,
    pub pBinds: *const VkSparseMemoryBind,
}
vk_zeroed_default!(VkSparseImageOpaqueMemoryBindInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageMemoryBindInfo {
    pub image: VkImage,
    pub bindCount: u32,
    pub pBinds: *const VkSparseImageMemoryBind,
}
vk_zeroed_default!(VkSparseImageMemoryBindInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindSparseInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub waitSemaphoreCount: u32,
    pub pWaitSemaphores: *const VkSemaphore,
    pub bufferBindCount: u32,
    pub pBufferBinds: *const VkSparseBufferMemoryBindInfo,
    pub imageOpaqueBindCount: u32,
    pub pImageOpaqueBinds: *const VkSparseImageOpaqueMemoryBindInfo,
    pub imageBindCount: u32,
    pub pImageBinds: *const VkSparseImageMemoryBindInfo,
    pub signalSemaphoreCount: u32,
    pub pSignalSemaphores: *const VkSemaphore,
}
vk_tagged!(VkBindSparseInfo, VkStructureType::BIND_SPARSE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageCopy {
    pub srcSubresource: VkImageSubresourceLayers,
    pub srcOffset: VkOffset3D,
    pub dstSubresource: VkImageSubresourceLayers,
    pub dstOffset: VkOffset3D,
    pub extent: VkExtent3D,
}
vk_zeroed_default!(VkImageCopy);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageBlit {
    pub srcSubresource: VkImageSubresourceLayers,
    pub srcOffsets: [VkOffset3D; 2],
    pub dstSubresource: VkImageSubresourceLayers,
    pub dstOffsets: [VkOffset3D; 2],
}
vk_zeroed_default!(VkImageBlit);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferImageCopy {
    pub bufferOffset: VkDeviceSize,
    pub bufferRowLength: u32,
    pub bufferImageHeight: u32,
    pub imageSubresource: VkImageSubresourceLayers,
    pub imageOffset: VkOffset3D,
    pub imageExtent: VkExtent3D,
}
vk_zeroed_default!(VkBufferImageCopy);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageResolve {
    pub srcSubresource: VkImageSubresourceLayers,
    pub srcOffset: VkOffset3D,
    pub dstSubresource: VkImageSubresourceLayers,
    pub dstOffset: VkOffset3D,
    pub extent: VkExtent3D,
}
vk_zeroed_default!(VkImageResolve);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkShaderModuleCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkShaderModuleCreateFlags,
    pub codeSize: usize,
    pub pCode: *const u32,
}
vk_tagged!(VkShaderModuleCreateInfo, VkStructureType::SHADER_MODULE_CREATE_INFO);
vk_extends!(VkShaderModuleCreateInfo, VkPipelineShaderStageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetLayoutBinding {
    pub binding: u32,
    pub descriptorType: VkDescriptorType,
    pub descriptorCount: u32,
    pub stageFlags: VkShaderStageFlags,
    pub pImmutableSamplers: *const VkSampler,
}
vk_zeroed_default!(VkDescriptorSetLayoutBinding);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetLayoutCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDescriptorSetLayoutCreateFlags,
    pub bindingCount: u32,
    pub pBindings: *const VkDescriptorSetLayoutBinding,
}
vk_tagged!(VkDescriptorSetLayoutCreateInfo, VkStructureType::DESCRIPTOR_SET_LAYOUT_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorPoolSize {
    pub r#type: VkDescriptorType,
    pub descriptorCount: u32,
}
vk_zeroed_default!(VkDescriptorPoolSize);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorPoolCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDescriptorPoolCreateFlags,
    pub maxSets: u32,
    pub poolSizeCount: u32,
    pub pPoolSizes: *const VkDescriptorPoolSize,
}
vk_tagged!(VkDescriptorPoolCreateInfo, VkStructureType::DESCRIPTOR_POOL_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub descriptorPool: VkDescriptorPool,
    pub descriptorSetCount: u32,
    pub pSetLayouts: *const VkDescriptorSetLayout,
}
vk_tagged!(VkDescriptorSetAllocateInfo, VkStructureType::DESCRIPTOR_SET_ALLOCATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSpecializationMapEntry {
    pub constantID: u32,
    pub offset: u32,
    pub size: usize,
}
vk_zeroed_default!(VkSpecializationMapEntry);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSpecializationInfo {
    pub mapEntryCount: u32,
    pub pMapEntries: *const VkSpecializationMapEntry,
    pub dataSize: usize,
    pub pData: *const c_void,
}
vk_zeroed_default!(VkSpecializationInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineShaderStageCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineShaderStageCreateFlags,
    pub stage: VkShaderStageFlagBits,
    pub module: VkShaderModule,
    pub pName: *const c_char,
    pub pSpecializationInfo: *const VkSpecializationInfo,
}
vk_tagged!(VkPipelineShaderStageCreateInfo, VkStructureType::PIPELINE_SHADER_STAGE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkComputePipelineCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineCreateFlags,
    pub stage: VkPipelineShaderStageCreateInfo,
    pub layout: VkPipelineLayout,
    pub basePipelineHandle: VkPipeline,
    pub basePipelineIndex: i32,
}
vk_tagged!(VkComputePipelineCreateInfo, VkStructureType::COMPUTE_PIPELINE_CREATE_INFO; stage = Default::default());
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineCreateFlags2CreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineCreateFlags2,
}
vk_tagged!(VkPipelineCreateFlags2CreateInfo, VkStructureType::PIPELINE_CREATE_FLAGS_2_CREATE_INFO);
vk_extends!(VkPipelineCreateFlags2CreateInfo, VkComputePipelineCreateInfo);
vk_extends!(VkPipelineCreateFlags2CreateInfo, VkGraphicsPipelineCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkVertexInputBindingDescription {
    pub binding: u32,
    pub stride: u32,
    pub inputRate: VkVertexInputRate,
}
vk_zeroed_default!(VkVertexInputBindingDescription);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkVertexInputAttributeDescription {
    pub location: u32,
    pub binding: u32,
    pub format: VkFormat,
    pub offset: u32,
}
vk_zeroed_default!(VkVertexInputAttributeDescription);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineVertexInputStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineVertexInputStateCreateFlags,
    pub vertexBindingDescriptionCount: u32,
    pub pVertexBindingDescriptions: *const VkVertexInputBindingDescription,
    pub vertexAttributeDescriptionCount: u32,
    pub pVertexAttributeDescriptions: *const VkVertexInputAttributeDescription,
}
vk_tagged!(VkPipelineVertexInputStateCreateInfo, VkStructureType::PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineInputAssemblyStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineInputAssemblyStateCreateFlags,
    pub topology: VkPrimitiveTopology,
    pub primitiveRestartEnable: VkBool32,
}
vk_tagged!(VkPipelineInputAssemblyStateCreateInfo, VkStructureType::PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineTessellationStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineTessellationStateCreateFlags,
    pub patchControlPoints: u32,
}
vk_tagged!(VkPipelineTessellationStateCreateInfo, VkStructureType::PIPELINE_TESSELLATION_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineViewportStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineViewportStateCreateFlags,
    pub viewportCount: u32,
    pub pViewports: *const VkViewport,
    pub scissorCount: u32,
    pub pScissors: *const VkRect2D,
}
vk_tagged!(VkPipelineViewportStateCreateInfo, VkStructureType::PIPELINE_VIEWPORT_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineRasterizationStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineRasterizationStateCreateFlags,
    pub depthClampEnable: VkBool32,
    pub rasterizerDiscardEnable: VkBool32,
    pub polygonMode: VkPolygonMode,
    pub cullMode: VkCullModeFlags,
    pub frontFace: VkFrontFace,
    pub depthBiasEnable: VkBool32,
    pub depthBiasConstantFactor: f32,
    pub depthBiasClamp: f32,
    pub depthBiasSlopeFactor: f32,
    pub lineWidth: f32,
}
vk_tagged!(VkPipelineRasterizationStateCreateInfo, VkStructureType::PIPELINE_RASTERIZATION_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineMultisampleStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineMultisampleStateCreateFlags,
    pub rasterizationSamples: VkSampleCountFlagBits,
    pub sampleShadingEnable: VkBool32,
    pub minSampleShading: f32,
    pub pSampleMask: *const VkSampleMask,
    pub alphaToCoverageEnable: VkBool32,
    pub alphaToOneEnable: VkBool32,
}
vk_tagged!(VkPipelineMultisampleStateCreateInfo, VkStructureType::PIPELINE_MULTISAMPLE_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineColorBlendAttachmentState {
    pub blendEnable: VkBool32,
    pub srcColorBlendFactor: VkBlendFactor,
    pub dstColorBlendFactor: VkBlendFactor,
    pub colorBlendOp: VkBlendOp,
    pub srcAlphaBlendFactor: VkBlendFactor,
    pub dstAlphaBlendFactor: VkBlendFactor,
    pub alphaBlendOp: VkBlendOp,
    pub colorWriteMask: VkColorComponentFlags,
}
vk_zeroed_default!(VkPipelineColorBlendAttachmentState);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineColorBlendStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineColorBlendStateCreateFlags,
    pub logicOpEnable: VkBool32,
    pub logicOp: VkLogicOp,
    pub attachmentCount: u32,
    pub pAttachments: *const VkPipelineColorBlendAttachmentState,
    pub blendConstants: [f32; 4],
}
vk_tagged!(VkPipelineColorBlendStateCreateInfo, VkStructureType::PIPELINE_COLOR_BLEND_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineDynamicStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineDynamicStateCreateFlags,
    pub dynamicStateCount: u32,
    pub pDynamicStates: *const VkDynamicState,
}
vk_tagged!(VkPipelineDynamicStateCreateInfo, VkStructureType::PIPELINE_DYNAMIC_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkStencilOpState {
    pub failOp: VkStencilOp,
    pub passOp: VkStencilOp,
    pub depthFailOp: VkStencilOp,
    pub compareOp: VkCompareOp,
    pub compareMask: u32,
    pub writeMask: u32,
    pub reference: u32,
}
vk_zeroed_default!(VkStencilOpState);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineDepthStencilStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineDepthStencilStateCreateFlags,
    pub depthTestEnable: VkBool32,
    pub depthWriteEnable: VkBool32,
    pub depthCompareOp: VkCompareOp,
    pub depthBoundsTestEnable: VkBool32,
    pub stencilTestEnable: VkBool32,
    pub front: VkStencilOpState,
    pub back: VkStencilOpState,
    pub minDepthBounds: f32,
    pub maxDepthBounds: f32,
}
vk_tagged!(VkPipelineDepthStencilStateCreateInfo, VkStructureType::PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkGraphicsPipelineCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineCreateFlags,
    pub stageCount: u32,
    pub pStages: *const VkPipelineShaderStageCreateInfo,
    pub pVertexInputState: *const VkPipelineVertexInputStateCreateInfo,
    pub pInputAssemblyState: *const VkPipelineInputAssemblyStateCreateInfo,
    pub pTessellationState: *const VkPipelineTessellationStateCreateInfo,
    pub pViewportState: *const VkPipelineViewportStateCreateInfo,
    pub pRasterizationState: *const VkPipelineRasterizationStateCreateInfo,
    pub pMultisampleState: *const VkPipelineMultisampleStateCreateInfo,
    pub pDepthStencilState: *const VkPipelineDepthStencilStateCreateInfo,
    pub pColorBlendState: *const VkPipelineColorBlendStateCreateInfo,
    pub pDynamicState: *const VkPipelineDynamicStateCreateInfo,
    pub layout: VkPipelineLayout,
    pub renderPass: VkRenderPass,
    pub subpass: u32,
    pub basePipelineHandle: VkPipeline,
    pub basePipelineIndex: i32,
}
vk_tagged!(VkGraphicsPipelineCreateInfo, VkStructureType::GRAPHICS_PIPELINE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineCacheCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineCacheCreateFlags,
    pub initialDataSize: usize,
    pub pInitialData: *const c_void,
}
vk_tagged!(VkPipelineCacheCreateInfo, VkStructureType::PIPELINE_CACHE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineCacheHeaderVersionOne {
    pub headerSize: u32,
    pub headerVersion: VkPipelineCacheHeaderVersion,
    pub vendorID: u32,
    pub deviceID: u32,
    pub pipelineCacheUUID: [u8; VK_UUID_SIZE as usize],
}
vk_zeroed_default!(VkPipelineCacheHeaderVersionOne);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPushConstantRange {
    pub stageFlags: VkShaderStageFlags,
    pub offset: u32,
    pub size: u32,
}
vk_zeroed_default!(VkPushConstantRange);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pKeysAndDataInfo: *const VkPipelineBinaryKeysAndDataKHR,
    pub pipeline: VkPipeline,
    pub pPipelineCreateInfo: *const VkPipelineCreateInfoKHR,
}
vk_tagged!(VkPipelineBinaryCreateInfoKHR, VkStructureType::PIPELINE_BINARY_CREATE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryHandlesInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pipelineBinaryCount: u32,
    pub pPipelineBinaries: *mut VkPipelineBinaryKHR,
}
vk_tagged!(VkPipelineBinaryHandlesInfoKHR, VkStructureType::PIPELINE_BINARY_HANDLES_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryDataKHR {
    pub dataSize: usize,
    pub pData: *mut c_void,
}
vk_zeroed_default!(VkPipelineBinaryDataKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryKeysAndDataKHR {
    pub binaryCount: u32,
    pub pPipelineBinaryKeys: *const VkPipelineBinaryKeyKHR,
    pub pPipelineBinaryData: *const VkPipelineBinaryDataKHR,
}
vk_zeroed_default!(VkPipelineBinaryKeysAndDataKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryKeyKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub keySize: u32,
    pub key: [u8; VK_MAX_PIPELINE_BINARY_KEY_SIZE_KHR as usize],
}
vk_tagged!(VkPipelineBinaryKeyKHR, VkStructureType::PIPELINE_BINARY_KEY_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub binaryCount: u32,
    pub pPipelineBinaries: *const VkPipelineBinaryKHR,
}
vk_tagged!(VkPipelineBinaryInfoKHR, VkStructureType::PIPELINE_BINARY_INFO_KHR);
vk_extends!(VkPipelineBinaryInfoKHR, VkGraphicsPipelineCreateInfo);
vk_extends!(VkPipelineBinaryInfoKHR, VkComputePipelineCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkReleaseCapturedPipelineDataInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipeline: VkPipeline,
}
vk_tagged!(VkReleaseCapturedPipelineDataInfoKHR, VkStructureType::RELEASE_CAPTURED_PIPELINE_DATA_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineBinaryDataInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipelineBinary: VkPipelineBinaryKHR,
}
vk_tagged!(VkPipelineBinaryDataInfoKHR, VkStructureType::PIPELINE_BINARY_DATA_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
}
vk_tagged!(VkPipelineCreateInfoKHR, VkStructureType::PIPELINE_CREATE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineLayoutCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPipelineLayoutCreateFlags,
    pub setLayoutCount: u32,
    pub pSetLayouts: *const VkDescriptorSetLayout,
    pub pushConstantRangeCount: u32,
    pub pPushConstantRanges: *const VkPushConstantRange,
}
vk_tagged!(VkPipelineLayoutCreateInfo, VkStructureType::PIPELINE_LAYOUT_CREATE_INFO);
vk_extends!(VkPipelineLayoutCreateInfo, VkBindDescriptorSetsInfo);
vk_extends!(VkPipelineLayoutCreateInfo, VkPushConstantsInfo);
vk_extends!(VkPipelineLayoutCreateInfo, VkPushDescriptorSetInfo);
vk_extends!(VkPipelineLayoutCreateInfo, VkPushDescriptorSetWithTemplateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSamplerCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkSamplerCreateFlags,
    pub magFilter: VkFilter,
    pub minFilter: VkFilter,
    pub mipmapMode: VkSamplerMipmapMode,
    pub addressModeU: VkSamplerAddressMode,
    pub addressModeV: VkSamplerAddressMode,
    pub addressModeW: VkSamplerAddressMode,
    pub mipLodBias: f32,
    pub anisotropyEnable: VkBool32,
    pub maxAnisotropy: f32,
    pub compareEnable: VkBool32,
    pub compareOp: VkCompareOp,
    pub minLod: f32,
    pub maxLod: f32,
    pub borderColor: VkBorderColor,
    pub unnormalizedCoordinates: VkBool32,
}
vk_tagged!(VkSamplerCreateInfo, VkStructureType::SAMPLER_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandPoolCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkCommandPoolCreateFlags,
    pub queueFamilyIndex: u32,
}
vk_tagged!(VkCommandPoolCreateInfo, VkStructureType::COMMAND_POOL_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandBufferAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub commandPool: VkCommandPool,
    pub level: VkCommandBufferLevel,
    pub commandBufferCount: u32,
}
vk_tagged!(VkCommandBufferAllocateInfo, VkStructureType::COMMAND_BUFFER_ALLOCATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandBufferInheritanceInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub renderPass: VkRenderPass,
    pub subpass: u32,
    pub framebuffer: VkFramebuffer,
    pub occlusionQueryEnable: VkBool32,
    pub queryFlags: VkQueryControlFlags,
    pub pipelineStatistics: VkQueryPipelineStatisticFlags,
}
vk_tagged!(VkCommandBufferInheritanceInfo, VkStructureType::COMMAND_BUFFER_INHERITANCE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandBufferBeginInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkCommandBufferUsageFlags,
    pub pInheritanceInfo: *const VkCommandBufferInheritanceInfo,
}
vk_tagged!(VkCommandBufferBeginInfo, VkStructureType::COMMAND_BUFFER_BEGIN_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderPassBeginInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub renderPass: VkRenderPass,
    pub framebuffer: VkFramebuffer,
    pub renderArea: VkRect2D,
    pub clearValueCount: u32,
    pub pClearValues: *const VkClearValue,
}
vk_tagged!(VkRenderPassBeginInfo, VkStructureType::RENDER_PASS_BEGIN_INFO);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkClearColorValue {
    pub float32: [f32; 4],
    pub int32: [i32; 4],
    pub uint32: [u32; 4],
}
vk_union_debug!(VkClearColorValue);
vk_zeroed_default!(VkClearColorValue);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkClearDepthStencilValue {
    pub depth: f32,
    pub stencil: u32,
}
vk_zeroed_default!(VkClearDepthStencilValue);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkClearValue {
    pub color: VkClearColorValue,
    pub depthStencil: VkClearDepthStencilValue,
}
vk_union_debug!(VkClearValue);
vk_zeroed_default!(VkClearValue);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkClearAttachment {
    pub aspectMask: VkImageAspectFlags,
    pub colorAttachment: u32,
    pub clearValue: VkClearValue,
}
vk_zeroed_default!(VkClearAttachment);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAttachmentDescription {
    pub flags: VkAttachmentDescriptionFlags,
    pub format: VkFormat,
    pub samples: VkSampleCountFlagBits,
    pub loadOp: VkAttachmentLoadOp,
    pub storeOp: VkAttachmentStoreOp,
    pub stencilLoadOp: VkAttachmentLoadOp,
    pub stencilStoreOp: VkAttachmentStoreOp,
    pub initialLayout: VkImageLayout,
    pub finalLayout: VkImageLayout,
}
vk_zeroed_default!(VkAttachmentDescription);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAttachmentReference {
    pub attachment: u32,
    pub layout: VkImageLayout,
}
vk_zeroed_default!(VkAttachmentReference);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassDescription {
    pub flags: VkSubpassDescriptionFlags,
    pub pipelineBindPoint: VkPipelineBindPoint,
    pub inputAttachmentCount: u32,
    pub pInputAttachments: *const VkAttachmentReference,
    pub colorAttachmentCount: u32,
    pub pColorAttachments: *const VkAttachmentReference,
    pub pResolveAttachments: *const VkAttachmentReference,
    pub pDepthStencilAttachment: *const VkAttachmentReference,
    pub preserveAttachmentCount: u32,
    pub pPreserveAttachments: *const u32,
}
vk_zeroed_default!(VkSubpassDescription);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassDependency {
    pub srcSubpass: u32,
    pub dstSubpass: u32,
    pub srcStageMask: VkPipelineStageFlags,
    pub dstStageMask: VkPipelineStageFlags,
    pub srcAccessMask: VkAccessFlags,
    pub dstAccessMask: VkAccessFlags,
    pub dependencyFlags: VkDependencyFlags,
}
vk_zeroed_default!(VkSubpassDependency);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderPassCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkRenderPassCreateFlags,
    pub attachmentCount: u32,
    pub pAttachments: *const VkAttachmentDescription,
    pub subpassCount: u32,
    pub pSubpasses: *const VkSubpassDescription,
    pub dependencyCount: u32,
    pub pDependencies: *const VkSubpassDependency,
}
vk_tagged!(VkRenderPassCreateInfo, VkStructureType::RENDER_PASS_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkEventCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkEventCreateFlags,
}
vk_tagged!(VkEventCreateInfo, VkStructureType::EVENT_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFenceCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkFenceCreateFlags,
}
vk_tagged!(VkFenceCreateInfo, VkStructureType::FENCE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceFeatures {
    pub robustBufferAccess: VkBool32,
    pub fullDrawIndexUint32: VkBool32,
    pub imageCubeArray: VkBool32,
    pub independentBlend: VkBool32,
    pub geometryShader: VkBool32,
    pub tessellationShader: VkBool32,
    pub sampleRateShading: VkBool32,
    pub dualSrcBlend: VkBool32,
    pub logicOp: VkBool32,
    pub multiDrawIndirect: VkBool32,
    pub drawIndirectFirstInstance: VkBool32,
    pub depthClamp: VkBool32,
    pub depthBiasClamp: VkBool32,
    pub fillModeNonSolid: VkBool32,
    pub depthBounds: VkBool32,
    pub wideLines: VkBool32,
    pub largePoints: VkBool32,
    pub alphaToOne: VkBool32,
    pub multiViewport: VkBool32,
    pub samplerAnisotropy: VkBool32,
    pub textureCompressionETC2: VkBool32,
    pub textureCompressionASTC_LDR: VkBool32,
    pub textureCompressionBC: VkBool32,
    pub occlusionQueryPrecise: VkBool32,
    pub pipelineStatisticsQuery: VkBool32,
    pub vertexPipelineStoresAndAtomics: VkBool32,
    pub fragmentStoresAndAtomics: VkBool32,
    pub shaderTessellationAndGeometryPointSize: VkBool32,
    pub shaderImageGatherExtended: VkBool32,
    pub shaderStorageImageExtendedFormats: VkBool32,
    pub shaderStorageImageMultisample: VkBool32,
    pub shaderStorageImageReadWithoutFormat: VkBool32,
    pub shaderStorageImageWriteWithoutFormat: VkBool32,
    pub shaderUniformBufferArrayDynamicIndexing: VkBool32,
    pub shaderSampledImageArrayDynamicIndexing: VkBool32,
    pub shaderStorageBufferArrayDynamicIndexing: VkBool32,
    pub shaderStorageImageArrayDynamicIndexing: VkBool32,
    pub shaderClipDistance: VkBool32,
    pub shaderCullDistance: VkBool32,
    pub shaderFloat64: VkBool32,
    pub shaderInt64: VkBool32,
    pub shaderInt16: VkBool32,
    pub shaderResourceResidency: VkBool32,
    pub shaderResourceMinLod: VkBool32,
    pub sparseBinding: VkBool32,
    pub sparseResidencyBuffer: VkBool32,
    pub sparseResidencyImage2D: VkBool32,
    pub sparseResidencyImage3D: VkBool32,
    pub sparseResidency2Samples: VkBool32,
    pub sparseResidency4Samples: VkBool32,
    pub sparseResidency8Samples: VkBool32,
    pub sparseResidency16Samples: VkBool32,
    pub sparseResidencyAliased: VkBool32,
    pub variableMultisampleRate: VkBool32,
    pub inheritedQueries: VkBool32,
}
vk_zeroed_default!(VkPhysicalDeviceFeatures);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSparseProperties {
    pub residencyStandard2DBlockShape: VkBool32,
    pub residencyStandard2DMultisampleBlockShape: VkBool32,
    pub residencyStandard3DBlockShape: VkBool32,
    pub residencyAlignedMipSize: VkBool32,
    pub residencyNonResidentStrict: VkBool32,
}
vk_zeroed_default!(VkPhysicalDeviceSparseProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceLimits {
    pub maxImageDimension1D: u32,
    pub maxImageDimension2D: u32,
    pub maxImageDimension3D: u32,
    pub maxImageDimensionCube: u32,
    pub maxImageArrayLayers: u32,
    pub maxTexelBufferElements: u32,
    pub maxUniformBufferRange: u32,
    pub maxStorageBufferRange: u32,
    pub maxPushConstantsSize: u32,
    pub maxMemoryAllocationCount: u32,
    pub maxSamplerAllocationCount: u32,
    pub bufferImageGranularity: VkDeviceSize,
    pub sparseAddressSpaceSize: VkDeviceSize,
    pub maxBoundDescriptorSets: u32,
    pub maxPerStageDescriptorSamplers: u32,
    pub maxPerStageDescriptorUniformBuffers: u32,
    pub maxPerStageDescriptorStorageBuffers: u32,
    pub maxPerStageDescriptorSampledImages: u32,
    pub maxPerStageDescriptorStorageImages: u32,
    pub maxPerStageDescriptorInputAttachments: u32,
    pub maxPerStageResources: u32,
    pub maxDescriptorSetSamplers: u32,
    pub maxDescriptorSetUniformBuffers: u32,
    pub maxDescriptorSetUniformBuffersDynamic: u32,
    pub maxDescriptorSetStorageBuffers: u32,
    pub maxDescriptorSetStorageBuffersDynamic: u32,
    pub maxDescriptorSetSampledImages: u32,
    pub maxDescriptorSetStorageImages: u32,
    pub maxDescriptorSetInputAttachments: u32,
    pub maxVertexInputAttributes: u32,
    pub maxVertexInputBindings: u32,
    pub maxVertexInputAttributeOffset: u32,
    pub maxVertexInputBindingStride: u32,
    pub maxVertexOutputComponents: u32,
    pub maxTessellationGenerationLevel: u32,
    pub maxTessellationPatchSize: u32,
    pub maxTessellationControlPerVertexInputComponents: u32,
    pub maxTessellationControlPerVertexOutputComponents: u32,
    pub maxTessellationControlPerPatchOutputComponents: u32,
    pub maxTessellationControlTotalOutputComponents: u32,
    pub maxTessellationEvaluationInputComponents: u32,
    pub maxTessellationEvaluationOutputComponents: u32,
    pub maxGeometryShaderInvocations: u32,
    pub maxGeometryInputComponents: u32,
    pub maxGeometryOutputComponents: u32,
    pub maxGeometryOutputVertices: u32,
    pub maxGeometryTotalOutputComponents: u32,
    pub maxFragmentInputComponents: u32,
    pub maxFragmentOutputAttachments: u32,
    pub maxFragmentDualSrcAttachments: u32,
    pub maxFragmentCombinedOutputResources: u32,
    pub maxComputeSharedMemorySize: u32,
    pub maxComputeWorkGroupCount: [u32; 3],
    pub maxComputeWorkGroupInvocations: u32,
    pub maxComputeWorkGroupSize: [u32; 3],
    pub subPixelPrecisionBits: u32,
    pub subTexelPrecisionBits: u32,
    pub mipmapPrecisionBits: u32,
    pub maxDrawIndexedIndexValue: u32,
    pub maxDrawIndirectCount: u32,
    pub maxSamplerLodBias: f32,
    pub maxSamplerAnisotropy: f32,
    pub maxViewports: u32,
    pub maxViewportDimensions: [u32; 2],
    pub viewportBoundsRange: [f32; 2],
    pub viewportSubPixelBits: u32,
    pub minMemoryMapAlignment: usize,
    pub minTexelBufferOffsetAlignment: VkDeviceSize,
    pub minUniformBufferOffsetAlignment: VkDeviceSize,
    pub minStorageBufferOffsetAlignment: VkDeviceSize,
    pub minTexelOffset: i32,
    pub maxTexelOffset: u32,
    pub minTexelGatherOffset: i32,
    pub maxTexelGatherOffset: u32,
    pub minInterpolationOffset: f32,
    pub maxInterpolationOffset: f32,
    pub subPixelInterpolationOffsetBits: u32,
    pub maxFramebufferWidth: u32,
    pub maxFramebufferHeight: u32,
    pub maxFramebufferLayers: u32,
    pub framebufferColorSampleCounts: VkSampleCountFlags,
    pub framebufferDepthSampleCounts: VkSampleCountFlags,
    pub framebufferStencilSampleCounts: VkSampleCountFlags,
    pub framebufferNoAttachmentsSampleCounts: VkSampleCountFlags,
    pub maxColorAttachments: u32,
    pub sampledImageColorSampleCounts: VkSampleCountFlags,
    pub sampledImageIntegerSampleCounts: VkSampleCountFlags,
    pub sampledImageDepthSampleCounts: VkSampleCountFlags,
    pub sampledImageStencilSampleCounts: VkSampleCountFlags,
    pub storageImageSampleCounts: VkSampleCountFlags,
    pub maxSampleMaskWords: u32,
    pub timestampComputeAndGraphics: VkBool32,
    pub timestampPeriod: f32,
    pub maxClipDistances: u32,
    pub maxCullDistances: u32,
    pub maxCombinedClipAndCullDistances: u32,
    pub discreteQueuePriorities: u32,
    pub pointSizeRange: [f32; 2],
    pub lineWidthRange: [f32; 2],
    pub pointSizeGranularity: f32,
    pub lineWidthGranularity: f32,
    pub strictLines: VkBool32,
    pub standardSampleLocations: VkBool32,
    pub optimalBufferCopyOffsetAlignment: VkDeviceSize,
    pub optimalBufferCopyRowPitchAlignment: VkDeviceSize,
    pub nonCoherentAtomSize: VkDeviceSize,
}
vk_zeroed_default!(VkPhysicalDeviceLimits);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSemaphoreCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkSemaphoreCreateFlags,
}
vk_tagged!(VkSemaphoreCreateInfo, VkStructureType::SEMAPHORE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkQueryPoolCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkQueryPoolCreateFlags,
    pub queryType: VkQueryType,
    pub queryCount: u32,
    pub pipelineStatistics: VkQueryPipelineStatisticFlags,
}
vk_tagged!(VkQueryPoolCreateInfo, VkStructureType::QUERY_POOL_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFramebufferCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkFramebufferCreateFlags,
    pub renderPass: VkRenderPass,
    pub attachmentCount: u32,
    pub pAttachments: *const VkImageView,
    pub width: u32,
    pub height: u32,
    pub layers: u32,
}
vk_tagged!(VkFramebufferCreateInfo, VkStructureType::FRAMEBUFFER_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrawIndirectCommand {
    pub vertexCount: u32,
    pub instanceCount: u32,
    pub firstVertex: u32,
    pub firstInstance: u32,
}
vk_zeroed_default!(VkDrawIndirectCommand);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrawIndexedIndirectCommand {
    pub indexCount: u32,
    pub instanceCount: u32,
    pub firstIndex: u32,
    pub vertexOffset: i32,
    pub firstInstance: u32,
}
vk_zeroed_default!(VkDrawIndexedIndirectCommand);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDispatchIndirectCommand {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}
vk_zeroed_default!(VkDispatchIndirectCommand);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubmitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub waitSemaphoreCount: u32,
    pub pWaitSemaphores: *const VkSemaphore,
    pub pWaitDstStageMask: *const VkPipelineStageFlags,
    pub commandBufferCount: u32,
    pub pCommandBuffers: *const VkCommandBuffer,
    pub signalSemaphoreCount: u32,
    pub pSignalSemaphores: *const VkSemaphore,
}
vk_tagged!(VkSubmitInfo, VkStructureType::SUBMIT_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfaceCapabilitiesKHR {
    pub minImageCount: u32,
    pub maxImageCount: u32,
    pub currentExtent: VkExtent2D,
    pub minImageExtent: VkExtent2D,
    pub maxImageExtent: VkExtent2D,
    pub maxImageArrayLayers: u32,
    pub supportedTransforms: VkSurfaceTransformFlagsKHR,
    pub currentTransform: VkSurfaceTransformFlagBitsKHR,
    pub supportedCompositeAlpha: VkCompositeAlphaFlagsKHR,
    pub supportedUsageFlags: VkImageUsageFlags,
}
vk_zeroed_default!(VkSurfaceCapabilitiesKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkWaylandSurfaceCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkWaylandSurfaceCreateFlagsKHR,
    pub display: *mut wl_display,
    pub surface: *mut wl_surface,
}
vk_tagged!(VkWaylandSurfaceCreateInfoKHR, VkStructureType::WAYLAND_SURFACE_CREATE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfaceFormatKHR {
    pub format: VkFormat,
    pub colorSpace: VkColorSpaceKHR,
}
vk_zeroed_default!(VkSurfaceFormatKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkSwapchainCreateFlagsKHR,
    pub surface: VkSurfaceKHR,
    pub minImageCount: u32,
    pub imageFormat: VkFormat,
    pub imageColorSpace: VkColorSpaceKHR,
    pub imageExtent: VkExtent2D,
    pub imageArrayLayers: u32,
    pub imageUsage: VkImageUsageFlags,
    pub imageSharingMode: VkSharingMode,
    pub queueFamilyIndexCount: u32,
    pub pQueueFamilyIndices: *const u32,
    pub preTransform: VkSurfaceTransformFlagBitsKHR,
    pub compositeAlpha: VkCompositeAlphaFlagBitsKHR,
    pub presentMode: VkPresentModeKHR,
    pub clipped: VkBool32,
    pub oldSwapchain: VkSwapchainKHR,
}
vk_tagged!(VkSwapchainCreateInfoKHR, VkStructureType::SWAPCHAIN_CREATE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub waitSemaphoreCount: u32,
    pub pWaitSemaphores: *const VkSemaphore,
    pub swapchainCount: u32,
    pub pSwapchains: *const VkSwapchainKHR,
    pub pImageIndices: *const u32,
    pub pResults: *mut VkResult,
}
vk_tagged!(VkPresentInfoKHR, VkStructureType::PRESENT_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDevicePrivateDataCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub privateDataSlotRequestCount: u32,
}
vk_tagged!(VkDevicePrivateDataCreateInfo, VkStructureType::DEVICE_PRIVATE_DATA_CREATE_INFO);
vk_extends!(VkDevicePrivateDataCreateInfo, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPrivateDataSlotCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPrivateDataSlotCreateFlags,
}
vk_tagged!(VkPrivateDataSlotCreateInfo, VkStructureType::PRIVATE_DATA_SLOT_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePrivateDataFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub privateData: VkBool32,
}
vk_tagged!(VkPhysicalDevicePrivateDataFeatures, VkStructureType::PHYSICAL_DEVICE_PRIVATE_DATA_FEATURES);
vk_extends!(VkPhysicalDevicePrivateDataFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePrivateDataFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceFeatures2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub features: VkPhysicalDeviceFeatures,
}
vk_tagged!(VkPhysicalDeviceFeatures2, VkStructureType::PHYSICAL_DEVICE_FEATURES_2);
vk_extends!(VkPhysicalDeviceFeatures2, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceProperties2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub properties: VkPhysicalDeviceProperties,
}
vk_tagged!(VkPhysicalDeviceProperties2, VkStructureType::PHYSICAL_DEVICE_PROPERTIES_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFormatProperties2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub formatProperties: VkFormatProperties,
}
vk_tagged!(VkFormatProperties2, VkStructureType::FORMAT_PROPERTIES_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageFormatProperties2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub imageFormatProperties: VkImageFormatProperties,
}
vk_tagged!(VkImageFormatProperties2, VkStructureType::IMAGE_FORMAT_PROPERTIES_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceImageFormatInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub format: VkFormat,
    pub r#type: VkImageType,
    pub tiling: VkImageTiling,
    pub usage: VkImageUsageFlags,
    pub flags: VkImageCreateFlags,
}
vk_tagged!(VkPhysicalDeviceImageFormatInfo2, VkStructureType::PHYSICAL_DEVICE_IMAGE_FORMAT_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkQueueFamilyProperties2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub queueFamilyProperties: VkQueueFamilyProperties,
}
vk_tagged!(VkQueueFamilyProperties2, VkStructureType::QUEUE_FAMILY_PROPERTIES_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMemoryProperties2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub memoryProperties: VkPhysicalDeviceMemoryProperties,
}
vk_tagged!(VkPhysicalDeviceMemoryProperties2, VkStructureType::PHYSICAL_DEVICE_MEMORY_PROPERTIES_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageFormatProperties2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub properties: VkSparseImageFormatProperties,
}
vk_tagged!(VkSparseImageFormatProperties2, VkStructureType::SPARSE_IMAGE_FORMAT_PROPERTIES_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSparseImageFormatInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub format: VkFormat,
    pub r#type: VkImageType,
    pub samples: VkSampleCountFlagBits,
    pub usage: VkImageUsageFlags,
    pub tiling: VkImageTiling,
}
vk_tagged!(VkPhysicalDeviceSparseImageFormatInfo2, VkStructureType::PHYSICAL_DEVICE_SPARSE_IMAGE_FORMAT_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePushDescriptorProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxPushDescriptors: u32,
}
vk_tagged!(VkPhysicalDevicePushDescriptorProperties, VkStructureType::PHYSICAL_DEVICE_PUSH_DESCRIPTOR_PROPERTIES);
vk_extends!(VkPhysicalDevicePushDescriptorProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkConformanceVersion {
    pub major: u8,
    pub minor: u8,
    pub subminor: u8,
    pub patch: u8,
}
vk_zeroed_default!(VkConformanceVersion);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDriverProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub driverID: VkDriverId,
    pub driverName: [c_char; VK_MAX_DRIVER_NAME_SIZE as usize],
    pub driverInfo: [c_char; VK_MAX_DRIVER_INFO_SIZE as usize],
    pub conformanceVersion: VkConformanceVersion,
}
vk_tagged!(VkPhysicalDeviceDriverProperties, VkStructureType::PHYSICAL_DEVICE_DRIVER_PROPERTIES);
vk_extends!(VkPhysicalDeviceDriverProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVariablePointersFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub variablePointersStorageBuffer: VkBool32,
    pub variablePointers: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVariablePointersFeatures, VkStructureType::PHYSICAL_DEVICE_VARIABLE_POINTERS_FEATURES);
vk_extends!(VkPhysicalDeviceVariablePointersFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVariablePointersFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalMemoryProperties {
    pub externalMemoryFeatures: VkExternalMemoryFeatureFlags,
    pub exportFromImportedHandleTypes: VkExternalMemoryHandleTypeFlags,
    pub compatibleHandleTypes: VkExternalMemoryHandleTypeFlags,
}
vk_zeroed_default!(VkExternalMemoryProperties);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceExternalImageFormatInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleType: VkExternalMemoryHandleTypeFlagBits,
}
vk_tagged!(VkPhysicalDeviceExternalImageFormatInfo, VkStructureType::PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO);
vk_extends!(VkPhysicalDeviceExternalImageFormatInfo, VkPhysicalDeviceImageFormatInfo2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalImageFormatProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub externalMemoryProperties: VkExternalMemoryProperties,
}
vk_tagged!(VkExternalImageFormatProperties, VkStructureType::EXTERNAL_IMAGE_FORMAT_PROPERTIES);
vk_extends!(VkExternalImageFormatProperties, VkImageFormatProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceExternalBufferInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkBufferCreateFlags,
    pub usage: VkBufferUsageFlags,
    pub handleType: VkExternalMemoryHandleTypeFlagBits,
}
vk_tagged!(VkPhysicalDeviceExternalBufferInfo, VkStructureType::PHYSICAL_DEVICE_EXTERNAL_BUFFER_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalBufferProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub externalMemoryProperties: VkExternalMemoryProperties,
}
vk_tagged!(VkExternalBufferProperties, VkStructureType::EXTERNAL_BUFFER_PROPERTIES);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceIDProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub deviceUUID: [u8; VK_UUID_SIZE as usize],
    pub driverUUID: [u8; VK_UUID_SIZE as usize],
    pub deviceLUID: [u8; VK_LUID_SIZE as usize],
    pub deviceNodeMask: u32,
    pub deviceLUIDValid: VkBool32,
}
vk_tagged!(VkPhysicalDeviceIDProperties, VkStructureType::PHYSICAL_DEVICE_ID_PROPERTIES);
vk_extends!(VkPhysicalDeviceIDProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalMemoryImageCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleTypes: VkExternalMemoryHandleTypeFlags,
}
vk_tagged!(VkExternalMemoryImageCreateInfo, VkStructureType::EXTERNAL_MEMORY_IMAGE_CREATE_INFO);
vk_extends!(VkExternalMemoryImageCreateInfo, VkImageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalMemoryBufferCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleTypes: VkExternalMemoryHandleTypeFlags,
}
vk_tagged!(VkExternalMemoryBufferCreateInfo, VkStructureType::EXTERNAL_MEMORY_BUFFER_CREATE_INFO);
vk_extends!(VkExternalMemoryBufferCreateInfo, VkBufferCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExportMemoryAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleTypes: VkExternalMemoryHandleTypeFlags,
}
vk_tagged!(VkExportMemoryAllocateInfo, VkStructureType::EXPORT_MEMORY_ALLOCATE_INFO);
vk_extends!(VkExportMemoryAllocateInfo, VkMemoryAllocateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImportMemoryFdInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleType: VkExternalMemoryHandleTypeFlagBits,
    pub fd: c_int,
}
vk_tagged!(VkImportMemoryFdInfoKHR, VkStructureType::IMPORT_MEMORY_FD_INFO_KHR);
vk_extends!(VkImportMemoryFdInfoKHR, VkMemoryAllocateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryFdPropertiesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub memoryTypeBits: u32,
}
vk_tagged!(VkMemoryFdPropertiesKHR, VkStructureType::MEMORY_FD_PROPERTIES_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryGetFdInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub memory: VkDeviceMemory,
    pub handleType: VkExternalMemoryHandleTypeFlagBits,
}
vk_tagged!(VkMemoryGetFdInfoKHR, VkStructureType::MEMORY_GET_FD_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceExternalSemaphoreInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleType: VkExternalSemaphoreHandleTypeFlagBits,
}
vk_tagged!(VkPhysicalDeviceExternalSemaphoreInfo, VkStructureType::PHYSICAL_DEVICE_EXTERNAL_SEMAPHORE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalSemaphoreProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub exportFromImportedHandleTypes: VkExternalSemaphoreHandleTypeFlags,
    pub compatibleHandleTypes: VkExternalSemaphoreHandleTypeFlags,
    pub externalSemaphoreFeatures: VkExternalSemaphoreFeatureFlags,
}
vk_tagged!(VkExternalSemaphoreProperties, VkStructureType::EXTERNAL_SEMAPHORE_PROPERTIES);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExportSemaphoreCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleTypes: VkExternalSemaphoreHandleTypeFlags,
}
vk_tagged!(VkExportSemaphoreCreateInfo, VkStructureType::EXPORT_SEMAPHORE_CREATE_INFO);
vk_extends!(VkExportSemaphoreCreateInfo, VkSemaphoreCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImportSemaphoreFdInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub semaphore: VkSemaphore,
    pub flags: VkSemaphoreImportFlags,
    pub handleType: VkExternalSemaphoreHandleTypeFlagBits,
    pub fd: c_int,
}
vk_tagged!(VkImportSemaphoreFdInfoKHR, VkStructureType::IMPORT_SEMAPHORE_FD_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSemaphoreGetFdInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub semaphore: VkSemaphore,
    pub handleType: VkExternalSemaphoreHandleTypeFlagBits,
}
vk_tagged!(VkSemaphoreGetFdInfoKHR, VkStructureType::SEMAPHORE_GET_FD_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceExternalFenceInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleType: VkExternalFenceHandleTypeFlagBits,
}
vk_tagged!(VkPhysicalDeviceExternalFenceInfo, VkStructureType::PHYSICAL_DEVICE_EXTERNAL_FENCE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExternalFenceProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub exportFromImportedHandleTypes: VkExternalFenceHandleTypeFlags,
    pub compatibleHandleTypes: VkExternalFenceHandleTypeFlags,
    pub externalFenceFeatures: VkExternalFenceFeatureFlags,
}
vk_tagged!(VkExternalFenceProperties, VkStructureType::EXTERNAL_FENCE_PROPERTIES);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkExportFenceCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub handleTypes: VkExternalFenceHandleTypeFlags,
}
vk_tagged!(VkExportFenceCreateInfo, VkStructureType::EXPORT_FENCE_CREATE_INFO);
vk_extends!(VkExportFenceCreateInfo, VkFenceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMultiviewFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub multiview: VkBool32,
    pub multiviewGeometryShader: VkBool32,
    pub multiviewTessellationShader: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMultiviewFeatures, VkStructureType::PHYSICAL_DEVICE_MULTIVIEW_FEATURES);
vk_extends!(VkPhysicalDeviceMultiviewFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceMultiviewFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMultiviewProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxMultiviewViewCount: u32,
    pub maxMultiviewInstanceIndex: u32,
}
vk_tagged!(VkPhysicalDeviceMultiviewProperties, VkStructureType::PHYSICAL_DEVICE_MULTIVIEW_PROPERTIES);
vk_extends!(VkPhysicalDeviceMultiviewProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderPassMultiviewCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub subpassCount: u32,
    pub pViewMasks: *const u32,
    pub dependencyCount: u32,
    pub pViewOffsets: *const i32,
    pub correlationMaskCount: u32,
    pub pCorrelationMasks: *const u32,
}
vk_tagged!(VkRenderPassMultiviewCreateInfo, VkStructureType::RENDER_PASS_MULTIVIEW_CREATE_INFO);
vk_extends!(VkRenderPassMultiviewCreateInfo, VkRenderPassCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceGroupProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub physicalDeviceCount: u32,
    pub physicalDevices: [VkPhysicalDevice; VK_MAX_DEVICE_GROUP_SIZE as usize],
    pub subsetAllocation: VkBool32,
}
vk_tagged!(VkPhysicalDeviceGroupProperties, VkStructureType::PHYSICAL_DEVICE_GROUP_PROPERTIES);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryAllocateFlagsInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkMemoryAllocateFlags,
    pub deviceMask: u32,
}
vk_tagged!(VkMemoryAllocateFlagsInfo, VkStructureType::MEMORY_ALLOCATE_FLAGS_INFO);
vk_extends!(VkMemoryAllocateFlagsInfo, VkMemoryAllocateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindBufferMemoryInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub buffer: VkBuffer,
    pub memory: VkDeviceMemory,
    pub memoryOffset: VkDeviceSize,
}
vk_tagged!(VkBindBufferMemoryInfo, VkStructureType::BIND_BUFFER_MEMORY_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindBufferMemoryDeviceGroupInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub deviceIndexCount: u32,
    pub pDeviceIndices: *const u32,
}
vk_tagged!(VkBindBufferMemoryDeviceGroupInfo, VkStructureType::BIND_BUFFER_MEMORY_DEVICE_GROUP_INFO);
vk_extends!(VkBindBufferMemoryDeviceGroupInfo, VkBindBufferMemoryInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindImageMemoryInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub image: VkImage,
    pub memory: VkDeviceMemory,
    pub memoryOffset: VkDeviceSize,
}
vk_tagged!(VkBindImageMemoryInfo, VkStructureType::BIND_IMAGE_MEMORY_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindImageMemoryDeviceGroupInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub deviceIndexCount: u32,
    pub pDeviceIndices: *const u32,
    pub splitInstanceBindRegionCount: u32,
    pub pSplitInstanceBindRegions: *const VkRect2D,
}
vk_tagged!(VkBindImageMemoryDeviceGroupInfo, VkStructureType::BIND_IMAGE_MEMORY_DEVICE_GROUP_INFO);
vk_extends!(VkBindImageMemoryDeviceGroupInfo, VkBindImageMemoryInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupRenderPassBeginInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub deviceMask: u32,
    pub deviceRenderAreaCount: u32,
    pub pDeviceRenderAreas: *const VkRect2D,
}
vk_tagged!(VkDeviceGroupRenderPassBeginInfo, VkStructureType::DEVICE_GROUP_RENDER_PASS_BEGIN_INFO);
vk_extends!(VkDeviceGroupRenderPassBeginInfo, VkRenderPassBeginInfo);
vk_extends!(VkDeviceGroupRenderPassBeginInfo, VkRenderingInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupCommandBufferBeginInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub deviceMask: u32,
}
vk_tagged!(VkDeviceGroupCommandBufferBeginInfo, VkStructureType::DEVICE_GROUP_COMMAND_BUFFER_BEGIN_INFO);
vk_extends!(VkDeviceGroupCommandBufferBeginInfo, VkCommandBufferBeginInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupSubmitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub waitSemaphoreCount: u32,
    pub pWaitSemaphoreDeviceIndices: *const u32,
    pub commandBufferCount: u32,
    pub pCommandBufferDeviceMasks: *const u32,
    pub signalSemaphoreCount: u32,
    pub pSignalSemaphoreDeviceIndices: *const u32,
}
vk_tagged!(VkDeviceGroupSubmitInfo, VkStructureType::DEVICE_GROUP_SUBMIT_INFO);
vk_extends!(VkDeviceGroupSubmitInfo, VkSubmitInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupBindSparseInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub resourceDeviceIndex: u32,
    pub memoryDeviceIndex: u32,
}
vk_tagged!(VkDeviceGroupBindSparseInfo, VkStructureType::DEVICE_GROUP_BIND_SPARSE_INFO);
vk_extends!(VkDeviceGroupBindSparseInfo, VkBindSparseInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupPresentCapabilitiesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentMask: [u32; VK_MAX_DEVICE_GROUP_SIZE as usize],
    pub modes: VkDeviceGroupPresentModeFlagsKHR,
}
vk_tagged!(VkDeviceGroupPresentCapabilitiesKHR, VkStructureType::DEVICE_GROUP_PRESENT_CAPABILITIES_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageSwapchainCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchain: VkSwapchainKHR,
}
vk_tagged!(VkImageSwapchainCreateInfoKHR, VkStructureType::IMAGE_SWAPCHAIN_CREATE_INFO_KHR);
vk_extends!(VkImageSwapchainCreateInfoKHR, VkImageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindImageMemorySwapchainInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchain: VkSwapchainKHR,
    pub imageIndex: u32,
}
vk_tagged!(VkBindImageMemorySwapchainInfoKHR, VkStructureType::BIND_IMAGE_MEMORY_SWAPCHAIN_INFO_KHR);
vk_extends!(VkBindImageMemorySwapchainInfoKHR, VkBindImageMemoryInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAcquireNextImageInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchain: VkSwapchainKHR,
    pub timeout: u64,
    pub semaphore: VkSemaphore,
    pub fence: VkFence,
    pub deviceMask: u32,
}
vk_tagged!(VkAcquireNextImageInfoKHR, VkStructureType::ACQUIRE_NEXT_IMAGE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupPresentInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchainCount: u32,
    pub pDeviceMasks: *const u32,
    pub mode: VkDeviceGroupPresentModeFlagBitsKHR,
}
vk_tagged!(VkDeviceGroupPresentInfoKHR, VkStructureType::DEVICE_GROUP_PRESENT_INFO_KHR);
vk_extends!(VkDeviceGroupPresentInfoKHR, VkPresentInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupDeviceCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub physicalDeviceCount: u32,
    pub pPhysicalDevices: *const VkPhysicalDevice,
}
vk_tagged!(VkDeviceGroupDeviceCreateInfo, VkStructureType::DEVICE_GROUP_DEVICE_CREATE_INFO);
vk_extends!(VkDeviceGroupDeviceCreateInfo, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceGroupSwapchainCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub modes: VkDeviceGroupPresentModeFlagsKHR,
}
vk_tagged!(VkDeviceGroupSwapchainCreateInfoKHR, VkStructureType::DEVICE_GROUP_SWAPCHAIN_CREATE_INFO_KHR);
vk_extends!(VkDeviceGroupSwapchainCreateInfoKHR, VkSwapchainCreateInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorUpdateTemplateEntry {
    pub dstBinding: u32,
    pub dstArrayElement: u32,
    pub descriptorCount: u32,
    pub descriptorType: VkDescriptorType,
    pub offset: usize,
    pub stride: usize,
}
vk_zeroed_default!(VkDescriptorUpdateTemplateEntry);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorUpdateTemplateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDescriptorUpdateTemplateCreateFlags,
    pub descriptorUpdateEntryCount: u32,
    pub pDescriptorUpdateEntries: *const VkDescriptorUpdateTemplateEntry,
    pub templateType: VkDescriptorUpdateTemplateType,
    pub descriptorSetLayout: VkDescriptorSetLayout,
    pub pipelineBindPoint: VkPipelineBindPoint,
    pub pipelineLayout: VkPipelineLayout,
    pub set: u32,
}
vk_tagged!(VkDescriptorUpdateTemplateCreateInfo, VkStructureType::DESCRIPTOR_UPDATE_TEMPLATE_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkXYColorEXT {
    pub x: f32,
    pub y: f32,
}
vk_zeroed_default!(VkXYColorEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePresentIdFeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentId: VkBool32,
}
vk_tagged!(VkPhysicalDevicePresentIdFeaturesKHR, VkStructureType::PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR);
vk_extends!(VkPhysicalDevicePresentIdFeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePresentIdFeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentIdKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchainCount: u32,
    pub pPresentIds: *const u64,
}
vk_tagged!(VkPresentIdKHR, VkStructureType::PRESENT_ID_KHR);
vk_extends!(VkPresentIdKHR, VkPresentInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePresentId2FeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentId2: VkBool32,
}
vk_tagged!(VkPhysicalDevicePresentId2FeaturesKHR, VkStructureType::PHYSICAL_DEVICE_PRESENT_ID_2_FEATURES_KHR);
vk_extends!(VkPhysicalDevicePresentId2FeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePresentId2FeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentId2KHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchainCount: u32,
    pub pPresentIds: *const u64,
}
vk_tagged!(VkPresentId2KHR, VkStructureType::PRESENT_ID_2_KHR);
vk_extends!(VkPresentId2KHR, VkPresentInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentWait2InfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub presentId: u64,
    pub timeout: u64,
}
vk_tagged!(VkPresentWait2InfoKHR, VkStructureType::PRESENT_WAIT_2_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePresentWaitFeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentWait: VkBool32,
}
vk_tagged!(VkPhysicalDevicePresentWaitFeaturesKHR, VkStructureType::PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR);
vk_extends!(VkPhysicalDevicePresentWaitFeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePresentWaitFeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePresentWait2FeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentWait2: VkBool32,
}
vk_tagged!(VkPhysicalDevicePresentWait2FeaturesKHR, VkStructureType::PHYSICAL_DEVICE_PRESENT_WAIT_2_FEATURES_KHR);
vk_extends!(VkPhysicalDevicePresentWait2FeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePresentWait2FeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePresentTimingFeaturesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentTiming: VkBool32,
    pub presentAtAbsoluteTime: VkBool32,
    pub presentAtRelativeTime: VkBool32,
}
vk_tagged!(VkPhysicalDevicePresentTimingFeaturesEXT, VkStructureType::PHYSICAL_DEVICE_PRESENT_TIMING_FEATURES_EXT);
vk_extends!(VkPhysicalDevicePresentTimingFeaturesEXT, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePresentTimingFeaturesEXT, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentTimingSurfaceCapabilitiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentTimingSupported: VkBool32,
    pub presentAtAbsoluteTimeSupported: VkBool32,
    pub presentAtRelativeTimeSupported: VkBool32,
    pub presentStageQueries: VkPresentStageFlagsEXT,
}
vk_tagged!(VkPresentTimingSurfaceCapabilitiesEXT, VkStructureType::PRESENT_TIMING_SURFACE_CAPABILITIES_EXT);
vk_extends!(VkPresentTimingSurfaceCapabilitiesEXT, VkSurfaceCapabilities2KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainTimingPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub refreshDuration: u64,
    pub refreshInterval: u64,
}
vk_tagged!(VkSwapchainTimingPropertiesEXT, VkStructureType::SWAPCHAIN_TIMING_PROPERTIES_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainTimeDomainPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub timeDomainCount: u32,
    pub pTimeDomains: *mut VkTimeDomainKHR,
    pub pTimeDomainIds: *mut u64,
}
vk_tagged!(VkSwapchainTimeDomainPropertiesEXT, VkStructureType::SWAPCHAIN_TIME_DOMAIN_PROPERTIES_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentStageTimeEXT {
    pub stage: VkPresentStageFlagsEXT,
    pub time: u64,
}
vk_zeroed_default!(VkPresentStageTimeEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPastPresentationTimingInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPastPresentationTimingFlagsEXT,
    pub swapchain: VkSwapchainKHR,
}
vk_tagged!(VkPastPresentationTimingInfoEXT, VkStructureType::PAST_PRESENTATION_TIMING_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPastPresentationTimingPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub timingPropertiesCounter: u64,
    pub timeDomainsCounter: u64,
    pub presentationTimingCount: u32,
    pub pPresentationTimings: *mut VkPastPresentationTimingEXT,
}
vk_tagged!(VkPastPresentationTimingPropertiesEXT, VkStructureType::PAST_PRESENTATION_TIMING_PROPERTIES_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPastPresentationTimingEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentId: u64,
    pub targetTime: u64,
    pub presentStageCount: u32,
    pub pPresentStages: *mut VkPresentStageTimeEXT,
    pub timeDomain: VkTimeDomainKHR,
    pub timeDomainId: u64,
    pub reportComplete: VkBool32,
}
vk_tagged!(VkPastPresentationTimingEXT, VkStructureType::PAST_PRESENTATION_TIMING_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentTimingsInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchainCount: u32,
    pub pTimingInfos: *const VkPresentTimingInfoEXT,
}
vk_tagged!(VkPresentTimingsInfoEXT, VkStructureType::PRESENT_TIMINGS_INFO_EXT);
vk_extends!(VkPresentTimingsInfoEXT, VkPresentInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPresentTimingInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkPresentTimingInfoFlagsEXT,
    pub targetTime: u64,
    pub timeDomainId: u64,
    pub presentStageQueries: VkPresentStageFlagsEXT,
    pub targetTimeDomainPresentStage: VkPresentStageFlagsEXT,
}
vk_tagged!(VkPresentTimingInfoEXT, VkStructureType::PRESENT_TIMING_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainCalibratedTimestampInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchain: VkSwapchainKHR,
    pub presentStage: VkPresentStageFlagsEXT,
    pub timeDomainId: u64,
}
vk_tagged!(VkSwapchainCalibratedTimestampInfoEXT, VkStructureType::SWAPCHAIN_CALIBRATED_TIMESTAMP_INFO_EXT);
vk_extends!(VkSwapchainCalibratedTimestampInfoEXT, VkCalibratedTimestampInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkHdrMetadataEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub displayPrimaryRed: VkXYColorEXT,
    pub displayPrimaryGreen: VkXYColorEXT,
    pub displayPrimaryBlue: VkXYColorEXT,
    pub whitePoint: VkXYColorEXT,
    pub maxLuminance: f32,
    pub minLuminance: f32,
    pub maxContentLightLevel: f32,
    pub maxFrameAverageLightLevel: f32,
}
vk_tagged!(VkHdrMetadataEXT, VkStructureType::HDR_METADATA_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkInputAttachmentAspectReference {
    pub subpass: u32,
    pub inputAttachmentIndex: u32,
    pub aspectMask: VkImageAspectFlags,
}
vk_zeroed_default!(VkInputAttachmentAspectReference);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderPassInputAttachmentAspectCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub aspectReferenceCount: u32,
    pub pAspectReferences: *const VkInputAttachmentAspectReference,
}
vk_tagged!(VkRenderPassInputAttachmentAspectCreateInfo, VkStructureType::RENDER_PASS_INPUT_ATTACHMENT_ASPECT_CREATE_INFO);
vk_extends!(VkRenderPassInputAttachmentAspectCreateInfo, VkRenderPassCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSurfaceInfo2KHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub surface: VkSurfaceKHR,
}
vk_tagged!(VkPhysicalDeviceSurfaceInfo2KHR, VkStructureType::PHYSICAL_DEVICE_SURFACE_INFO_2_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfaceCapabilities2KHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub surfaceCapabilities: VkSurfaceCapabilitiesKHR,
}
vk_tagged!(VkSurfaceCapabilities2KHR, VkStructureType::SURFACE_CAPABILITIES_2_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfaceFormat2KHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub surfaceFormat: VkSurfaceFormatKHR,
}
vk_tagged!(VkSurfaceFormat2KHR, VkStructureType::SURFACE_FORMAT_2_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevice16BitStorageFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub storageBuffer16BitAccess: VkBool32,
    pub uniformAndStorageBuffer16BitAccess: VkBool32,
    pub storagePushConstant16: VkBool32,
    pub storageInputOutput16: VkBool32,
}
vk_tagged!(VkPhysicalDevice16BitStorageFeatures, VkStructureType::PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES);
vk_extends!(VkPhysicalDevice16BitStorageFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevice16BitStorageFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSubgroupProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub subgroupSize: u32,
    pub supportedStages: VkShaderStageFlags,
    pub supportedOperations: VkSubgroupFeatureFlags,
    pub quadOperationsInAllStages: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSubgroupProperties, VkStructureType::PHYSICAL_DEVICE_SUBGROUP_PROPERTIES);
vk_extends!(VkPhysicalDeviceSubgroupProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderSubgroupExtendedTypesFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderSubgroupExtendedTypes: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderSubgroupExtendedTypesFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_SUBGROUP_EXTENDED_TYPES_FEATURES);
vk_extends!(VkPhysicalDeviceShaderSubgroupExtendedTypesFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderSubgroupExtendedTypesFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferMemoryRequirementsInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub buffer: VkBuffer,
}
vk_tagged!(VkBufferMemoryRequirementsInfo2, VkStructureType::BUFFER_MEMORY_REQUIREMENTS_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceBufferMemoryRequirements {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pCreateInfo: *const VkBufferCreateInfo,
}
vk_tagged!(VkDeviceBufferMemoryRequirements, VkStructureType::DEVICE_BUFFER_MEMORY_REQUIREMENTS);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageMemoryRequirementsInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub image: VkImage,
}
vk_tagged!(VkImageMemoryRequirementsInfo2, VkStructureType::IMAGE_MEMORY_REQUIREMENTS_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageSparseMemoryRequirementsInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub image: VkImage,
}
vk_tagged!(VkImageSparseMemoryRequirementsInfo2, VkStructureType::IMAGE_SPARSE_MEMORY_REQUIREMENTS_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceImageMemoryRequirements {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pCreateInfo: *const VkImageCreateInfo,
    pub planeAspect: VkImageAspectFlagBits,
}
vk_tagged!(VkDeviceImageMemoryRequirements, VkStructureType::DEVICE_IMAGE_MEMORY_REQUIREMENTS);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryRequirements2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub memoryRequirements: VkMemoryRequirements,
}
vk_tagged!(VkMemoryRequirements2, VkStructureType::MEMORY_REQUIREMENTS_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSparseImageMemoryRequirements2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub memoryRequirements: VkSparseImageMemoryRequirements,
}
vk_tagged!(VkSparseImageMemoryRequirements2, VkStructureType::SPARSE_IMAGE_MEMORY_REQUIREMENTS_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePointClippingProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pointClippingBehavior: VkPointClippingBehavior,
}
vk_tagged!(VkPhysicalDevicePointClippingProperties, VkStructureType::PHYSICAL_DEVICE_POINT_CLIPPING_PROPERTIES);
vk_extends!(VkPhysicalDevicePointClippingProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryDedicatedRequirements {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub prefersDedicatedAllocation: VkBool32,
    pub requiresDedicatedAllocation: VkBool32,
}
vk_tagged!(VkMemoryDedicatedRequirements, VkStructureType::MEMORY_DEDICATED_REQUIREMENTS);
vk_extends!(VkMemoryDedicatedRequirements, VkMemoryRequirements2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryDedicatedAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub image: VkImage,
    pub buffer: VkBuffer,
}
vk_tagged!(VkMemoryDedicatedAllocateInfo, VkStructureType::MEMORY_DEDICATED_ALLOCATE_INFO);
vk_extends!(VkMemoryDedicatedAllocateInfo, VkMemoryAllocateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageViewUsageCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub usage: VkImageUsageFlags,
}
vk_tagged!(VkImageViewUsageCreateInfo, VkStructureType::IMAGE_VIEW_USAGE_CREATE_INFO);
vk_extends!(VkImageViewUsageCreateInfo, VkImageViewCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineTessellationDomainOriginStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub domainOrigin: VkTessellationDomainOrigin,
}
vk_tagged!(VkPipelineTessellationDomainOriginStateCreateInfo, VkStructureType::PIPELINE_TESSELLATION_DOMAIN_ORIGIN_STATE_CREATE_INFO);
vk_extends!(VkPipelineTessellationDomainOriginStateCreateInfo, VkPipelineTessellationStateCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSamplerYcbcrConversionInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub conversion: VkSamplerYcbcrConversion,
}
vk_tagged!(VkSamplerYcbcrConversionInfo, VkStructureType::SAMPLER_YCBCR_CONVERSION_INFO);
vk_extends!(VkSamplerYcbcrConversionInfo, VkSamplerCreateInfo);
vk_extends!(VkSamplerYcbcrConversionInfo, VkImageViewCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSamplerYcbcrConversionCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub format: VkFormat,
    pub ycbcrModel: VkSamplerYcbcrModelConversion,
    pub ycbcrRange: VkSamplerYcbcrRange,
    pub components: VkComponentMapping,
    pub xChromaOffset: VkChromaLocation,
    pub yChromaOffset: VkChromaLocation,
    pub chromaFilter: VkFilter,
    pub forceExplicitReconstruction: VkBool32,
}
vk_tagged!(VkSamplerYcbcrConversionCreateInfo, VkStructureType::SAMPLER_YCBCR_CONVERSION_CREATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindImagePlaneMemoryInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub planeAspect: VkImageAspectFlagBits,
}
vk_tagged!(VkBindImagePlaneMemoryInfo, VkStructureType::BIND_IMAGE_PLANE_MEMORY_INFO);
vk_extends!(VkBindImagePlaneMemoryInfo, VkBindImageMemoryInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImagePlaneMemoryRequirementsInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub planeAspect: VkImageAspectFlagBits,
}
vk_tagged!(VkImagePlaneMemoryRequirementsInfo, VkStructureType::IMAGE_PLANE_MEMORY_REQUIREMENTS_INFO);
vk_extends!(VkImagePlaneMemoryRequirementsInfo, VkImageMemoryRequirementsInfo2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSamplerYcbcrConversionFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub samplerYcbcrConversion: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSamplerYcbcrConversionFeatures, VkStructureType::PHYSICAL_DEVICE_SAMPLER_YCBCR_CONVERSION_FEATURES);
vk_extends!(VkPhysicalDeviceSamplerYcbcrConversionFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceSamplerYcbcrConversionFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSamplerYcbcrConversionImageFormatProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub combinedImageSamplerDescriptorCount: u32,
}
vk_tagged!(VkSamplerYcbcrConversionImageFormatProperties, VkStructureType::SAMPLER_YCBCR_CONVERSION_IMAGE_FORMAT_PROPERTIES);
vk_extends!(VkSamplerYcbcrConversionImageFormatProperties, VkImageFormatProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkProtectedSubmitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub protectedSubmit: VkBool32,
}
vk_tagged!(VkProtectedSubmitInfo, VkStructureType::PROTECTED_SUBMIT_INFO);
vk_extends!(VkProtectedSubmitInfo, VkSubmitInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceProtectedMemoryFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub protectedMemory: VkBool32,
}
vk_tagged!(VkPhysicalDeviceProtectedMemoryFeatures, VkStructureType::PHYSICAL_DEVICE_PROTECTED_MEMORY_FEATURES);
vk_extends!(VkPhysicalDeviceProtectedMemoryFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceProtectedMemoryFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceProtectedMemoryProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub protectedNoFault: VkBool32,
}
vk_tagged!(VkPhysicalDeviceProtectedMemoryProperties, VkStructureType::PHYSICAL_DEVICE_PROTECTED_MEMORY_PROPERTIES);
vk_extends!(VkPhysicalDeviceProtectedMemoryProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceQueueInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDeviceQueueCreateFlags,
    pub queueFamilyIndex: u32,
    pub queueIndex: u32,
}
vk_tagged!(VkDeviceQueueInfo2, VkStructureType::DEVICE_QUEUE_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSamplerFilterMinmaxProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub filterMinmaxSingleComponentFormats: VkBool32,
    pub filterMinmaxImageComponentMapping: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSamplerFilterMinmaxProperties, VkStructureType::PHYSICAL_DEVICE_SAMPLER_FILTER_MINMAX_PROPERTIES);
vk_extends!(VkPhysicalDeviceSamplerFilterMinmaxProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSamplerReductionModeCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub reductionMode: VkSamplerReductionMode,
}
vk_tagged!(VkSamplerReductionModeCreateInfo, VkStructureType::SAMPLER_REDUCTION_MODE_CREATE_INFO);
vk_extends!(VkSamplerReductionModeCreateInfo, VkSamplerCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceInlineUniformBlockFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub inlineUniformBlock: VkBool32,
    pub descriptorBindingInlineUniformBlockUpdateAfterBind: VkBool32,
}
vk_tagged!(VkPhysicalDeviceInlineUniformBlockFeatures, VkStructureType::PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_FEATURES);
vk_extends!(VkPhysicalDeviceInlineUniformBlockFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceInlineUniformBlockFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceInlineUniformBlockProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxInlineUniformBlockSize: u32,
    pub maxPerStageDescriptorInlineUniformBlocks: u32,
    pub maxPerStageDescriptorUpdateAfterBindInlineUniformBlocks: u32,
    pub maxDescriptorSetInlineUniformBlocks: u32,
    pub maxDescriptorSetUpdateAfterBindInlineUniformBlocks: u32,
}
vk_tagged!(VkPhysicalDeviceInlineUniformBlockProperties, VkStructureType::PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_PROPERTIES);
vk_extends!(VkPhysicalDeviceInlineUniformBlockProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkWriteDescriptorSetInlineUniformBlock {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub dataSize: u32,
    pub pData: *const c_void,
}
vk_tagged!(VkWriteDescriptorSetInlineUniformBlock, VkStructureType::WRITE_DESCRIPTOR_SET_INLINE_UNIFORM_BLOCK);
vk_extends!(VkWriteDescriptorSetInlineUniformBlock, VkWriteDescriptorSet);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorPoolInlineUniformBlockCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub maxInlineUniformBlockBindings: u32,
}
vk_tagged!(VkDescriptorPoolInlineUniformBlockCreateInfo, VkStructureType::DESCRIPTOR_POOL_INLINE_UNIFORM_BLOCK_CREATE_INFO);
vk_extends!(VkDescriptorPoolInlineUniformBlockCreateInfo, VkDescriptorPoolCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageFormatListCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub viewFormatCount: u32,
    pub pViewFormats: *const VkFormat,
}
vk_tagged!(VkImageFormatListCreateInfo, VkStructureType::IMAGE_FORMAT_LIST_CREATE_INFO);
vk_extends!(VkImageFormatListCreateInfo, VkImageCreateInfo);
vk_extends!(VkImageFormatListCreateInfo, VkSwapchainCreateInfoKHR);
vk_extends!(VkImageFormatListCreateInfo, VkPhysicalDeviceImageFormatInfo2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance3Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxPerSetDescriptors: u32,
    pub maxMemoryAllocationSize: VkDeviceSize,
}
vk_tagged!(VkPhysicalDeviceMaintenance3Properties, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_3_PROPERTIES);
vk_extends!(VkPhysicalDeviceMaintenance3Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance4Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maintenance4: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMaintenance4Features, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_4_FEATURES);
vk_extends!(VkPhysicalDeviceMaintenance4Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceMaintenance4Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance4Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxBufferSize: VkDeviceSize,
}
vk_tagged!(VkPhysicalDeviceMaintenance4Properties, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_4_PROPERTIES);
vk_extends!(VkPhysicalDeviceMaintenance4Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance5Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maintenance5: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMaintenance5Features, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_5_FEATURES);
vk_extends!(VkPhysicalDeviceMaintenance5Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceMaintenance5Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance5Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub earlyFragmentMultisampleCoverageAfterSampleCounting: VkBool32,
    pub earlyFragmentSampleMaskTestBeforeSampleCounting: VkBool32,
    pub depthStencilSwizzleOneSupport: VkBool32,
    pub polygonModePointSize: VkBool32,
    pub nonStrictSinglePixelWideLinesUseParallelogram: VkBool32,
    pub nonStrictWideLinesUseParallelogram: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMaintenance5Properties, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_5_PROPERTIES);
vk_extends!(VkPhysicalDeviceMaintenance5Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance6Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maintenance6: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMaintenance6Features, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_6_FEATURES);
vk_extends!(VkPhysicalDeviceMaintenance6Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceMaintenance6Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMaintenance6Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub blockTexelViewCompatibleMultipleLayers: VkBool32,
    pub maxCombinedImageSamplerDescriptorCount: u32,
    pub fragmentShadingRateClampCombinerInputs: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMaintenance6Properties, VkStructureType::PHYSICAL_DEVICE_MAINTENANCE_6_PROPERTIES);
vk_extends!(VkPhysicalDeviceMaintenance6Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderingAreaInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub viewMask: u32,
    pub colorAttachmentCount: u32,
    pub pColorAttachmentFormats: *const VkFormat,
    pub depthAttachmentFormat: VkFormat,
    pub stencilAttachmentFormat: VkFormat,
}
vk_tagged!(VkRenderingAreaInfo, VkStructureType::RENDERING_AREA_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetLayoutSupport {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub supported: VkBool32,
}
vk_tagged!(VkDescriptorSetLayoutSupport, VkStructureType::DESCRIPTOR_SET_LAYOUT_SUPPORT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderDrawParametersFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderDrawParameters: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderDrawParametersFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_DRAW_PARAMETERS_FEATURES);
vk_extends!(VkPhysicalDeviceShaderDrawParametersFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderDrawParametersFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderFloat16Int8Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderFloat16: VkBool32,
    pub shaderInt8: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderFloat16Int8Features, VkStructureType::PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES);
vk_extends!(VkPhysicalDeviceShaderFloat16Int8Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderFloat16Int8Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceFloatControlsProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub denormBehaviorIndependence: VkShaderFloatControlsIndependence,
    pub roundingModeIndependence: VkShaderFloatControlsIndependence,
    pub shaderSignedZeroInfNanPreserveFloat16: VkBool32,
    pub shaderSignedZeroInfNanPreserveFloat32: VkBool32,
    pub shaderSignedZeroInfNanPreserveFloat64: VkBool32,
    pub shaderDenormPreserveFloat16: VkBool32,
    pub shaderDenormPreserveFloat32: VkBool32,
    pub shaderDenormPreserveFloat64: VkBool32,
    pub shaderDenormFlushToZeroFloat16: VkBool32,
    pub shaderDenormFlushToZeroFloat32: VkBool32,
    pub shaderDenormFlushToZeroFloat64: VkBool32,
    pub shaderRoundingModeRTEFloat16: VkBool32,
    pub shaderRoundingModeRTEFloat32: VkBool32,
    pub shaderRoundingModeRTEFloat64: VkBool32,
    pub shaderRoundingModeRTZFloat16: VkBool32,
    pub shaderRoundingModeRTZFloat32: VkBool32,
    pub shaderRoundingModeRTZFloat64: VkBool32,
}
vk_tagged!(VkPhysicalDeviceFloatControlsProperties, VkStructureType::PHYSICAL_DEVICE_FLOAT_CONTROLS_PROPERTIES);
vk_extends!(VkPhysicalDeviceFloatControlsProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceHostQueryResetFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub hostQueryReset: VkBool32,
}
vk_tagged!(VkPhysicalDeviceHostQueryResetFeatures, VkStructureType::PHYSICAL_DEVICE_HOST_QUERY_RESET_FEATURES);
vk_extends!(VkPhysicalDeviceHostQueryResetFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceHostQueryResetFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceQueueGlobalPriorityCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub globalPriority: VkQueueGlobalPriority,
}
vk_tagged!(VkDeviceQueueGlobalPriorityCreateInfo, VkStructureType::DEVICE_QUEUE_GLOBAL_PRIORITY_CREATE_INFO);
vk_extends!(VkDeviceQueueGlobalPriorityCreateInfo, VkDeviceQueueCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceGlobalPriorityQueryFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub globalPriorityQuery: VkBool32,
}
vk_tagged!(VkPhysicalDeviceGlobalPriorityQueryFeatures, VkStructureType::PHYSICAL_DEVICE_GLOBAL_PRIORITY_QUERY_FEATURES);
vk_extends!(VkPhysicalDeviceGlobalPriorityQueryFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceGlobalPriorityQueryFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkQueueFamilyGlobalPriorityProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub priorityCount: u32,
    pub priorities: [VkQueueGlobalPriority; VK_MAX_GLOBAL_PRIORITY_SIZE as usize],
}
vk_tagged!(VkQueueFamilyGlobalPriorityProperties, VkStructureType::QUEUE_FAMILY_GLOBAL_PRIORITY_PROPERTIES);
vk_extends!(VkQueueFamilyGlobalPriorityProperties, VkQueueFamilyProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDebugUtilsObjectNameInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub objectType: VkObjectType,
    pub objectHandle: u64,
    pub pObjectName: *const c_char,
}
vk_tagged!(VkDebugUtilsObjectNameInfoEXT, VkStructureType::DEBUG_UTILS_OBJECT_NAME_INFO_EXT);
vk_extends!(VkDebugUtilsObjectNameInfoEXT, VkPipelineShaderStageCreateInfo);
vk_extends!(VkDebugUtilsObjectNameInfoEXT, VkResourceDescriptorInfoEXT);
vk_extends!(VkDebugUtilsObjectNameInfoEXT, VkSamplerCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDebugUtilsObjectTagInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub objectType: VkObjectType,
    pub objectHandle: u64,
    pub tagName: u64,
    pub tagSize: usize,
    pub pTag: *const c_void,
}
vk_tagged!(VkDebugUtilsObjectTagInfoEXT, VkStructureType::DEBUG_UTILS_OBJECT_TAG_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDebugUtilsLabelEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pLabelName: *const c_char,
    pub color: [f32; 4],
}
vk_tagged!(VkDebugUtilsLabelEXT, VkStructureType::DEBUG_UTILS_LABEL_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDebugUtilsMessengerCreateInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDebugUtilsMessengerCreateFlagsEXT,
    pub messageSeverity: VkDebugUtilsMessageSeverityFlagsEXT,
    pub messageType: VkDebugUtilsMessageTypeFlagsEXT,
    pub pfnUserCallback: Option<PFN_vkDebugUtilsMessengerCallbackEXT>,
    pub pUserData: *mut c_void,
}
vk_tagged!(VkDebugUtilsMessengerCreateInfoEXT, VkStructureType::DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT);
vk_extends!(VkDebugUtilsMessengerCreateInfoEXT, VkInstanceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDebugUtilsMessengerCallbackDataEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkDebugUtilsMessengerCallbackDataFlagsEXT,
    pub pMessageIdName: *const c_char,
    pub messageIdNumber: i32,
    pub pMessage: *const c_char,
    pub queueLabelCount: u32,
    pub pQueueLabels: *const VkDebugUtilsLabelEXT,
    pub cmdBufLabelCount: u32,
    pub pCmdBufLabels: *const VkDebugUtilsLabelEXT,
    pub objectCount: u32,
    pub pObjects: *const VkDebugUtilsObjectNameInfoEXT,
}
vk_tagged!(VkDebugUtilsMessengerCallbackDataEXT, VkStructureType::DEBUG_UTILS_MESSENGER_CALLBACK_DATA_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCalibratedTimestampInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub timeDomain: VkTimeDomainKHR,
}
vk_tagged!(VkCalibratedTimestampInfoKHR, VkStructureType::CALIBRATED_TIMESTAMP_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDescriptorIndexingFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderInputAttachmentArrayDynamicIndexing: VkBool32,
    pub shaderUniformTexelBufferArrayDynamicIndexing: VkBool32,
    pub shaderStorageTexelBufferArrayDynamicIndexing: VkBool32,
    pub shaderUniformBufferArrayNonUniformIndexing: VkBool32,
    pub shaderSampledImageArrayNonUniformIndexing: VkBool32,
    pub shaderStorageBufferArrayNonUniformIndexing: VkBool32,
    pub shaderStorageImageArrayNonUniformIndexing: VkBool32,
    pub shaderInputAttachmentArrayNonUniformIndexing: VkBool32,
    pub shaderUniformTexelBufferArrayNonUniformIndexing: VkBool32,
    pub shaderStorageTexelBufferArrayNonUniformIndexing: VkBool32,
    pub descriptorBindingUniformBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingSampledImageUpdateAfterBind: VkBool32,
    pub descriptorBindingStorageImageUpdateAfterBind: VkBool32,
    pub descriptorBindingStorageBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingUniformTexelBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingStorageTexelBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingUpdateUnusedWhilePending: VkBool32,
    pub descriptorBindingPartiallyBound: VkBool32,
    pub descriptorBindingVariableDescriptorCount: VkBool32,
    pub runtimeDescriptorArray: VkBool32,
}
vk_tagged!(VkPhysicalDeviceDescriptorIndexingFeatures, VkStructureType::PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_FEATURES);
vk_extends!(VkPhysicalDeviceDescriptorIndexingFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceDescriptorIndexingFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDescriptorIndexingProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxUpdateAfterBindDescriptorsInAllPools: u32,
    pub shaderUniformBufferArrayNonUniformIndexingNative: VkBool32,
    pub shaderSampledImageArrayNonUniformIndexingNative: VkBool32,
    pub shaderStorageBufferArrayNonUniformIndexingNative: VkBool32,
    pub shaderStorageImageArrayNonUniformIndexingNative: VkBool32,
    pub shaderInputAttachmentArrayNonUniformIndexingNative: VkBool32,
    pub robustBufferAccessUpdateAfterBind: VkBool32,
    pub quadDivergentImplicitLod: VkBool32,
    pub maxPerStageDescriptorUpdateAfterBindSamplers: u32,
    pub maxPerStageDescriptorUpdateAfterBindUniformBuffers: u32,
    pub maxPerStageDescriptorUpdateAfterBindStorageBuffers: u32,
    pub maxPerStageDescriptorUpdateAfterBindSampledImages: u32,
    pub maxPerStageDescriptorUpdateAfterBindStorageImages: u32,
    pub maxPerStageDescriptorUpdateAfterBindInputAttachments: u32,
    pub maxPerStageUpdateAfterBindResources: u32,
    pub maxDescriptorSetUpdateAfterBindSamplers: u32,
    pub maxDescriptorSetUpdateAfterBindUniformBuffers: u32,
    pub maxDescriptorSetUpdateAfterBindUniformBuffersDynamic: u32,
    pub maxDescriptorSetUpdateAfterBindStorageBuffers: u32,
    pub maxDescriptorSetUpdateAfterBindStorageBuffersDynamic: u32,
    pub maxDescriptorSetUpdateAfterBindSampledImages: u32,
    pub maxDescriptorSetUpdateAfterBindStorageImages: u32,
    pub maxDescriptorSetUpdateAfterBindInputAttachments: u32,
}
vk_tagged!(VkPhysicalDeviceDescriptorIndexingProperties, VkStructureType::PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_PROPERTIES);
vk_extends!(VkPhysicalDeviceDescriptorIndexingProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetLayoutBindingFlagsCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub bindingCount: u32,
    pub pBindingFlags: *const VkDescriptorBindingFlags,
}
vk_tagged!(VkDescriptorSetLayoutBindingFlagsCreateInfo, VkStructureType::DESCRIPTOR_SET_LAYOUT_BINDING_FLAGS_CREATE_INFO);
vk_extends!(VkDescriptorSetLayoutBindingFlagsCreateInfo, VkDescriptorSetLayoutCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetVariableDescriptorCountAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub descriptorSetCount: u32,
    pub pDescriptorCounts: *const u32,
}
vk_tagged!(VkDescriptorSetVariableDescriptorCountAllocateInfo, VkStructureType::DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_ALLOCATE_INFO);
vk_extends!(VkDescriptorSetVariableDescriptorCountAllocateInfo, VkDescriptorSetAllocateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetVariableDescriptorCountLayoutSupport {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxVariableDescriptorCount: u32,
}
vk_tagged!(VkDescriptorSetVariableDescriptorCountLayoutSupport, VkStructureType::DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_LAYOUT_SUPPORT);
vk_extends!(VkDescriptorSetVariableDescriptorCountLayoutSupport, VkDescriptorSetLayoutSupport);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAttachmentDescription2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkAttachmentDescriptionFlags,
    pub format: VkFormat,
    pub samples: VkSampleCountFlagBits,
    pub loadOp: VkAttachmentLoadOp,
    pub storeOp: VkAttachmentStoreOp,
    pub stencilLoadOp: VkAttachmentLoadOp,
    pub stencilStoreOp: VkAttachmentStoreOp,
    pub initialLayout: VkImageLayout,
    pub finalLayout: VkImageLayout,
}
vk_tagged!(VkAttachmentDescription2, VkStructureType::ATTACHMENT_DESCRIPTION_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAttachmentReference2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub attachment: u32,
    pub layout: VkImageLayout,
    pub aspectMask: VkImageAspectFlags,
}
vk_tagged!(VkAttachmentReference2, VkStructureType::ATTACHMENT_REFERENCE_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassDescription2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkSubpassDescriptionFlags,
    pub pipelineBindPoint: VkPipelineBindPoint,
    pub viewMask: u32,
    pub inputAttachmentCount: u32,
    pub pInputAttachments: *const VkAttachmentReference2,
    pub colorAttachmentCount: u32,
    pub pColorAttachments: *const VkAttachmentReference2,
    pub pResolveAttachments: *const VkAttachmentReference2,
    pub pDepthStencilAttachment: *const VkAttachmentReference2,
    pub preserveAttachmentCount: u32,
    pub pPreserveAttachments: *const u32,
}
vk_tagged!(VkSubpassDescription2, VkStructureType::SUBPASS_DESCRIPTION_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassDependency2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcSubpass: u32,
    pub dstSubpass: u32,
    pub srcStageMask: VkPipelineStageFlags,
    pub dstStageMask: VkPipelineStageFlags,
    pub srcAccessMask: VkAccessFlags,
    pub dstAccessMask: VkAccessFlags,
    pub dependencyFlags: VkDependencyFlags,
    pub viewOffset: i32,
}
vk_tagged!(VkSubpassDependency2, VkStructureType::SUBPASS_DEPENDENCY_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderPassCreateInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkRenderPassCreateFlags,
    pub attachmentCount: u32,
    pub pAttachments: *const VkAttachmentDescription2,
    pub subpassCount: u32,
    pub pSubpasses: *const VkSubpassDescription2,
    pub dependencyCount: u32,
    pub pDependencies: *const VkSubpassDependency2,
    pub correlatedViewMaskCount: u32,
    pub pCorrelatedViewMasks: *const u32,
}
vk_tagged!(VkRenderPassCreateInfo2, VkStructureType::RENDER_PASS_CREATE_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassBeginInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub contents: VkSubpassContents,
}
vk_tagged!(VkSubpassBeginInfo, VkStructureType::SUBPASS_BEGIN_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassEndInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
}
vk_tagged!(VkSubpassEndInfo, VkStructureType::SUBPASS_END_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceTimelineSemaphoreFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub timelineSemaphore: VkBool32,
}
vk_tagged!(VkPhysicalDeviceTimelineSemaphoreFeatures, VkStructureType::PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_FEATURES);
vk_extends!(VkPhysicalDeviceTimelineSemaphoreFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceTimelineSemaphoreFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceTimelineSemaphoreProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxTimelineSemaphoreValueDifference: u64,
}
vk_tagged!(VkPhysicalDeviceTimelineSemaphoreProperties, VkStructureType::PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_PROPERTIES);
vk_extends!(VkPhysicalDeviceTimelineSemaphoreProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSemaphoreTypeCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub semaphoreType: VkSemaphoreType,
    pub initialValue: u64,
}
vk_tagged!(VkSemaphoreTypeCreateInfo, VkStructureType::SEMAPHORE_TYPE_CREATE_INFO);
vk_extends!(VkSemaphoreTypeCreateInfo, VkSemaphoreCreateInfo);
vk_extends!(VkSemaphoreTypeCreateInfo, VkPhysicalDeviceExternalSemaphoreInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkTimelineSemaphoreSubmitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub waitSemaphoreValueCount: u32,
    pub pWaitSemaphoreValues: *const u64,
    pub signalSemaphoreValueCount: u32,
    pub pSignalSemaphoreValues: *const u64,
}
vk_tagged!(VkTimelineSemaphoreSubmitInfo, VkStructureType::TIMELINE_SEMAPHORE_SUBMIT_INFO);
vk_extends!(VkTimelineSemaphoreSubmitInfo, VkSubmitInfo);
vk_extends!(VkTimelineSemaphoreSubmitInfo, VkBindSparseInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSemaphoreWaitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkSemaphoreWaitFlags,
    pub semaphoreCount: u32,
    pub pSemaphores: *const VkSemaphore,
    pub pValues: *const u64,
}
vk_tagged!(VkSemaphoreWaitInfo, VkStructureType::SEMAPHORE_WAIT_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSemaphoreSignalInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub semaphore: VkSemaphore,
    pub value: u64,
}
vk_tagged!(VkSemaphoreSignalInfo, VkStructureType::SEMAPHORE_SIGNAL_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkVertexInputBindingDivisorDescription {
    pub binding: u32,
    pub divisor: u32,
}
vk_zeroed_default!(VkVertexInputBindingDivisorDescription);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineVertexInputDivisorStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub vertexBindingDivisorCount: u32,
    pub pVertexBindingDivisors: *const VkVertexInputBindingDivisorDescription,
}
vk_tagged!(VkPipelineVertexInputDivisorStateCreateInfo, VkStructureType::PIPELINE_VERTEX_INPUT_DIVISOR_STATE_CREATE_INFO);
vk_extends!(VkPipelineVertexInputDivisorStateCreateInfo, VkPipelineVertexInputStateCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVertexAttributeDivisorProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxVertexAttribDivisor: u32,
    pub supportsNonZeroFirstInstance: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVertexAttributeDivisorProperties, VkStructureType::PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_PROPERTIES);
vk_extends!(VkPhysicalDeviceVertexAttributeDivisorProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevice8BitStorageFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub storageBuffer8BitAccess: VkBool32,
    pub uniformAndStorageBuffer8BitAccess: VkBool32,
    pub storagePushConstant8: VkBool32,
}
vk_tagged!(VkPhysicalDevice8BitStorageFeatures, VkStructureType::PHYSICAL_DEVICE_8BIT_STORAGE_FEATURES);
vk_extends!(VkPhysicalDevice8BitStorageFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevice8BitStorageFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkanMemoryModelFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub vulkanMemoryModel: VkBool32,
    pub vulkanMemoryModelDeviceScope: VkBool32,
    pub vulkanMemoryModelAvailabilityVisibilityChains: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVulkanMemoryModelFeatures, VkStructureType::PHYSICAL_DEVICE_VULKAN_MEMORY_MODEL_FEATURES);
vk_extends!(VkPhysicalDeviceVulkanMemoryModelFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVulkanMemoryModelFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderAtomicInt64Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderBufferInt64Atomics: VkBool32,
    pub shaderSharedInt64Atomics: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderAtomicInt64Features, VkStructureType::PHYSICAL_DEVICE_SHADER_ATOMIC_INT64_FEATURES);
vk_extends!(VkPhysicalDeviceShaderAtomicInt64Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderAtomicInt64Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVertexAttributeDivisorFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub vertexAttributeInstanceRateDivisor: VkBool32,
    pub vertexAttributeInstanceRateZeroDivisor: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVertexAttributeDivisorFeatures, VkStructureType::PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_FEATURES);
vk_extends!(VkPhysicalDeviceVertexAttributeDivisorFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVertexAttributeDivisorFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDepthStencilResolveProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub supportedDepthResolveModes: VkResolveModeFlags,
    pub supportedStencilResolveModes: VkResolveModeFlags,
    pub independentResolveNone: VkBool32,
    pub independentResolve: VkBool32,
}
vk_tagged!(VkPhysicalDeviceDepthStencilResolveProperties, VkStructureType::PHYSICAL_DEVICE_DEPTH_STENCIL_RESOLVE_PROPERTIES);
vk_extends!(VkPhysicalDeviceDepthStencilResolveProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubpassDescriptionDepthStencilResolve {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub depthResolveMode: VkResolveModeFlagBits,
    pub stencilResolveMode: VkResolveModeFlagBits,
    pub pDepthStencilResolveAttachment: *const VkAttachmentReference2,
}
vk_tagged!(VkSubpassDescriptionDepthStencilResolve, VkStructureType::SUBPASS_DESCRIPTION_DEPTH_STENCIL_RESOLVE);
vk_extends!(VkSubpassDescriptionDepthStencilResolve, VkSubpassDescription2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMeshShaderFeaturesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub taskShader: VkBool32,
    pub meshShader: VkBool32,
    pub multiviewMeshShader: VkBool32,
    pub primitiveFragmentShadingRateMeshShader: VkBool32,
    pub meshShaderQueries: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMeshShaderFeaturesEXT, VkStructureType::PHYSICAL_DEVICE_MESH_SHADER_FEATURES_EXT);
vk_extends!(VkPhysicalDeviceMeshShaderFeaturesEXT, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceMeshShaderFeaturesEXT, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceMeshShaderPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxTaskWorkGroupTotalCount: u32,
    pub maxTaskWorkGroupCount: [u32; 3],
    pub maxTaskWorkGroupInvocations: u32,
    pub maxTaskWorkGroupSize: [u32; 3],
    pub maxTaskPayloadSize: u32,
    pub maxTaskSharedMemorySize: u32,
    pub maxTaskPayloadAndSharedMemorySize: u32,
    pub maxMeshWorkGroupTotalCount: u32,
    pub maxMeshWorkGroupCount: [u32; 3],
    pub maxMeshWorkGroupInvocations: u32,
    pub maxMeshWorkGroupSize: [u32; 3],
    pub maxMeshSharedMemorySize: u32,
    pub maxMeshPayloadAndSharedMemorySize: u32,
    pub maxMeshOutputMemorySize: u32,
    pub maxMeshPayloadAndOutputMemorySize: u32,
    pub maxMeshOutputComponents: u32,
    pub maxMeshOutputVertices: u32,
    pub maxMeshOutputPrimitives: u32,
    pub maxMeshOutputLayers: u32,
    pub maxMeshMultiviewViewCount: u32,
    pub meshOutputPerVertexGranularity: u32,
    pub meshOutputPerPrimitiveGranularity: u32,
    pub maxPreferredTaskWorkGroupInvocations: u32,
    pub maxPreferredMeshWorkGroupInvocations: u32,
    pub prefersLocalInvocationVertexOutput: VkBool32,
    pub prefersLocalInvocationPrimitiveOutput: VkBool32,
    pub prefersCompactVertexOutput: VkBool32,
    pub prefersCompactPrimitiveOutput: VkBool32,
}
vk_tagged!(VkPhysicalDeviceMeshShaderPropertiesEXT, VkStructureType::PHYSICAL_DEVICE_MESH_SHADER_PROPERTIES_EXT);
vk_extends!(VkPhysicalDeviceMeshShaderPropertiesEXT, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrawMeshTasksIndirectCommandEXT {
    pub groupCountX: u32,
    pub groupCountY: u32,
    pub groupCountZ: u32,
}
vk_zeroed_default!(VkDrawMeshTasksIndirectCommandEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkWriteDescriptorSetAccelerationStructureKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub accelerationStructureCount: u32,
    pub pAccelerationStructures: *const VkAccelerationStructureKHR,
}
vk_tagged!(VkWriteDescriptorSetAccelerationStructureKHR, VkStructureType::WRITE_DESCRIPTOR_SET_ACCELERATION_STRUCTURE_KHR);
vk_extends!(VkWriteDescriptorSetAccelerationStructureKHR, VkWriteDescriptorSet);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceAccelerationStructureFeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub accelerationStructure: VkBool32,
    pub accelerationStructureCaptureReplay: VkBool32,
    pub accelerationStructureIndirectBuild: VkBool32,
    pub accelerationStructureHostCommands: VkBool32,
    pub descriptorBindingAccelerationStructureUpdateAfterBind: VkBool32,
}
vk_tagged!(VkPhysicalDeviceAccelerationStructureFeaturesKHR, VkStructureType::PHYSICAL_DEVICE_ACCELERATION_STRUCTURE_FEATURES_KHR);
vk_extends!(VkPhysicalDeviceAccelerationStructureFeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceAccelerationStructureFeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceRayQueryFeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub rayQuery: VkBool32,
}
vk_tagged!(VkPhysicalDeviceRayQueryFeaturesKHR, VkStructureType::PHYSICAL_DEVICE_RAY_QUERY_FEATURES_KHR);
vk_extends!(VkPhysicalDeviceRayQueryFeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceRayQueryFeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceAccelerationStructurePropertiesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub maxGeometryCount: u64,
    pub maxInstanceCount: u64,
    pub maxPrimitiveCount: u64,
    pub maxPerStageDescriptorAccelerationStructures: u32,
    pub maxPerStageDescriptorUpdateAfterBindAccelerationStructures: u32,
    pub maxDescriptorSetAccelerationStructures: u32,
    pub maxDescriptorSetUpdateAfterBindAccelerationStructures: u32,
    pub minAccelerationStructureScratchOffsetAlignment: u32,
}
vk_tagged!(VkPhysicalDeviceAccelerationStructurePropertiesKHR, VkStructureType::PHYSICAL_DEVICE_ACCELERATION_STRUCTURE_PROPERTIES_KHR);
vk_extends!(VkPhysicalDeviceAccelerationStructurePropertiesKHR, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrmFormatModifierPropertiesListEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub drmFormatModifierCount: u32,
    pub pDrmFormatModifierProperties: *mut VkDrmFormatModifierPropertiesEXT,
}
vk_tagged!(VkDrmFormatModifierPropertiesListEXT, VkStructureType::DRM_FORMAT_MODIFIER_PROPERTIES_LIST_EXT);
vk_extends!(VkDrmFormatModifierPropertiesListEXT, VkFormatProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrmFormatModifierPropertiesEXT {
    pub drmFormatModifier: u64,
    pub drmFormatModifierPlaneCount: u32,
    pub drmFormatModifierTilingFeatures: VkFormatFeatureFlags,
}
vk_zeroed_default!(VkDrmFormatModifierPropertiesEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceImageDrmFormatModifierInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub drmFormatModifier: u64,
    pub sharingMode: VkSharingMode,
    pub queueFamilyIndexCount: u32,
    pub pQueueFamilyIndices: *const u32,
}
vk_tagged!(VkPhysicalDeviceImageDrmFormatModifierInfoEXT, VkStructureType::PHYSICAL_DEVICE_IMAGE_DRM_FORMAT_MODIFIER_INFO_EXT);
vk_extends!(VkPhysicalDeviceImageDrmFormatModifierInfoEXT, VkPhysicalDeviceImageFormatInfo2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageDrmFormatModifierListCreateInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub drmFormatModifierCount: u32,
    pub pDrmFormatModifiers: *const u64,
}
vk_tagged!(VkImageDrmFormatModifierListCreateInfoEXT, VkStructureType::IMAGE_DRM_FORMAT_MODIFIER_LIST_CREATE_INFO_EXT);
vk_extends!(VkImageDrmFormatModifierListCreateInfoEXT, VkImageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageDrmFormatModifierExplicitCreateInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub drmFormatModifier: u64,
    pub drmFormatModifierPlaneCount: u32,
    pub pPlaneLayouts: *const VkSubresourceLayout,
}
vk_tagged!(VkImageDrmFormatModifierExplicitCreateInfoEXT, VkStructureType::IMAGE_DRM_FORMAT_MODIFIER_EXPLICIT_CREATE_INFO_EXT);
vk_extends!(VkImageDrmFormatModifierExplicitCreateInfoEXT, VkImageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageDrmFormatModifierPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub drmFormatModifier: u64,
}
vk_tagged!(VkImageDrmFormatModifierPropertiesEXT, VkStructureType::IMAGE_DRM_FORMAT_MODIFIER_PROPERTIES_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageStencilUsageCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub stencilUsage: VkImageUsageFlags,
}
vk_tagged!(VkImageStencilUsageCreateInfo, VkStructureType::IMAGE_STENCIL_USAGE_CREATE_INFO);
vk_extends!(VkImageStencilUsageCreateInfo, VkImageCreateInfo);
vk_extends!(VkImageStencilUsageCreateInfo, VkPhysicalDeviceImageFormatInfo2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceScalarBlockLayoutFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub scalarBlockLayout: VkBool32,
}
vk_tagged!(VkPhysicalDeviceScalarBlockLayoutFeatures, VkStructureType::PHYSICAL_DEVICE_SCALAR_BLOCK_LAYOUT_FEATURES);
vk_extends!(VkPhysicalDeviceScalarBlockLayoutFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceScalarBlockLayoutFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceUniformBufferStandardLayoutFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub uniformBufferStandardLayout: VkBool32,
}
vk_tagged!(VkPhysicalDeviceUniformBufferStandardLayoutFeatures, VkStructureType::PHYSICAL_DEVICE_UNIFORM_BUFFER_STANDARD_LAYOUT_FEATURES);
vk_extends!(VkPhysicalDeviceUniformBufferStandardLayoutFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceUniformBufferStandardLayoutFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceBufferDeviceAddressFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub bufferDeviceAddress: VkBool32,
    pub bufferDeviceAddressCaptureReplay: VkBool32,
    pub bufferDeviceAddressMultiDevice: VkBool32,
}
vk_tagged!(VkPhysicalDeviceBufferDeviceAddressFeatures, VkStructureType::PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES);
vk_extends!(VkPhysicalDeviceBufferDeviceAddressFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceBufferDeviceAddressFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferDeviceAddressInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub buffer: VkBuffer,
}
vk_tagged!(VkBufferDeviceAddressInfo, VkStructureType::BUFFER_DEVICE_ADDRESS_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferOpaqueCaptureAddressCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub opaqueCaptureAddress: u64,
}
vk_tagged!(VkBufferOpaqueCaptureAddressCreateInfo, VkStructureType::BUFFER_OPAQUE_CAPTURE_ADDRESS_CREATE_INFO);
vk_extends!(VkBufferOpaqueCaptureAddressCreateInfo, VkBufferCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceImagelessFramebufferFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub imagelessFramebuffer: VkBool32,
}
vk_tagged!(VkPhysicalDeviceImagelessFramebufferFeatures, VkStructureType::PHYSICAL_DEVICE_IMAGELESS_FRAMEBUFFER_FEATURES);
vk_extends!(VkPhysicalDeviceImagelessFramebufferFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceImagelessFramebufferFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFramebufferAttachmentsCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub attachmentImageInfoCount: u32,
    pub pAttachmentImageInfos: *const VkFramebufferAttachmentImageInfo,
}
vk_tagged!(VkFramebufferAttachmentsCreateInfo, VkStructureType::FRAMEBUFFER_ATTACHMENTS_CREATE_INFO);
vk_extends!(VkFramebufferAttachmentsCreateInfo, VkFramebufferCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFramebufferAttachmentImageInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkImageCreateFlags,
    pub usage: VkImageUsageFlags,
    pub width: u32,
    pub height: u32,
    pub layerCount: u32,
    pub viewFormatCount: u32,
    pub pViewFormats: *const VkFormat,
}
vk_tagged!(VkFramebufferAttachmentImageInfo, VkStructureType::FRAMEBUFFER_ATTACHMENT_IMAGE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderPassAttachmentBeginInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub attachmentCount: u32,
    pub pAttachments: *const VkImageView,
}
vk_tagged!(VkRenderPassAttachmentBeginInfo, VkStructureType::RENDER_PASS_ATTACHMENT_BEGIN_INFO);
vk_extends!(VkRenderPassAttachmentBeginInfo, VkRenderPassBeginInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceTextureCompressionASTCHDRFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub textureCompressionASTC_HDR: VkBool32,
}
vk_tagged!(VkPhysicalDeviceTextureCompressionASTCHDRFeatures, VkStructureType::PHYSICAL_DEVICE_TEXTURE_COMPRESSION_ASTC_HDR_FEATURES);
vk_extends!(VkPhysicalDeviceTextureCompressionASTCHDRFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceTextureCompressionASTCHDRFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineCreationFeedback {
    pub flags: VkPipelineCreationFeedbackFlags,
    pub duration: u64,
}
vk_zeroed_default!(VkPipelineCreationFeedback);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineCreationFeedbackCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pPipelineCreationFeedback: *mut VkPipelineCreationFeedback,
    pub pipelineStageCreationFeedbackCount: u32,
    pub pPipelineStageCreationFeedbacks: *mut VkPipelineCreationFeedback,
}
vk_tagged!(VkPipelineCreationFeedbackCreateInfo, VkStructureType::PIPELINE_CREATION_FEEDBACK_CREATE_INFO);
vk_extends!(VkPipelineCreationFeedbackCreateInfo, VkGraphicsPipelineCreateInfo);
vk_extends!(VkPipelineCreationFeedbackCreateInfo, VkComputePipelineCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceIndexTypeUint8Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub indexTypeUint8: VkBool32,
}
vk_tagged!(VkPhysicalDeviceIndexTypeUint8Features, VkStructureType::PHYSICAL_DEVICE_INDEX_TYPE_UINT8_FEATURES);
vk_extends!(VkPhysicalDeviceIndexTypeUint8Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceIndexTypeUint8Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSeparateDepthStencilLayoutsFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub separateDepthStencilLayouts: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSeparateDepthStencilLayoutsFeatures, VkStructureType::PHYSICAL_DEVICE_SEPARATE_DEPTH_STENCIL_LAYOUTS_FEATURES);
vk_extends!(VkPhysicalDeviceSeparateDepthStencilLayoutsFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceSeparateDepthStencilLayoutsFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAttachmentReferenceStencilLayout {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub stencilLayout: VkImageLayout,
}
vk_tagged!(VkAttachmentReferenceStencilLayout, VkStructureType::ATTACHMENT_REFERENCE_STENCIL_LAYOUT);
vk_extends!(VkAttachmentReferenceStencilLayout, VkAttachmentReference2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAttachmentDescriptionStencilLayout {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub stencilInitialLayout: VkImageLayout,
    pub stencilFinalLayout: VkImageLayout,
}
vk_tagged!(VkAttachmentDescriptionStencilLayout, VkStructureType::ATTACHMENT_DESCRIPTION_STENCIL_LAYOUT);
vk_extends!(VkAttachmentDescriptionStencilLayout, VkAttachmentDescription2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderDemoteToHelperInvocationFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderDemoteToHelperInvocation: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderDemoteToHelperInvocationFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_DEMOTE_TO_HELPER_INVOCATION_FEATURES);
vk_extends!(VkPhysicalDeviceShaderDemoteToHelperInvocationFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderDemoteToHelperInvocationFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceTexelBufferAlignmentProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub storageTexelBufferOffsetAlignmentBytes: VkDeviceSize,
    pub storageTexelBufferOffsetSingleTexelAlignment: VkBool32,
    pub uniformTexelBufferOffsetAlignmentBytes: VkDeviceSize,
    pub uniformTexelBufferOffsetSingleTexelAlignment: VkBool32,
}
vk_tagged!(VkPhysicalDeviceTexelBufferAlignmentProperties, VkStructureType::PHYSICAL_DEVICE_TEXEL_BUFFER_ALIGNMENT_PROPERTIES);
vk_extends!(VkPhysicalDeviceTexelBufferAlignmentProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSubgroupSizeControlFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub subgroupSizeControl: VkBool32,
    pub computeFullSubgroups: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSubgroupSizeControlFeatures, VkStructureType::PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES);
vk_extends!(VkPhysicalDeviceSubgroupSizeControlFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceSubgroupSizeControlFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSubgroupSizeControlProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub minSubgroupSize: u32,
    pub maxSubgroupSize: u32,
    pub maxComputeWorkgroupSubgroups: u32,
    pub requiredSubgroupSizeStages: VkShaderStageFlags,
}
vk_tagged!(VkPhysicalDeviceSubgroupSizeControlProperties, VkStructureType::PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_PROPERTIES);
vk_extends!(VkPhysicalDeviceSubgroupSizeControlProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineShaderStageRequiredSubgroupSizeCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub requiredSubgroupSize: u32,
}
vk_tagged!(VkPipelineShaderStageRequiredSubgroupSizeCreateInfo, VkStructureType::PIPELINE_SHADER_STAGE_REQUIRED_SUBGROUP_SIZE_CREATE_INFO);
vk_extends!(VkPipelineShaderStageRequiredSubgroupSizeCreateInfo, VkPipelineShaderStageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryOpaqueCaptureAddressAllocateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub opaqueCaptureAddress: u64,
}
vk_tagged!(VkMemoryOpaqueCaptureAddressAllocateInfo, VkStructureType::MEMORY_OPAQUE_CAPTURE_ADDRESS_ALLOCATE_INFO);
vk_extends!(VkMemoryOpaqueCaptureAddressAllocateInfo, VkMemoryAllocateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceMemoryOpaqueCaptureAddressInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub memory: VkDeviceMemory,
}
vk_tagged!(VkDeviceMemoryOpaqueCaptureAddressInfo, VkStructureType::DEVICE_MEMORY_OPAQUE_CAPTURE_ADDRESS_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceLineRasterizationFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub rectangularLines: VkBool32,
    pub bresenhamLines: VkBool32,
    pub smoothLines: VkBool32,
    pub stippledRectangularLines: VkBool32,
    pub stippledBresenhamLines: VkBool32,
    pub stippledSmoothLines: VkBool32,
}
vk_tagged!(VkPhysicalDeviceLineRasterizationFeatures, VkStructureType::PHYSICAL_DEVICE_LINE_RASTERIZATION_FEATURES);
vk_extends!(VkPhysicalDeviceLineRasterizationFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceLineRasterizationFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceLineRasterizationProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub lineSubPixelPrecisionBits: u32,
}
vk_tagged!(VkPhysicalDeviceLineRasterizationProperties, VkStructureType::PHYSICAL_DEVICE_LINE_RASTERIZATION_PROPERTIES);
vk_extends!(VkPhysicalDeviceLineRasterizationProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineRasterizationLineStateCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub lineRasterizationMode: VkLineRasterizationMode,
    pub stippledLineEnable: VkBool32,
    pub lineStippleFactor: u32,
    pub lineStipplePattern: u16,
}
vk_tagged!(VkPipelineRasterizationLineStateCreateInfo, VkStructureType::PIPELINE_RASTERIZATION_LINE_STATE_CREATE_INFO);
vk_extends!(VkPipelineRasterizationLineStateCreateInfo, VkPipelineRasterizationStateCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePipelineCreationCacheControlFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipelineCreationCacheControl: VkBool32,
}
vk_tagged!(VkPhysicalDevicePipelineCreationCacheControlFeatures, VkStructureType::PHYSICAL_DEVICE_PIPELINE_CREATION_CACHE_CONTROL_FEATURES);
vk_extends!(VkPhysicalDevicePipelineCreationCacheControlFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePipelineCreationCacheControlFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan11Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub storageBuffer16BitAccess: VkBool32,
    pub uniformAndStorageBuffer16BitAccess: VkBool32,
    pub storagePushConstant16: VkBool32,
    pub storageInputOutput16: VkBool32,
    pub multiview: VkBool32,
    pub multiviewGeometryShader: VkBool32,
    pub multiviewTessellationShader: VkBool32,
    pub variablePointersStorageBuffer: VkBool32,
    pub variablePointers: VkBool32,
    pub protectedMemory: VkBool32,
    pub samplerYcbcrConversion: VkBool32,
    pub shaderDrawParameters: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVulkan11Features, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_1_FEATURES);
vk_extends!(VkPhysicalDeviceVulkan11Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVulkan11Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan11Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub deviceUUID: [u8; VK_UUID_SIZE as usize],
    pub driverUUID: [u8; VK_UUID_SIZE as usize],
    pub deviceLUID: [u8; VK_LUID_SIZE as usize],
    pub deviceNodeMask: u32,
    pub deviceLUIDValid: VkBool32,
    pub subgroupSize: u32,
    pub subgroupSupportedStages: VkShaderStageFlags,
    pub subgroupSupportedOperations: VkSubgroupFeatureFlags,
    pub subgroupQuadOperationsInAllStages: VkBool32,
    pub pointClippingBehavior: VkPointClippingBehavior,
    pub maxMultiviewViewCount: u32,
    pub maxMultiviewInstanceIndex: u32,
    pub protectedNoFault: VkBool32,
    pub maxPerSetDescriptors: u32,
    pub maxMemoryAllocationSize: VkDeviceSize,
}
vk_tagged!(VkPhysicalDeviceVulkan11Properties, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_1_PROPERTIES);
vk_extends!(VkPhysicalDeviceVulkan11Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan12Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub samplerMirrorClampToEdge: VkBool32,
    pub drawIndirectCount: VkBool32,
    pub storageBuffer8BitAccess: VkBool32,
    pub uniformAndStorageBuffer8BitAccess: VkBool32,
    pub storagePushConstant8: VkBool32,
    pub shaderBufferInt64Atomics: VkBool32,
    pub shaderSharedInt64Atomics: VkBool32,
    pub shaderFloat16: VkBool32,
    pub shaderInt8: VkBool32,
    pub descriptorIndexing: VkBool32,
    pub shaderInputAttachmentArrayDynamicIndexing: VkBool32,
    pub shaderUniformTexelBufferArrayDynamicIndexing: VkBool32,
    pub shaderStorageTexelBufferArrayDynamicIndexing: VkBool32,
    pub shaderUniformBufferArrayNonUniformIndexing: VkBool32,
    pub shaderSampledImageArrayNonUniformIndexing: VkBool32,
    pub shaderStorageBufferArrayNonUniformIndexing: VkBool32,
    pub shaderStorageImageArrayNonUniformIndexing: VkBool32,
    pub shaderInputAttachmentArrayNonUniformIndexing: VkBool32,
    pub shaderUniformTexelBufferArrayNonUniformIndexing: VkBool32,
    pub shaderStorageTexelBufferArrayNonUniformIndexing: VkBool32,
    pub descriptorBindingUniformBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingSampledImageUpdateAfterBind: VkBool32,
    pub descriptorBindingStorageImageUpdateAfterBind: VkBool32,
    pub descriptorBindingStorageBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingUniformTexelBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingStorageTexelBufferUpdateAfterBind: VkBool32,
    pub descriptorBindingUpdateUnusedWhilePending: VkBool32,
    pub descriptorBindingPartiallyBound: VkBool32,
    pub descriptorBindingVariableDescriptorCount: VkBool32,
    pub runtimeDescriptorArray: VkBool32,
    pub samplerFilterMinmax: VkBool32,
    pub scalarBlockLayout: VkBool32,
    pub imagelessFramebuffer: VkBool32,
    pub uniformBufferStandardLayout: VkBool32,
    pub shaderSubgroupExtendedTypes: VkBool32,
    pub separateDepthStencilLayouts: VkBool32,
    pub hostQueryReset: VkBool32,
    pub timelineSemaphore: VkBool32,
    pub bufferDeviceAddress: VkBool32,
    pub bufferDeviceAddressCaptureReplay: VkBool32,
    pub bufferDeviceAddressMultiDevice: VkBool32,
    pub vulkanMemoryModel: VkBool32,
    pub vulkanMemoryModelDeviceScope: VkBool32,
    pub vulkanMemoryModelAvailabilityVisibilityChains: VkBool32,
    pub shaderOutputViewportIndex: VkBool32,
    pub shaderOutputLayer: VkBool32,
    pub subgroupBroadcastDynamicId: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVulkan12Features, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_2_FEATURES);
vk_extends!(VkPhysicalDeviceVulkan12Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVulkan12Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan12Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub driverID: VkDriverId,
    pub driverName: [c_char; VK_MAX_DRIVER_NAME_SIZE as usize],
    pub driverInfo: [c_char; VK_MAX_DRIVER_INFO_SIZE as usize],
    pub conformanceVersion: VkConformanceVersion,
    pub denormBehaviorIndependence: VkShaderFloatControlsIndependence,
    pub roundingModeIndependence: VkShaderFloatControlsIndependence,
    pub shaderSignedZeroInfNanPreserveFloat16: VkBool32,
    pub shaderSignedZeroInfNanPreserveFloat32: VkBool32,
    pub shaderSignedZeroInfNanPreserveFloat64: VkBool32,
    pub shaderDenormPreserveFloat16: VkBool32,
    pub shaderDenormPreserveFloat32: VkBool32,
    pub shaderDenormPreserveFloat64: VkBool32,
    pub shaderDenormFlushToZeroFloat16: VkBool32,
    pub shaderDenormFlushToZeroFloat32: VkBool32,
    pub shaderDenormFlushToZeroFloat64: VkBool32,
    pub shaderRoundingModeRTEFloat16: VkBool32,
    pub shaderRoundingModeRTEFloat32: VkBool32,
    pub shaderRoundingModeRTEFloat64: VkBool32,
    pub shaderRoundingModeRTZFloat16: VkBool32,
    pub shaderRoundingModeRTZFloat32: VkBool32,
    pub shaderRoundingModeRTZFloat64: VkBool32,
    pub maxUpdateAfterBindDescriptorsInAllPools: u32,
    pub shaderUniformBufferArrayNonUniformIndexingNative: VkBool32,
    pub shaderSampledImageArrayNonUniformIndexingNative: VkBool32,
    pub shaderStorageBufferArrayNonUniformIndexingNative: VkBool32,
    pub shaderStorageImageArrayNonUniformIndexingNative: VkBool32,
    pub shaderInputAttachmentArrayNonUniformIndexingNative: VkBool32,
    pub robustBufferAccessUpdateAfterBind: VkBool32,
    pub quadDivergentImplicitLod: VkBool32,
    pub maxPerStageDescriptorUpdateAfterBindSamplers: u32,
    pub maxPerStageDescriptorUpdateAfterBindUniformBuffers: u32,
    pub maxPerStageDescriptorUpdateAfterBindStorageBuffers: u32,
    pub maxPerStageDescriptorUpdateAfterBindSampledImages: u32,
    pub maxPerStageDescriptorUpdateAfterBindStorageImages: u32,
    pub maxPerStageDescriptorUpdateAfterBindInputAttachments: u32,
    pub maxPerStageUpdateAfterBindResources: u32,
    pub maxDescriptorSetUpdateAfterBindSamplers: u32,
    pub maxDescriptorSetUpdateAfterBindUniformBuffers: u32,
    pub maxDescriptorSetUpdateAfterBindUniformBuffersDynamic: u32,
    pub maxDescriptorSetUpdateAfterBindStorageBuffers: u32,
    pub maxDescriptorSetUpdateAfterBindStorageBuffersDynamic: u32,
    pub maxDescriptorSetUpdateAfterBindSampledImages: u32,
    pub maxDescriptorSetUpdateAfterBindStorageImages: u32,
    pub maxDescriptorSetUpdateAfterBindInputAttachments: u32,
    pub supportedDepthResolveModes: VkResolveModeFlags,
    pub supportedStencilResolveModes: VkResolveModeFlags,
    pub independentResolveNone: VkBool32,
    pub independentResolve: VkBool32,
    pub filterMinmaxSingleComponentFormats: VkBool32,
    pub filterMinmaxImageComponentMapping: VkBool32,
    pub maxTimelineSemaphoreValueDifference: u64,
    pub framebufferIntegerColorSampleCounts: VkSampleCountFlags,
}
vk_tagged!(VkPhysicalDeviceVulkan12Properties, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_2_PROPERTIES);
vk_extends!(VkPhysicalDeviceVulkan12Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan13Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub robustImageAccess: VkBool32,
    pub inlineUniformBlock: VkBool32,
    pub descriptorBindingInlineUniformBlockUpdateAfterBind: VkBool32,
    pub pipelineCreationCacheControl: VkBool32,
    pub privateData: VkBool32,
    pub shaderDemoteToHelperInvocation: VkBool32,
    pub shaderTerminateInvocation: VkBool32,
    pub subgroupSizeControl: VkBool32,
    pub computeFullSubgroups: VkBool32,
    pub synchronization2: VkBool32,
    pub textureCompressionASTC_HDR: VkBool32,
    pub shaderZeroInitializeWorkgroupMemory: VkBool32,
    pub dynamicRendering: VkBool32,
    pub shaderIntegerDotProduct: VkBool32,
    pub maintenance4: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVulkan13Features, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES);
vk_extends!(VkPhysicalDeviceVulkan13Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVulkan13Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan13Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub minSubgroupSize: u32,
    pub maxSubgroupSize: u32,
    pub maxComputeWorkgroupSubgroups: u32,
    pub requiredSubgroupSizeStages: VkShaderStageFlags,
    pub maxInlineUniformBlockSize: u32,
    pub maxPerStageDescriptorInlineUniformBlocks: u32,
    pub maxPerStageDescriptorUpdateAfterBindInlineUniformBlocks: u32,
    pub maxDescriptorSetInlineUniformBlocks: u32,
    pub maxDescriptorSetUpdateAfterBindInlineUniformBlocks: u32,
    pub maxInlineUniformTotalSize: u32,
    pub integerDotProduct8BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct8BitSignedAccelerated: VkBool32,
    pub integerDotProduct8BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct4x8BitPackedUnsignedAccelerated: VkBool32,
    pub integerDotProduct4x8BitPackedSignedAccelerated: VkBool32,
    pub integerDotProduct4x8BitPackedMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct16BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct16BitSignedAccelerated: VkBool32,
    pub integerDotProduct16BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct32BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct32BitSignedAccelerated: VkBool32,
    pub integerDotProduct32BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct64BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct64BitSignedAccelerated: VkBool32,
    pub integerDotProduct64BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating8BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating8BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating8BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating4x8BitPackedUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating4x8BitPackedSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating4x8BitPackedMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating16BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating16BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating16BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating32BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating32BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating32BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating64BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating64BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating64BitMixedSignednessAccelerated: VkBool32,
    pub storageTexelBufferOffsetAlignmentBytes: VkDeviceSize,
    pub storageTexelBufferOffsetSingleTexelAlignment: VkBool32,
    pub uniformTexelBufferOffsetAlignmentBytes: VkDeviceSize,
    pub uniformTexelBufferOffsetSingleTexelAlignment: VkBool32,
    pub maxBufferSize: VkDeviceSize,
}
vk_tagged!(VkPhysicalDeviceVulkan13Properties, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_3_PROPERTIES);
vk_extends!(VkPhysicalDeviceVulkan13Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan14Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub globalPriorityQuery: VkBool32,
    pub shaderSubgroupRotate: VkBool32,
    pub shaderSubgroupRotateClustered: VkBool32,
    pub shaderFloatControls2: VkBool32,
    pub shaderExpectAssume: VkBool32,
    pub rectangularLines: VkBool32,
    pub bresenhamLines: VkBool32,
    pub smoothLines: VkBool32,
    pub stippledRectangularLines: VkBool32,
    pub stippledBresenhamLines: VkBool32,
    pub stippledSmoothLines: VkBool32,
    pub vertexAttributeInstanceRateDivisor: VkBool32,
    pub vertexAttributeInstanceRateZeroDivisor: VkBool32,
    pub indexTypeUint8: VkBool32,
    pub dynamicRenderingLocalRead: VkBool32,
    pub maintenance5: VkBool32,
    pub maintenance6: VkBool32,
    pub pipelineProtectedAccess: VkBool32,
    pub pipelineRobustness: VkBool32,
    pub hostImageCopy: VkBool32,
    pub pushDescriptor: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVulkan14Features, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_4_FEATURES);
vk_extends!(VkPhysicalDeviceVulkan14Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceVulkan14Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceVulkan14Properties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub lineSubPixelPrecisionBits: u32,
    pub maxVertexAttribDivisor: u32,
    pub supportsNonZeroFirstInstance: VkBool32,
    pub maxPushDescriptors: u32,
    pub dynamicRenderingLocalReadDepthStencilAttachments: VkBool32,
    pub dynamicRenderingLocalReadMultisampledAttachments: VkBool32,
    pub earlyFragmentMultisampleCoverageAfterSampleCounting: VkBool32,
    pub earlyFragmentSampleMaskTestBeforeSampleCounting: VkBool32,
    pub depthStencilSwizzleOneSupport: VkBool32,
    pub polygonModePointSize: VkBool32,
    pub nonStrictSinglePixelWideLinesUseParallelogram: VkBool32,
    pub nonStrictWideLinesUseParallelogram: VkBool32,
    pub blockTexelViewCompatibleMultipleLayers: VkBool32,
    pub maxCombinedImageSamplerDescriptorCount: u32,
    pub fragmentShadingRateClampCombinerInputs: VkBool32,
    pub defaultRobustnessStorageBuffers: VkPipelineRobustnessBufferBehavior,
    pub defaultRobustnessUniformBuffers: VkPipelineRobustnessBufferBehavior,
    pub defaultRobustnessVertexInputs: VkPipelineRobustnessBufferBehavior,
    pub defaultRobustnessImages: VkPipelineRobustnessImageBehavior,
    pub copySrcLayoutCount: u32,
    pub pCopySrcLayouts: *mut VkImageLayout,
    pub copyDstLayoutCount: u32,
    pub pCopyDstLayouts: *mut VkImageLayout,
    pub optimalTilingLayoutUUID: [u8; VK_UUID_SIZE as usize],
    pub identicalMemoryTypeRequirements: VkBool32,
}
vk_tagged!(VkPhysicalDeviceVulkan14Properties, VkStructureType::PHYSICAL_DEVICE_VULKAN_1_4_PROPERTIES);
vk_extends!(VkPhysicalDeviceVulkan14Properties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceToolProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub name: [c_char; VK_MAX_EXTENSION_NAME_SIZE as usize],
    pub version: [c_char; VK_MAX_EXTENSION_NAME_SIZE as usize],
    pub purposes: VkToolPurposeFlags,
    pub description: [c_char; VK_MAX_DESCRIPTION_SIZE as usize],
    pub layer: [c_char; VK_MAX_EXTENSION_NAME_SIZE as usize],
}
vk_tagged!(VkPhysicalDeviceToolProperties, VkStructureType::PHYSICAL_DEVICE_TOOL_PROPERTIES);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkDeviceOrHostAddressKHR {
    pub deviceAddress: VkDeviceAddress,
    pub hostAddress: *mut c_void,
}
vk_union_debug!(VkDeviceOrHostAddressKHR);
vk_zeroed_default!(VkDeviceOrHostAddressKHR);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkDeviceOrHostAddressConstKHR {
    pub deviceAddress: VkDeviceAddress,
    pub hostAddress: *const c_void,
}
vk_union_debug!(VkDeviceOrHostAddressConstKHR);
vk_zeroed_default!(VkDeviceOrHostAddressConstKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureGeometryTrianglesDataKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub vertexFormat: VkFormat,
    pub vertexData: VkDeviceOrHostAddressConstKHR,
    pub vertexStride: VkDeviceSize,
    pub maxVertex: u32,
    pub indexType: VkIndexType,
    pub indexData: VkDeviceOrHostAddressConstKHR,
    pub transformData: VkDeviceOrHostAddressConstKHR,
}
vk_tagged!(VkAccelerationStructureGeometryTrianglesDataKHR, VkStructureType::ACCELERATION_STRUCTURE_GEOMETRY_TRIANGLES_DATA_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureGeometryAabbsDataKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub data: VkDeviceOrHostAddressConstKHR,
    pub stride: VkDeviceSize,
}
vk_tagged!(VkAccelerationStructureGeometryAabbsDataKHR, VkStructureType::ACCELERATION_STRUCTURE_GEOMETRY_AABBS_DATA_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureGeometryInstancesDataKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub arrayOfPointers: VkBool32,
    pub data: VkDeviceOrHostAddressConstKHR,
}
vk_tagged!(VkAccelerationStructureGeometryInstancesDataKHR, VkStructureType::ACCELERATION_STRUCTURE_GEOMETRY_INSTANCES_DATA_KHR);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkAccelerationStructureGeometryDataKHR {
    pub triangles: VkAccelerationStructureGeometryTrianglesDataKHR,
    pub aabbs: VkAccelerationStructureGeometryAabbsDataKHR,
    pub instances: VkAccelerationStructureGeometryInstancesDataKHR,
}
vk_union_debug!(VkAccelerationStructureGeometryDataKHR);
vk_zeroed_default!(VkAccelerationStructureGeometryDataKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureGeometryKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub geometryType: VkGeometryTypeKHR,
    pub geometry: VkAccelerationStructureGeometryDataKHR,
    pub flags: VkGeometryFlagsKHR,
}
vk_tagged!(VkAccelerationStructureGeometryKHR, VkStructureType::ACCELERATION_STRUCTURE_GEOMETRY_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureBuildGeometryInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub r#type: VkAccelerationStructureTypeKHR,
    pub flags: VkBuildAccelerationStructureFlagsKHR,
    pub mode: VkBuildAccelerationStructureModeKHR,
    pub srcAccelerationStructure: VkAccelerationStructureKHR,
    pub dstAccelerationStructure: VkAccelerationStructureKHR,
    pub geometryCount: u32,
    pub pGeometries: *const VkAccelerationStructureGeometryKHR,
    pub ppGeometries: *const *const VkAccelerationStructureGeometryKHR,
    pub scratchData: VkDeviceOrHostAddressKHR,
}
vk_tagged!(VkAccelerationStructureBuildGeometryInfoKHR, VkStructureType::ACCELERATION_STRUCTURE_BUILD_GEOMETRY_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureBuildRangeInfoKHR {
    pub primitiveCount: u32,
    pub primitiveOffset: u32,
    pub firstVertex: u32,
    pub transformOffset: u32,
}
vk_zeroed_default!(VkAccelerationStructureBuildRangeInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub createFlags: VkAccelerationStructureCreateFlagsKHR,
    pub buffer: VkBuffer,
    pub offset: VkDeviceSize,
    pub size: VkDeviceSize,
    pub r#type: VkAccelerationStructureTypeKHR,
    pub deviceAddress: VkDeviceAddress,
}
vk_tagged!(VkAccelerationStructureCreateInfoKHR, VkStructureType::ACCELERATION_STRUCTURE_CREATE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAabbPositionsKHR {
    pub minX: f32,
    pub minY: f32,
    pub minZ: f32,
    pub maxX: f32,
    pub maxY: f32,
    pub maxZ: f32,
}
vk_zeroed_default!(VkAabbPositionsKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkTransformMatrixKHR {
    pub matrix: [[f32; 4]; 3],
}
vk_zeroed_default!(VkTransformMatrixKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureInstanceKHR {
    pub transform: VkTransformMatrixKHR,
    pub instanceCustomIndex_and_mask: u32,
    pub instanceShaderBindingTableRecordOffset_and_flags: u32,
    pub accelerationStructureReference: u64,
}
vk_zeroed_default!(VkAccelerationStructureInstanceKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureDeviceAddressInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub accelerationStructure: VkAccelerationStructureKHR,
}
vk_tagged!(VkAccelerationStructureDeviceAddressInfoKHR, VkStructureType::ACCELERATION_STRUCTURE_DEVICE_ADDRESS_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureVersionInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pVersionData: *const u8,
}
vk_tagged!(VkAccelerationStructureVersionInfoKHR, VkStructureType::ACCELERATION_STRUCTURE_VERSION_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyAccelerationStructureInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub src: VkAccelerationStructureKHR,
    pub dst: VkAccelerationStructureKHR,
    pub mode: VkCopyAccelerationStructureModeKHR,
}
vk_tagged!(VkCopyAccelerationStructureInfoKHR, VkStructureType::COPY_ACCELERATION_STRUCTURE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyAccelerationStructureToMemoryInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub src: VkAccelerationStructureKHR,
    pub dst: VkDeviceOrHostAddressKHR,
    pub mode: VkCopyAccelerationStructureModeKHR,
}
vk_tagged!(VkCopyAccelerationStructureToMemoryInfoKHR, VkStructureType::COPY_ACCELERATION_STRUCTURE_TO_MEMORY_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyMemoryToAccelerationStructureInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub src: VkDeviceOrHostAddressConstKHR,
    pub dst: VkAccelerationStructureKHR,
    pub mode: VkCopyAccelerationStructureModeKHR,
}
vk_tagged!(VkCopyMemoryToAccelerationStructureInfoKHR, VkStructureType::COPY_MEMORY_TO_ACCELERATION_STRUCTURE_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceZeroInitializeWorkgroupMemoryFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderZeroInitializeWorkgroupMemory: VkBool32,
}
vk_tagged!(VkPhysicalDeviceZeroInitializeWorkgroupMemoryFeatures, VkStructureType::PHYSICAL_DEVICE_ZERO_INITIALIZE_WORKGROUP_MEMORY_FEATURES);
vk_extends!(VkPhysicalDeviceZeroInitializeWorkgroupMemoryFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceZeroInitializeWorkgroupMemoryFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceImageRobustnessFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub robustImageAccess: VkBool32,
}
vk_tagged!(VkPhysicalDeviceImageRobustnessFeatures, VkStructureType::PHYSICAL_DEVICE_IMAGE_ROBUSTNESS_FEATURES);
vk_extends!(VkPhysicalDeviceImageRobustnessFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceImageRobustnessFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferCopy2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcOffset: VkDeviceSize,
    pub dstOffset: VkDeviceSize,
    pub size: VkDeviceSize,
}
vk_tagged!(VkBufferCopy2, VkStructureType::BUFFER_COPY_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageCopy2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcSubresource: VkImageSubresourceLayers,
    pub srcOffset: VkOffset3D,
    pub dstSubresource: VkImageSubresourceLayers,
    pub dstOffset: VkOffset3D,
    pub extent: VkExtent3D,
}
vk_tagged!(VkImageCopy2, VkStructureType::IMAGE_COPY_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageBlit2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcSubresource: VkImageSubresourceLayers,
    pub srcOffsets: [VkOffset3D; 2],
    pub dstSubresource: VkImageSubresourceLayers,
    pub dstOffsets: [VkOffset3D; 2],
}
vk_tagged!(VkImageBlit2, VkStructureType::IMAGE_BLIT_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferImageCopy2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub bufferOffset: VkDeviceSize,
    pub bufferRowLength: u32,
    pub bufferImageHeight: u32,
    pub imageSubresource: VkImageSubresourceLayers,
    pub imageOffset: VkOffset3D,
    pub imageExtent: VkExtent3D,
}
vk_tagged!(VkBufferImageCopy2, VkStructureType::BUFFER_IMAGE_COPY_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageResolve2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcSubresource: VkImageSubresourceLayers,
    pub srcOffset: VkOffset3D,
    pub dstSubresource: VkImageSubresourceLayers,
    pub dstOffset: VkOffset3D,
    pub extent: VkExtent3D,
}
vk_tagged!(VkImageResolve2, VkStructureType::IMAGE_RESOLVE_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyBufferInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcBuffer: VkBuffer,
    pub dstBuffer: VkBuffer,
    pub regionCount: u32,
    pub pRegions: *const VkBufferCopy2,
}
vk_tagged!(VkCopyBufferInfo2, VkStructureType::COPY_BUFFER_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyImageInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcImage: VkImage,
    pub srcImageLayout: VkImageLayout,
    pub dstImage: VkImage,
    pub dstImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkImageCopy2,
}
vk_tagged!(VkCopyImageInfo2, VkStructureType::COPY_IMAGE_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBlitImageInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcImage: VkImage,
    pub srcImageLayout: VkImageLayout,
    pub dstImage: VkImage,
    pub dstImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkImageBlit2,
    pub filter: VkFilter,
}
vk_tagged!(VkBlitImageInfo2, VkStructureType::BLIT_IMAGE_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyBufferToImageInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcBuffer: VkBuffer,
    pub dstImage: VkImage,
    pub dstImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkBufferImageCopy2,
}
vk_tagged!(VkCopyBufferToImageInfo2, VkStructureType::COPY_BUFFER_TO_IMAGE_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyImageToBufferInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcImage: VkImage,
    pub srcImageLayout: VkImageLayout,
    pub dstBuffer: VkBuffer,
    pub regionCount: u32,
    pub pRegions: *const VkBufferImageCopy2,
}
vk_tagged!(VkCopyImageToBufferInfo2, VkStructureType::COPY_IMAGE_TO_BUFFER_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkResolveImageInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcImage: VkImage,
    pub srcImageLayout: VkImageLayout,
    pub dstImage: VkImage,
    pub dstImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkImageResolve2,
}
vk_tagged!(VkResolveImageInfo2, VkStructureType::RESOLVE_IMAGE_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderTerminateInvocationFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderTerminateInvocation: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderTerminateInvocationFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_TERMINATE_INVOCATION_FEATURES);
vk_extends!(VkPhysicalDeviceShaderTerminateInvocationFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderTerminateInvocationFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAccelerationStructureBuildSizesInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub accelerationStructureSize: VkDeviceSize,
    pub updateScratchSize: VkDeviceSize,
    pub buildScratchSize: VkDeviceSize,
}
vk_tagged!(VkAccelerationStructureBuildSizesInfoKHR, VkStructureType::ACCELERATION_STRUCTURE_BUILD_SIZES_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryBarrier2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcStageMask: VkPipelineStageFlags2,
    pub srcAccessMask: VkAccessFlags2,
    pub dstStageMask: VkPipelineStageFlags2,
    pub dstAccessMask: VkAccessFlags2,
}
vk_tagged!(VkMemoryBarrier2, VkStructureType::MEMORY_BARRIER_2);
vk_extends!(VkMemoryBarrier2, VkSubpassDependency2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageMemoryBarrier2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcStageMask: VkPipelineStageFlags2,
    pub srcAccessMask: VkAccessFlags2,
    pub dstStageMask: VkPipelineStageFlags2,
    pub dstAccessMask: VkAccessFlags2,
    pub oldLayout: VkImageLayout,
    pub newLayout: VkImageLayout,
    pub srcQueueFamilyIndex: u32,
    pub dstQueueFamilyIndex: u32,
    pub image: VkImage,
    pub subresourceRange: VkImageSubresourceRange,
}
vk_tagged!(VkImageMemoryBarrier2, VkStructureType::IMAGE_MEMORY_BARRIER_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBufferMemoryBarrier2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub srcStageMask: VkPipelineStageFlags2,
    pub srcAccessMask: VkAccessFlags2,
    pub dstStageMask: VkPipelineStageFlags2,
    pub dstAccessMask: VkAccessFlags2,
    pub srcQueueFamilyIndex: u32,
    pub dstQueueFamilyIndex: u32,
    pub buffer: VkBuffer,
    pub offset: VkDeviceSize,
    pub size: VkDeviceSize,
}
vk_tagged!(VkBufferMemoryBarrier2, VkStructureType::BUFFER_MEMORY_BARRIER_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDependencyInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub dependencyFlags: VkDependencyFlags,
    pub memoryBarrierCount: u32,
    pub pMemoryBarriers: *const VkMemoryBarrier2,
    pub bufferMemoryBarrierCount: u32,
    pub pBufferMemoryBarriers: *const VkBufferMemoryBarrier2,
    pub imageMemoryBarrierCount: u32,
    pub pImageMemoryBarriers: *const VkImageMemoryBarrier2,
}
vk_tagged!(VkDependencyInfo, VkStructureType::DEPENDENCY_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSemaphoreSubmitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub semaphore: VkSemaphore,
    pub value: u64,
    pub stageMask: VkPipelineStageFlags2,
    pub deviceIndex: u32,
}
vk_tagged!(VkSemaphoreSubmitInfo, VkStructureType::SEMAPHORE_SUBMIT_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandBufferSubmitInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub commandBuffer: VkCommandBuffer,
    pub deviceMask: u32,
}
vk_tagged!(VkCommandBufferSubmitInfo, VkStructureType::COMMAND_BUFFER_SUBMIT_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubmitInfo2 {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkSubmitFlags,
    pub waitSemaphoreInfoCount: u32,
    pub pWaitSemaphoreInfos: *const VkSemaphoreSubmitInfo,
    pub commandBufferInfoCount: u32,
    pub pCommandBufferInfos: *const VkCommandBufferSubmitInfo,
    pub signalSemaphoreInfoCount: u32,
    pub pSignalSemaphoreInfos: *const VkSemaphoreSubmitInfo,
}
vk_tagged!(VkSubmitInfo2, VkStructureType::SUBMIT_INFO_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSynchronization2Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub synchronization2: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSynchronization2Features, VkStructureType::PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES);
vk_extends!(VkPhysicalDeviceSynchronization2Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceSynchronization2Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceUnifiedImageLayoutsFeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub unifiedImageLayouts: VkBool32,
    pub unifiedImageLayoutsVideo: VkBool32,
}
vk_tagged!(VkPhysicalDeviceUnifiedImageLayoutsFeaturesKHR, VkStructureType::PHYSICAL_DEVICE_UNIFIED_IMAGE_LAYOUTS_FEATURES_KHR);
vk_extends!(VkPhysicalDeviceUnifiedImageLayoutsFeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceUnifiedImageLayoutsFeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceHostImageCopyFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub hostImageCopy: VkBool32,
}
vk_tagged!(VkPhysicalDeviceHostImageCopyFeatures, VkStructureType::PHYSICAL_DEVICE_HOST_IMAGE_COPY_FEATURES);
vk_extends!(VkPhysicalDeviceHostImageCopyFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceHostImageCopyFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceHostImageCopyProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub copySrcLayoutCount: u32,
    pub pCopySrcLayouts: *mut VkImageLayout,
    pub copyDstLayoutCount: u32,
    pub pCopyDstLayouts: *mut VkImageLayout,
    pub optimalTilingLayoutUUID: [u8; VK_UUID_SIZE as usize],
    pub identicalMemoryTypeRequirements: VkBool32,
}
vk_tagged!(VkPhysicalDeviceHostImageCopyProperties, VkStructureType::PHYSICAL_DEVICE_HOST_IMAGE_COPY_PROPERTIES);
vk_extends!(VkPhysicalDeviceHostImageCopyProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryToImageCopy {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pHostPointer: *const c_void,
    pub memoryRowLength: u32,
    pub memoryImageHeight: u32,
    pub imageSubresource: VkImageSubresourceLayers,
    pub imageOffset: VkOffset3D,
    pub imageExtent: VkExtent3D,
}
vk_tagged!(VkMemoryToImageCopy, VkStructureType::MEMORY_TO_IMAGE_COPY);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageToMemoryCopy {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pHostPointer: *mut c_void,
    pub memoryRowLength: u32,
    pub memoryImageHeight: u32,
    pub imageSubresource: VkImageSubresourceLayers,
    pub imageOffset: VkOffset3D,
    pub imageExtent: VkExtent3D,
}
vk_tagged!(VkImageToMemoryCopy, VkStructureType::IMAGE_TO_MEMORY_COPY);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyMemoryToImageInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkHostImageCopyFlags,
    pub dstImage: VkImage,
    pub dstImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkMemoryToImageCopy,
}
vk_tagged!(VkCopyMemoryToImageInfo, VkStructureType::COPY_MEMORY_TO_IMAGE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyImageToMemoryInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkHostImageCopyFlags,
    pub srcImage: VkImage,
    pub srcImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkImageToMemoryCopy,
}
vk_tagged!(VkCopyImageToMemoryInfo, VkStructureType::COPY_IMAGE_TO_MEMORY_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCopyImageToImageInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkHostImageCopyFlags,
    pub srcImage: VkImage,
    pub srcImageLayout: VkImageLayout,
    pub dstImage: VkImage,
    pub dstImageLayout: VkImageLayout,
    pub regionCount: u32,
    pub pRegions: *const VkImageCopy2,
}
vk_tagged!(VkCopyImageToImageInfo, VkStructureType::COPY_IMAGE_TO_IMAGE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkHostImageLayoutTransitionInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub image: VkImage,
    pub oldLayout: VkImageLayout,
    pub newLayout: VkImageLayout,
    pub subresourceRange: VkImageSubresourceRange,
}
vk_tagged!(VkHostImageLayoutTransitionInfo, VkStructureType::HOST_IMAGE_LAYOUT_TRANSITION_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubresourceHostMemcpySize {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub size: VkDeviceSize,
}
vk_tagged!(VkSubresourceHostMemcpySize, VkStructureType::SUBRESOURCE_HOST_MEMCPY_SIZE);
vk_extends!(VkSubresourceHostMemcpySize, VkSubresourceLayout2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkHostImageCopyDevicePerformanceQuery {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub optimalDeviceAccess: VkBool32,
    pub identicalMemoryLayout: VkBool32,
}
vk_tagged!(VkHostImageCopyDevicePerformanceQuery, VkStructureType::HOST_IMAGE_COPY_DEVICE_PERFORMANCE_QUERY);
vk_extends!(VkHostImageCopyDevicePerformanceQuery, VkImageFormatProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfaceCapabilitiesPresentId2KHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentId2Supported: VkBool32,
}
vk_tagged!(VkSurfaceCapabilitiesPresentId2KHR, VkStructureType::SURFACE_CAPABILITIES_PRESENT_ID_2_KHR);
vk_extends!(VkSurfaceCapabilitiesPresentId2KHR, VkSurfaceCapabilities2KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfaceCapabilitiesPresentWait2KHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentWait2Supported: VkBool32,
}
vk_tagged!(VkSurfaceCapabilitiesPresentWait2KHR, VkStructureType::SURFACE_CAPABILITIES_PRESENT_WAIT_2_KHR);
vk_extends!(VkSurfaceCapabilitiesPresentWait2KHR, VkSurfaceCapabilities2KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePipelineProtectedAccessFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipelineProtectedAccess: VkBool32,
}
vk_tagged!(VkPhysicalDevicePipelineProtectedAccessFeatures, VkStructureType::PHYSICAL_DEVICE_PIPELINE_PROTECTED_ACCESS_FEATURES);
vk_extends!(VkPhysicalDevicePipelineProtectedAccessFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePipelineProtectedAccessFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderIntegerDotProductFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderIntegerDotProduct: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderIntegerDotProductFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_FEATURES);
vk_extends!(VkPhysicalDeviceShaderIntegerDotProductFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderIntegerDotProductFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderIntegerDotProductProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub integerDotProduct8BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct8BitSignedAccelerated: VkBool32,
    pub integerDotProduct8BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct4x8BitPackedUnsignedAccelerated: VkBool32,
    pub integerDotProduct4x8BitPackedSignedAccelerated: VkBool32,
    pub integerDotProduct4x8BitPackedMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct16BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct16BitSignedAccelerated: VkBool32,
    pub integerDotProduct16BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct32BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct32BitSignedAccelerated: VkBool32,
    pub integerDotProduct32BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProduct64BitUnsignedAccelerated: VkBool32,
    pub integerDotProduct64BitSignedAccelerated: VkBool32,
    pub integerDotProduct64BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating8BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating8BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating8BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating4x8BitPackedUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating4x8BitPackedSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating4x8BitPackedMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating16BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating16BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating16BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating32BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating32BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating32BitMixedSignednessAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating64BitUnsignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating64BitSignedAccelerated: VkBool32,
    pub integerDotProductAccumulatingSaturating64BitMixedSignednessAccelerated: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderIntegerDotProductProperties, VkStructureType::PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_PROPERTIES);
vk_extends!(VkPhysicalDeviceShaderIntegerDotProductProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDrmPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub hasPrimary: VkBool32,
    pub hasRender: VkBool32,
    pub primaryMajor: i64,
    pub primaryMinor: i64,
    pub renderMajor: i64,
    pub renderMinor: i64,
}
vk_tagged!(VkPhysicalDeviceDrmPropertiesEXT, VkStructureType::PHYSICAL_DEVICE_DRM_PROPERTIES_EXT);
vk_extends!(VkPhysicalDeviceDrmPropertiesEXT, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkFormatProperties3 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub linearTilingFeatures: VkFormatFeatureFlags2,
    pub optimalTilingFeatures: VkFormatFeatureFlags2,
    pub bufferFeatures: VkFormatFeatureFlags2,
}
vk_tagged!(VkFormatProperties3, VkStructureType::FORMAT_PROPERTIES_3);
vk_extends!(VkFormatProperties3, VkFormatProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrmFormatModifierPropertiesList2EXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub drmFormatModifierCount: u32,
    pub pDrmFormatModifierProperties: *mut VkDrmFormatModifierProperties2EXT,
}
vk_tagged!(VkDrmFormatModifierPropertiesList2EXT, VkStructureType::DRM_FORMAT_MODIFIER_PROPERTIES_LIST_2_EXT);
vk_extends!(VkDrmFormatModifierPropertiesList2EXT, VkFormatProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDrmFormatModifierProperties2EXT {
    pub drmFormatModifier: u64,
    pub drmFormatModifierPlaneCount: u32,
    pub drmFormatModifierTilingFeatures: VkFormatFeatureFlags2,
}
vk_zeroed_default!(VkDrmFormatModifierProperties2EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineRenderingCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub viewMask: u32,
    pub colorAttachmentCount: u32,
    pub pColorAttachmentFormats: *const VkFormat,
    pub depthAttachmentFormat: VkFormat,
    pub stencilAttachmentFormat: VkFormat,
}
vk_tagged!(VkPipelineRenderingCreateInfo, VkStructureType::PIPELINE_RENDERING_CREATE_INFO);
vk_extends!(VkPipelineRenderingCreateInfo, VkGraphicsPipelineCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderingInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkRenderingFlags,
    pub renderArea: VkRect2D,
    pub layerCount: u32,
    pub viewMask: u32,
    pub colorAttachmentCount: u32,
    pub pColorAttachments: *const VkRenderingAttachmentInfo,
    pub pDepthAttachment: *const VkRenderingAttachmentInfo,
    pub pStencilAttachment: *const VkRenderingAttachmentInfo,
}
vk_tagged!(VkRenderingInfo, VkStructureType::RENDERING_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderingAttachmentInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub imageView: VkImageView,
    pub imageLayout: VkImageLayout,
    pub resolveMode: VkResolveModeFlagBits,
    pub resolveImageView: VkImageView,
    pub resolveImageLayout: VkImageLayout,
    pub loadOp: VkAttachmentLoadOp,
    pub storeOp: VkAttachmentStoreOp,
    pub clearValue: VkClearValue,
}
vk_tagged!(VkRenderingAttachmentInfo, VkStructureType::RENDERING_ATTACHMENT_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDynamicRenderingFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub dynamicRendering: VkBool32,
}
vk_tagged!(VkPhysicalDeviceDynamicRenderingFeatures, VkStructureType::PHYSICAL_DEVICE_DYNAMIC_RENDERING_FEATURES);
vk_extends!(VkPhysicalDeviceDynamicRenderingFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceDynamicRenderingFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandBufferInheritanceRenderingInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkRenderingFlags,
    pub viewMask: u32,
    pub colorAttachmentCount: u32,
    pub pColorAttachmentFormats: *const VkFormat,
    pub depthAttachmentFormat: VkFormat,
    pub stencilAttachmentFormat: VkFormat,
    pub rasterizationSamples: VkSampleCountFlagBits,
}
vk_tagged!(VkCommandBufferInheritanceRenderingInfo, VkStructureType::COMMAND_BUFFER_INHERITANCE_RENDERING_INFO);
vk_extends!(VkCommandBufferInheritanceRenderingInfo, VkCommandBufferInheritanceInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePipelineBinaryFeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipelineBinaries: VkBool32,
}
vk_tagged!(VkPhysicalDevicePipelineBinaryFeaturesKHR, VkStructureType::PHYSICAL_DEVICE_PIPELINE_BINARY_FEATURES_KHR);
vk_extends!(VkPhysicalDevicePipelineBinaryFeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePipelineBinaryFeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDevicePipelineBinaryInternalCacheControlKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub disableInternalCache: VkBool32,
}
vk_tagged!(VkDevicePipelineBinaryInternalCacheControlKHR, VkStructureType::DEVICE_PIPELINE_BINARY_INTERNAL_CACHE_CONTROL_KHR);
vk_extends!(VkDevicePipelineBinaryInternalCacheControlKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePipelineBinaryPropertiesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipelineBinaryInternalCache: VkBool32,
    pub pipelineBinaryInternalCacheControl: VkBool32,
    pub pipelineBinaryPrefersInternalCache: VkBool32,
    pub pipelineBinaryPrecompiledInternalCache: VkBool32,
    pub pipelineBinaryCompressedData: VkBool32,
}
vk_tagged!(VkPhysicalDevicePipelineBinaryPropertiesKHR, VkStructureType::PHYSICAL_DEVICE_PIPELINE_BINARY_PROPERTIES_KHR);
vk_extends!(VkPhysicalDevicePipelineBinaryPropertiesKHR, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageSubresource2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub imageSubresource: VkImageSubresource,
}
vk_tagged!(VkImageSubresource2, VkStructureType::IMAGE_SUBRESOURCE_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSubresourceLayout2 {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub subresourceLayout: VkSubresourceLayout,
}
vk_tagged!(VkSubresourceLayout2, VkStructureType::SUBRESOURCE_LAYOUT_2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePipelineRobustnessFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub pipelineRobustness: VkBool32,
}
vk_tagged!(VkPhysicalDevicePipelineRobustnessFeatures, VkStructureType::PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_FEATURES);
vk_extends!(VkPhysicalDevicePipelineRobustnessFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDevicePipelineRobustnessFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPipelineRobustnessCreateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub storageBuffers: VkPipelineRobustnessBufferBehavior,
    pub uniformBuffers: VkPipelineRobustnessBufferBehavior,
    pub vertexInputs: VkPipelineRobustnessBufferBehavior,
    pub images: VkPipelineRobustnessImageBehavior,
}
vk_tagged!(VkPipelineRobustnessCreateInfo, VkStructureType::PIPELINE_ROBUSTNESS_CREATE_INFO);
vk_extends!(VkPipelineRobustnessCreateInfo, VkGraphicsPipelineCreateInfo);
vk_extends!(VkPipelineRobustnessCreateInfo, VkComputePipelineCreateInfo);
vk_extends!(VkPipelineRobustnessCreateInfo, VkPipelineShaderStageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDevicePipelineRobustnessProperties {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub defaultRobustnessStorageBuffers: VkPipelineRobustnessBufferBehavior,
    pub defaultRobustnessUniformBuffers: VkPipelineRobustnessBufferBehavior,
    pub defaultRobustnessVertexInputs: VkPipelineRobustnessBufferBehavior,
    pub defaultRobustnessImages: VkPipelineRobustnessImageBehavior,
}
vk_tagged!(VkPhysicalDevicePipelineRobustnessProperties, VkStructureType::PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_PROPERTIES);
vk_extends!(VkPhysicalDevicePipelineRobustnessProperties, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfacePresentModeKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentMode: VkPresentModeKHR,
}
vk_tagged!(VkSurfacePresentModeKHR, VkStructureType::SURFACE_PRESENT_MODE_KHR);
vk_extends!(VkSurfacePresentModeKHR, VkPhysicalDeviceSurfaceInfo2KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfacePresentScalingCapabilitiesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub supportedPresentScaling: VkPresentScalingFlagsKHR,
    pub supportedPresentGravityX: VkPresentGravityFlagsKHR,
    pub supportedPresentGravityY: VkPresentGravityFlagsKHR,
    pub minScaledImageExtent: VkExtent2D,
    pub maxScaledImageExtent: VkExtent2D,
}
vk_tagged!(VkSurfacePresentScalingCapabilitiesKHR, VkStructureType::SURFACE_PRESENT_SCALING_CAPABILITIES_KHR);
vk_extends!(VkSurfacePresentScalingCapabilitiesKHR, VkSurfaceCapabilities2KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSurfacePresentModeCompatibilityKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub presentModeCount: u32,
    pub pPresentModes: *mut VkPresentModeKHR,
}
vk_tagged!(VkSurfacePresentModeCompatibilityKHR, VkStructureType::SURFACE_PRESENT_MODE_COMPATIBILITY_KHR);
vk_extends!(VkSurfacePresentModeCompatibilityKHR, VkSurfaceCapabilities2KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceSwapchainMaintenance1FeaturesKHR {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub swapchainMaintenance1: VkBool32,
}
vk_tagged!(VkPhysicalDeviceSwapchainMaintenance1FeaturesKHR, VkStructureType::PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_KHR);
vk_extends!(VkPhysicalDeviceSwapchainMaintenance1FeaturesKHR, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceSwapchainMaintenance1FeaturesKHR, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainPresentFenceInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchainCount: u32,
    pub pFences: *const VkFence,
}
vk_tagged!(VkSwapchainPresentFenceInfoKHR, VkStructureType::SWAPCHAIN_PRESENT_FENCE_INFO_KHR);
vk_extends!(VkSwapchainPresentFenceInfoKHR, VkPresentInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainPresentModesCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub presentModeCount: u32,
    pub pPresentModes: *const VkPresentModeKHR,
}
vk_tagged!(VkSwapchainPresentModesCreateInfoKHR, VkStructureType::SWAPCHAIN_PRESENT_MODES_CREATE_INFO_KHR);
vk_extends!(VkSwapchainPresentModesCreateInfoKHR, VkSwapchainCreateInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainPresentModeInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchainCount: u32,
    pub pPresentModes: *const VkPresentModeKHR,
}
vk_tagged!(VkSwapchainPresentModeInfoKHR, VkStructureType::SWAPCHAIN_PRESENT_MODE_INFO_KHR);
vk_extends!(VkSwapchainPresentModeInfoKHR, VkPresentInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkSwapchainPresentScalingCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub scalingBehavior: VkPresentScalingFlagsKHR,
    pub presentGravityX: VkPresentGravityFlagsKHR,
    pub presentGravityY: VkPresentGravityFlagsKHR,
}
vk_tagged!(VkSwapchainPresentScalingCreateInfoKHR, VkStructureType::SWAPCHAIN_PRESENT_SCALING_CREATE_INFO_KHR);
vk_extends!(VkSwapchainPresentScalingCreateInfoKHR, VkSwapchainCreateInfoKHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkReleaseSwapchainImagesInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub swapchain: VkSwapchainKHR,
    pub imageIndexCount: u32,
    pub pImageIndices: *const u32,
}
vk_tagged!(VkReleaseSwapchainImagesInfoKHR, VkStructureType::RELEASE_SWAPCHAIN_IMAGES_INFO_KHR);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceImageSubresourceInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pCreateInfo: *const VkImageCreateInfo,
    pub pSubresource: *const VkImageSubresource2,
}
vk_tagged!(VkDeviceImageSubresourceInfo, VkStructureType::DEVICE_IMAGE_SUBRESOURCE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryMapInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkMemoryMapFlags,
    pub memory: VkDeviceMemory,
    pub offset: VkDeviceSize,
    pub size: VkDeviceSize,
}
vk_tagged!(VkMemoryMapInfo, VkStructureType::MEMORY_MAP_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkMemoryUnmapInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkMemoryUnmapFlags,
    pub memory: VkDeviceMemory,
}
vk_tagged!(VkMemoryUnmapInfo, VkStructureType::MEMORY_UNMAP_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceAntiLagFeaturesAMD {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub antiLag: VkBool32,
}
vk_tagged!(VkPhysicalDeviceAntiLagFeaturesAMD, VkStructureType::PHYSICAL_DEVICE_ANTI_LAG_FEATURES_AMD);
vk_extends!(VkPhysicalDeviceAntiLagFeaturesAMD, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceAntiLagFeaturesAMD, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAntiLagDataAMD {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub mode: VkAntiLagModeAMD,
    pub maxFPS: u32,
    pub pPresentationInfo: *const VkAntiLagPresentationInfoAMD,
}
vk_tagged!(VkAntiLagDataAMD, VkStructureType::ANTI_LAG_DATA_AMD);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkAntiLagPresentationInfoAMD {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub stage: VkAntiLagStageAMD,
    pub frameIndex: u64,
}
vk_tagged!(VkAntiLagPresentationInfoAMD, VkStructureType::ANTI_LAG_PRESENTATION_INFO_AMD);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindMemoryStatus {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pResult: *mut VkResult,
}
vk_tagged!(VkBindMemoryStatus, VkStructureType::BIND_MEMORY_STATUS);
vk_extends!(VkBindMemoryStatus, VkBindBufferMemoryInfo);
vk_extends!(VkBindMemoryStatus, VkBindImageMemoryInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindDescriptorSetsInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub stageFlags: VkShaderStageFlags,
    pub layout: VkPipelineLayout,
    pub firstSet: u32,
    pub descriptorSetCount: u32,
    pub pDescriptorSets: *const VkDescriptorSet,
    pub dynamicOffsetCount: u32,
    pub pDynamicOffsets: *const u32,
}
vk_tagged!(VkBindDescriptorSetsInfo, VkStructureType::BIND_DESCRIPTOR_SETS_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPushConstantsInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub layout: VkPipelineLayout,
    pub stageFlags: VkShaderStageFlags,
    pub offset: u32,
    pub size: u32,
    pub pValues: *const c_void,
}
vk_tagged!(VkPushConstantsInfo, VkStructureType::PUSH_CONSTANTS_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPushDescriptorSetInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub stageFlags: VkShaderStageFlags,
    pub layout: VkPipelineLayout,
    pub set: u32,
    pub descriptorWriteCount: u32,
    pub pDescriptorWrites: *const VkWriteDescriptorSet,
}
vk_tagged!(VkPushDescriptorSetInfo, VkStructureType::PUSH_DESCRIPTOR_SET_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPushDescriptorSetWithTemplateInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub descriptorUpdateTemplate: VkDescriptorUpdateTemplate,
    pub layout: VkPipelineLayout,
    pub set: u32,
    pub pData: *const c_void,
}
vk_tagged!(VkPushDescriptorSetWithTemplateInfo, VkStructureType::PUSH_DESCRIPTOR_SET_WITH_TEMPLATE_INFO);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderSubgroupRotateFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderSubgroupRotate: VkBool32,
    pub shaderSubgroupRotateClustered: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderSubgroupRotateFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_SUBGROUP_ROTATE_FEATURES);
vk_extends!(VkPhysicalDeviceShaderSubgroupRotateFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderSubgroupRotateFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderExpectAssumeFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderExpectAssume: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderExpectAssumeFeatures, VkStructureType::PHYSICAL_DEVICE_SHADER_EXPECT_ASSUME_FEATURES);
vk_extends!(VkPhysicalDeviceShaderExpectAssumeFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderExpectAssumeFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceShaderFloatControls2Features {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub shaderFloatControls2: VkBool32,
}
vk_tagged!(VkPhysicalDeviceShaderFloatControls2Features, VkStructureType::PHYSICAL_DEVICE_SHADER_FLOAT_CONTROLS_2_FEATURES);
vk_extends!(VkPhysicalDeviceShaderFloatControls2Features, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceShaderFloatControls2Features, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDynamicRenderingLocalReadFeatures {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub dynamicRenderingLocalRead: VkBool32,
}
vk_tagged!(VkPhysicalDeviceDynamicRenderingLocalReadFeatures, VkStructureType::PHYSICAL_DEVICE_DYNAMIC_RENDERING_LOCAL_READ_FEATURES);
vk_extends!(VkPhysicalDeviceDynamicRenderingLocalReadFeatures, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceDynamicRenderingLocalReadFeatures, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderingAttachmentLocationInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub colorAttachmentCount: u32,
    pub pColorAttachmentLocations: *const u32,
}
vk_tagged!(VkRenderingAttachmentLocationInfo, VkStructureType::RENDERING_ATTACHMENT_LOCATION_INFO);
vk_extends!(VkRenderingAttachmentLocationInfo, VkGraphicsPipelineCreateInfo);
vk_extends!(VkRenderingAttachmentLocationInfo, VkCommandBufferInheritanceInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkRenderingInputAttachmentIndexInfo {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub colorAttachmentCount: u32,
    pub pColorAttachmentInputIndices: *const u32,
    pub pDepthInputAttachmentIndex: *const u32,
    pub pStencilInputAttachmentIndex: *const u32,
}
vk_tagged!(VkRenderingInputAttachmentIndexInfo, VkStructureType::RENDERING_INPUT_ATTACHMENT_INDEX_INFO);
vk_extends!(VkRenderingInputAttachmentIndexInfo, VkGraphicsPipelineCreateInfo);
vk_extends!(VkRenderingInputAttachmentIndexInfo, VkCommandBufferInheritanceInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkTensorViewCreateInfoARM {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkTensorViewCreateFlagsARM,
    pub tensor: VkTensorARM,
    pub format: VkFormat,
}
vk_tagged!(VkTensorViewCreateInfoARM, VkStructureType::TENSOR_VIEW_CREATE_INFO_ARM);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkHostAddressRangeEXT {
    pub address: *mut c_void,
    pub size: usize,
}
vk_zeroed_default!(VkHostAddressRangeEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkHostAddressRangeConstEXT {
    pub address: *const c_void,
    pub size: usize,
}
vk_zeroed_default!(VkHostAddressRangeConstEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkTexelBufferDescriptorInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub format: VkFormat,
    pub addressRange: VkDeviceAddressRangeEXT,
}
vk_tagged!(VkTexelBufferDescriptorInfoEXT, VkStructureType::TEXEL_BUFFER_DESCRIPTOR_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkImageDescriptorInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pView: *const VkImageViewCreateInfo,
    pub layout: VkImageLayout,
}
vk_tagged!(VkImageDescriptorInfoEXT, VkStructureType::IMAGE_DESCRIPTOR_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkResourceDescriptorDataEXT {
    pub pImage: *const VkImageDescriptorInfoEXT,
    pub pTexelBuffer: *const VkTexelBufferDescriptorInfoEXT,
    pub pAddressRange: *const VkDeviceAddressRangeEXT,
    pub pTensorARM: *const VkTensorViewCreateInfoARM,
}
vk_union_debug!(VkResourceDescriptorDataEXT);
vk_zeroed_default!(VkResourceDescriptorDataEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkResourceDescriptorInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub r#type: VkDescriptorType,
    pub data: VkResourceDescriptorDataEXT,
}
vk_tagged!(VkResourceDescriptorInfoEXT, VkStructureType::RESOURCE_DESCRIPTOR_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkBindHeapInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub heapRange: VkDeviceAddressRangeEXT,
    pub reservedRangeOffset: VkDeviceSize,
    pub reservedRangeSize: VkDeviceSize,
}
vk_tagged!(VkBindHeapInfoEXT, VkStructureType::BIND_HEAP_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPushDataInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub offset: u32,
    pub data: VkHostAddressRangeConstEXT,
}
vk_tagged!(VkPushDataInfoEXT, VkStructureType::PUSH_DATA_INFO_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourceConstantOffsetEXT {
    pub heapOffset: u32,
    pub heapArrayStride: u32,
    pub pEmbeddedSampler: *const VkSamplerCreateInfo,
    pub samplerHeapOffset: u32,
    pub samplerHeapArrayStride: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourceConstantOffsetEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourcePushIndexEXT {
    pub heapOffset: u32,
    pub pushOffset: u32,
    pub heapIndexStride: u32,
    pub heapArrayStride: u32,
    pub pEmbeddedSampler: *const VkSamplerCreateInfo,
    pub useCombinedImageSamplerIndex: VkBool32,
    pub samplerHeapOffset: u32,
    pub samplerPushOffset: u32,
    pub samplerHeapIndexStride: u32,
    pub samplerHeapArrayStride: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourcePushIndexEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourceIndirectIndexEXT {
    pub heapOffset: u32,
    pub pushOffset: u32,
    pub addressOffset: u32,
    pub heapIndexStride: u32,
    pub heapArrayStride: u32,
    pub pEmbeddedSampler: *const VkSamplerCreateInfo,
    pub useCombinedImageSamplerIndex: VkBool32,
    pub samplerHeapOffset: u32,
    pub samplerPushOffset: u32,
    pub samplerAddressOffset: u32,
    pub samplerHeapIndexStride: u32,
    pub samplerHeapArrayStride: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourceIndirectIndexEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourceIndirectIndexArrayEXT {
    pub heapOffset: u32,
    pub pushOffset: u32,
    pub addressOffset: u32,
    pub heapIndexStride: u32,
    pub pEmbeddedSampler: *const VkSamplerCreateInfo,
    pub useCombinedImageSamplerIndex: VkBool32,
    pub samplerHeapOffset: u32,
    pub samplerPushOffset: u32,
    pub samplerAddressOffset: u32,
    pub samplerHeapIndexStride: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourceIndirectIndexArrayEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourceHeapDataEXT {
    pub heapOffset: u32,
    pub pushOffset: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourceHeapDataEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourceShaderRecordIndexEXT {
    pub heapOffset: u32,
    pub shaderRecordOffset: u32,
    pub heapIndexStride: u32,
    pub heapArrayStride: u32,
    pub pEmbeddedSampler: *const VkSamplerCreateInfo,
    pub useCombinedImageSamplerIndex: VkBool32,
    pub samplerHeapOffset: u32,
    pub samplerShaderRecordOffset: u32,
    pub samplerHeapIndexStride: u32,
    pub samplerHeapArrayStride: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourceShaderRecordIndexEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorMappingSourceIndirectAddressEXT {
    pub pushOffset: u32,
    pub addressOffset: u32,
}
vk_zeroed_default!(VkDescriptorMappingSourceIndirectAddressEXT);
#[repr(C)]
#[derive(Copy, Clone)]
pub union VkDescriptorMappingSourceDataEXT {
    pub constantOffset: VkDescriptorMappingSourceConstantOffsetEXT,
    pub pushIndex: VkDescriptorMappingSourcePushIndexEXT,
    pub indirectIndex: VkDescriptorMappingSourceIndirectIndexEXT,
    pub indirectIndexArray: VkDescriptorMappingSourceIndirectIndexArrayEXT,
    pub heapData: VkDescriptorMappingSourceHeapDataEXT,
    pub pushDataOffset: u32,
    pub pushAddressOffset: u32,
    pub indirectAddress: VkDescriptorMappingSourceIndirectAddressEXT,
    pub shaderRecordIndex: VkDescriptorMappingSourceShaderRecordIndexEXT,
    pub shaderRecordDataOffset: u32,
    pub shaderRecordAddressOffset: u32,
}
vk_union_debug!(VkDescriptorMappingSourceDataEXT);
vk_zeroed_default!(VkDescriptorMappingSourceDataEXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDescriptorSetAndBindingMappingEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub descriptorSet: u32,
    pub firstBinding: u32,
    pub bindingCount: u32,
    pub resourceMask: VkSpirvResourceTypeFlagsEXT,
    pub source: VkDescriptorMappingSourceEXT,
    pub sourceData: VkDescriptorMappingSourceDataEXT,
}
vk_tagged!(VkDescriptorSetAndBindingMappingEXT, VkStructureType::DESCRIPTOR_SET_AND_BINDING_MAPPING_EXT);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkShaderDescriptorSetAndBindingMappingInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub mappingCount: u32,
    pub pMappings: *const VkDescriptorSetAndBindingMappingEXT,
}
vk_tagged!(VkShaderDescriptorSetAndBindingMappingInfoEXT, VkStructureType::SHADER_DESCRIPTOR_SET_AND_BINDING_MAPPING_INFO_EXT);
vk_extends!(VkShaderDescriptorSetAndBindingMappingInfoEXT, VkPipelineShaderStageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkOpaqueCaptureDataCreateInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pData: *const VkHostAddressRangeConstEXT,
}
vk_tagged!(VkOpaqueCaptureDataCreateInfoEXT, VkStructureType::OPAQUE_CAPTURE_DATA_CREATE_INFO_EXT);
vk_extends!(VkOpaqueCaptureDataCreateInfoEXT, VkImageCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDescriptorHeapFeaturesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub descriptorHeap: VkBool32,
    pub descriptorHeapCaptureReplay: VkBool32,
}
vk_tagged!(VkPhysicalDeviceDescriptorHeapFeaturesEXT, VkStructureType::PHYSICAL_DEVICE_DESCRIPTOR_HEAP_FEATURES_EXT);
vk_extends!(VkPhysicalDeviceDescriptorHeapFeaturesEXT, VkPhysicalDeviceFeatures2);
vk_extends!(VkPhysicalDeviceDescriptorHeapFeaturesEXT, VkDeviceCreateInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkPhysicalDeviceDescriptorHeapPropertiesEXT {
    pub sType: VkStructureType,
    pub pNext: *mut c_void,
    pub samplerHeapAlignment: VkDeviceSize,
    pub resourceHeapAlignment: VkDeviceSize,
    pub maxSamplerHeapSize: VkDeviceSize,
    pub maxResourceHeapSize: VkDeviceSize,
    pub minSamplerHeapReservedRange: VkDeviceSize,
    pub minSamplerHeapReservedRangeWithEmbedded: VkDeviceSize,
    pub minResourceHeapReservedRange: VkDeviceSize,
    pub samplerDescriptorSize: VkDeviceSize,
    pub imageDescriptorSize: VkDeviceSize,
    pub bufferDescriptorSize: VkDeviceSize,
    pub samplerDescriptorAlignment: VkDeviceSize,
    pub imageDescriptorAlignment: VkDeviceSize,
    pub bufferDescriptorAlignment: VkDeviceSize,
    pub maxPushDataSize: VkDeviceSize,
    pub imageCaptureReplayOpaqueDataSize: usize,
    pub maxDescriptorHeapEmbeddedSamplers: u32,
    pub samplerYcbcrConversionCount: u32,
    pub sparseDescriptorHeaps: VkBool32,
    pub protectedDescriptorHeaps: VkBool32,
}
vk_tagged!(VkPhysicalDeviceDescriptorHeapPropertiesEXT, VkStructureType::PHYSICAL_DEVICE_DESCRIPTOR_HEAP_PROPERTIES_EXT);
vk_extends!(VkPhysicalDeviceDescriptorHeapPropertiesEXT, VkPhysicalDeviceProperties2);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkCommandBufferInheritanceDescriptorHeapInfoEXT {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub pSamplerHeapBindInfo: *const VkBindHeapInfoEXT,
    pub pResourceHeapBindInfo: *const VkBindHeapInfoEXT,
}
vk_tagged!(VkCommandBufferInheritanceDescriptorHeapInfoEXT, VkStructureType::COMMAND_BUFFER_INHERITANCE_DESCRIPTOR_HEAP_INFO_EXT);
vk_extends!(VkCommandBufferInheritanceDescriptorHeapInfoEXT, VkCommandBufferInheritanceInfo);
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct VkDeviceAddressRangeKHR {
    pub address: VkDeviceAddress,
    pub size: VkDeviceSize,
}
vk_zeroed_default!(VkDeviceAddressRangeKHR);
