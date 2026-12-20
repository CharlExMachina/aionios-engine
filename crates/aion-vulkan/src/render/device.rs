use super::{Error, check, enumerate};
use crate::window::Endpoint;
use aion_vk_sys::*;
use std::{ffi::CStr, ptr};

pub(super) struct Owned<T: Copy> {
    pub raw: T,
    destroy: Box<dyn Fn(T)>,
}

impl<T: Copy> Owned<T> {
    fn new(raw: T, destroy: impl Fn(T) + 'static) -> Self {
        Self {
            raw,
            destroy: Box::new(destroy),
        }
    }
}

impl<T: Copy> Drop for Owned<T> {
    fn drop(&mut self) {
        (self.destroy)(self.raw);
    }
}

pub(super) struct Device {
    pub i: VkInstanceFn,
    pub d: VkDeviceFn,
    pub physical: VkPhysicalDevice,
    pub family: u32,
    pub queue: VkQueue,
    pub name: String,
    pub timestamp_period: Option<f64>,
    pub present_fences: bool,
    pub max_dimension: u32,
    pub memory: VkPhysicalDeviceMemoryProperties,
    pub device: Owned<VkDevice>,
    pub surface: Option<Owned<VkSurfaceKHR>>,
    _instance: Owned<VkInstance>,
}

struct Adapter {
    physical: VkPhysicalDevice,
    family: u32,
    props: VkPhysicalDeviceProperties,
    timestamp_period: Option<f64>,
    maintenance: Option<&'static CStr>,
}

fn supports(extensions: &[VkExtensionProperties], name: &CStr) -> bool {
    extensions.iter().any(|ext| {
        ext.extensionName
            .iter()
            .map(|c| c.to_ne_bytes()[0])
            .take_while(|&c| c != 0)
            .eq(name.to_bytes().iter().copied())
    })
}

const MAINTENANCE: [(&CStr, &CStr); 2] = [
    (
        VK_KHR_SURFACE_MAINTENANCE_1_EXTENSION_NAME,
        VK_KHR_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME,
    ),
    (
        VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME,
        VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME,
    ),
];

fn adapter(
    i: &VkInstanceFn,
    instance: VkInstance,
    surface: Option<VkSurfaceKHR>,
    supported: &[&'static CStr],
) -> Result<Adapter, Error> {
    let list = vk!(i, vkEnumeratePhysicalDevices);
    let physicals = enumerate("vkEnumeratePhysicalDevices", |n, out| unsafe {
        list(instance, n, out)
    })?;
    let mut chosen = None;
    for physical in physicals {
        let mut props = VkPhysicalDeviceProperties::default();
        unsafe { vk!(i, vkGetPhysicalDeviceProperties)(physical, &mut props) };
        if props.apiVersion < VK_API_VERSION_1_3 {
            continue;
        }
        let list = vk!(i, vkEnumerateDeviceExtensionProperties);
        let extensions = enumerate("vkEnumerateDeviceExtensionProperties", |n, out| unsafe {
            list(physical, ptr::null(), n, out)
        })?;
        if surface.is_some() && !supports(&extensions, VK_KHR_SWAPCHAIN_EXTENSION_NAME) {
            continue;
        }
        let maintenance = supported
            .iter()
            .copied()
            .find(|name| supports(&extensions, name));
        let mut present = VkPhysicalDeviceSwapchainMaintenance1FeaturesKHR::default();
        let mut v13 = VkPhysicalDeviceVulkan13Features::default();
        if maintenance.is_some() {
            v13.pNext = ptr::from_mut(&mut present).cast();
        }
        let mut features = VkPhysicalDeviceFeatures2 {
            pNext: ptr::from_mut(&mut v13).cast(),
            ..Default::default()
        };
        unsafe { vk!(i, vkGetPhysicalDeviceFeatures2)(physical, &mut features) };
        if v13.dynamicRendering != VK_TRUE {
            continue;
        }
        let maintenance = maintenance.filter(|_| present.swapchainMaintenance1 == VK_TRUE);
        let mut count = 0;
        let families = vk!(i, vkGetPhysicalDeviceQueueFamilyProperties);
        unsafe { families(physical, &mut count, ptr::null_mut()) };
        let mut available = vec![VkQueueFamilyProperties::default(); count as usize];
        unsafe { families(physical, &mut count, available.as_mut_ptr()) };
        for (index, family) in available.iter().take(count as usize).enumerate() {
            if !family.queueFlags.contains(VkQueueFlags::GRAPHICS) {
                continue;
            }
            let mut supported = VK_TRUE;
            if let Some(surface) = surface {
                check(
                    unsafe {
                        vk!(i, vkGetPhysicalDeviceSurfaceSupportKHR)(
                            physical,
                            index as u32,
                            surface,
                            &mut supported,
                        )
                    },
                    "vkGetPhysicalDeviceSurfaceSupportKHR",
                )?;
            }
            if supported == VK_TRUE {
                let candidate = Adapter {
                    physical,
                    family: index as u32,
                    props,
                    timestamp_period: (family.timestampValidBits > 0)
                        .then_some(f64::from(props.limits.timestampPeriod)),
                    maintenance,
                };
                if props.deviceType == VkPhysicalDeviceType::DISCRETE_GPU {
                    return Ok(candidate);
                }
                chosen.get_or_insert(candidate);
                break;
            }
        }
    }
    chosen.ok_or(Error::NoDevice)
}

impl Device {
    pub fn open(window: Option<&Endpoint>) -> Result<Self, Error> {
        let library = unsafe { VulkanLibrary::load() }.map_err(|e| Error::Loader(e.to_string()))?;
        let entry = library.entry;
        let list = vk!(entry, vkEnumerateInstanceExtensionProperties);
        let available = enumerate("vkEnumerateInstanceExtensionProperties", |n, out| unsafe {
            list(ptr::null(), n, out)
        })?;
        let mut enabled = Vec::new();
        if window.is_some() {
            enabled.push(VK_KHR_SURFACE_EXTENSION_NAME.as_ptr());
            enabled.push(VK_KHR_WAYLAND_SURFACE_EXTENSION_NAME.as_ptr());
        }
        let mut maintenance = Vec::new();
        let capabilities = VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME;
        if window.is_some() && supports(&available, capabilities) {
            for (surface, swap) in MAINTENANCE {
                if supports(&available, surface) {
                    enabled.push(surface.as_ptr());
                    maintenance.push(swap);
                }
            }
            if !maintenance.is_empty() {
                enabled.push(capabilities.as_ptr());
            }
        }
        let app = VkApplicationInfo {
            pApplicationName: c"aionios".as_ptr(),
            pEngineName: c"aionios".as_ptr(),
            apiVersion: VK_API_VERSION_1_3,
            ..Default::default()
        };
        let info = VkInstanceCreateInfo {
            pApplicationInfo: &app,
            enabledExtensionCount: enabled.len() as u32,
            ppEnabledExtensionNames: enabled.as_ptr(),
            ..Default::default()
        };
        let mut instance = VkInstance::null();
        check(
            unsafe { vk!(entry, vkCreateInstance)(&info, ptr::null(), &mut instance) },
            "vkCreateInstance",
        )?;
        let i = unsafe { library.load_instance(instance) };
        let destroy = vk!(i, vkDestroyInstance);
        let holder = Owned::new(instance, move |h| unsafe { destroy(h, ptr::null()) });
        let surface = window
            .map(|endpoint| {
                let surface_info = VkWaylandSurfaceCreateInfoKHR {
                    display: endpoint.display_ptr().cast(),
                    surface: endpoint.surface_ptr().cast(),
                    ..Default::default()
                };
                let mut surface = VkSurfaceKHR::null();
                check(
                    unsafe {
                        vk!(i, vkCreateWaylandSurfaceKHR)(
                            instance,
                            &surface_info,
                            ptr::null(),
                            &mut surface,
                        )
                    },
                    "vkCreateWaylandSurfaceKHR",
                )?;
                let destroy = vk!(i, vkDestroySurfaceKHR);
                Ok::<_, Error>(Owned::new(surface, move |h| unsafe {
                    destroy(instance, h, ptr::null())
                }))
            })
            .transpose()?;
        let Adapter {
            physical,
            family,
            props,
            timestamp_period,
            maintenance,
        } = adapter(&i, instance, surface.as_ref().map(|s| s.raw), &maintenance)?;
        let priority = 1.0f32;
        let queue_info = VkDeviceQueueCreateInfo {
            queueFamilyIndex: family,
            queueCount: 1,
            pQueuePriorities: &priority,
            ..Default::default()
        };
        let mut v13 = VkPhysicalDeviceVulkan13Features {
            dynamicRendering: VK_TRUE,
            ..Default::default()
        };
        let mut present = VkPhysicalDeviceSwapchainMaintenance1FeaturesKHR {
            swapchainMaintenance1: VK_TRUE,
            ..Default::default()
        };
        let mut extensions = Vec::new();
        if window.is_some() {
            extensions.push(VK_KHR_SWAPCHAIN_EXTENSION_NAME.as_ptr());
        }
        if let Some(name) = maintenance {
            extensions.push(name.as_ptr());
            v13.pNext = ptr::from_mut(&mut present).cast();
        }
        let device_info = VkDeviceCreateInfo {
            pNext: ptr::from_mut(&mut v13).cast(),
            queueCreateInfoCount: 1,
            pQueueCreateInfos: &queue_info,
            enabledExtensionCount: extensions.len() as u32,
            ppEnabledExtensionNames: extensions.as_ptr(),
            ..Default::default()
        };
        let mut device = VkDevice::null();
        check(
            unsafe { vk!(i, vkCreateDevice)(physical, &device_info, ptr::null(), &mut device) },
            "vkCreateDevice",
        )?;
        let d = unsafe { load_device(&i, device) }.ok_or(Error::NoDevice)?;
        let destroy = vk!(d, vkDestroyDevice);
        let owner = Owned::new(device, move |h| unsafe { destroy(h, ptr::null()) });
        let mut queue = VkQueue::null();
        let mut memory = VkPhysicalDeviceMemoryProperties::default();
        unsafe {
            vk!(d, vkGetDeviceQueue)(device, family, 0, &mut queue);
            vk!(i, vkGetPhysicalDeviceMemoryProperties)(physical, &mut memory);
        }
        let name = props
            .deviceName
            .iter()
            .map(|c| c.to_ne_bytes()[0])
            .take_while(|&b| b != 0)
            .collect::<Vec<_>>();
        Ok(Self {
            i,
            d,
            physical,
            family,
            queue,
            name: String::from_utf8_lossy(&name).into_owned(),
            timestamp_period,
            present_fences: maintenance.is_some(),
            max_dimension: props.limits.maxImageDimension2D,
            memory,
            device: owner,
            surface,
            _instance: holder,
        })
    }

    pub fn own<T: Copy + 'static>(
        &self,
        raw: T,
        destroy: unsafe extern "system" fn(VkDevice, T, *const VkAllocationCallbacks),
    ) -> Owned<T> {
        let device = self.device.raw;
        Owned::new(raw, move |h| unsafe { destroy(device, h, ptr::null()) })
    }

    pub fn wait(&self, fence: VkFence) -> Result<(), Error> {
        check(
            unsafe { vk!(self.d, vkWaitForFences)(self.device.raw, 1, &fence, VK_TRUE, u64::MAX) },
            "vkWaitForFences",
        )
    }

    pub fn reset(&self, fence: VkFence) -> Result<(), Error> {
        check(
            unsafe { vk!(self.d, vkResetFences)(self.device.raw, 1, &fence) },
            "vkResetFences",
        )
    }

    pub fn idle(&self) -> Result<(), Error> {
        check(
            unsafe { vk!(self.d, vkDeviceWaitIdle)(self.device.raw) },
            "vkDeviceWaitIdle",
        )
    }

    pub fn semaphore(&self) -> Result<Owned<VkSemaphore>, Error> {
        let mut handle = VkSemaphore::null();
        check(
            unsafe {
                vk!(self.d, vkCreateSemaphore)(
                    self.device.raw,
                    &VkSemaphoreCreateInfo::default(),
                    ptr::null(),
                    &mut handle,
                )
            },
            "vkCreateSemaphore",
        )?;
        Ok(self.own(handle, vk!(self.d, vkDestroySemaphore)))
    }

    pub fn fence(&self, flags: VkFenceCreateFlags) -> Result<Owned<VkFence>, Error> {
        let info = VkFenceCreateInfo {
            flags,
            ..Default::default()
        };
        let mut handle = VkFence::null();
        check(
            unsafe { vk!(self.d, vkCreateFence)(self.device.raw, &info, ptr::null(), &mut handle) },
            "vkCreateFence",
        )?;
        Ok(self.own(handle, vk!(self.d, vkDestroyFence)))
    }
}
