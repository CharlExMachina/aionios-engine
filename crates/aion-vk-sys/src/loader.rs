use core::ffi::CStr;
use core::fmt;

use crate::{
    PFN_vkGetDeviceProcAddr, PFN_vkGetInstanceProcAddr, VkDevice, VkDeviceFn, VkEntryFn,
    VkInstance, VkInstanceFn,
};

pub const LIBVULKAN_SONAME: &CStr = c"libvulkan.so.1";

#[cfg(target_os = "linux")]
mod sys {
    use core::ffi::{c_char, c_int, c_void};
    pub const RTLD_NOW: c_int = 2;
    pub const RTLD_LOCAL: c_int = 0;
    unsafe extern "C" {
        pub fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        pub fn dlerror() -> *mut c_char;
        pub fn dlclose(handle: *mut c_void) -> c_int;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    LibraryNotFound { library: String, reason: String },
    MissingEntryPoint { library: String },
    UnsupportedPlatform,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::LibraryNotFound { library, reason } => write!(
                f,
                "Vulkan loader `{library}` could not be opened ({reason}); install the Vulkan ICD loader (Arch: `vulkan-icd-loader`, Debian: `libvulkan1`)"
            ),
            LoadError::MissingEntryPoint { library } => {
                write!(
                    f,
                    "`{library}` does not export vkGetInstanceProcAddr; it is not a Vulkan loader"
                )
            }
            LoadError::UnsupportedPlatform => {
                write!(f, "aion-vk-sys only loads Vulkan at runtime on Linux")
            }
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Copy, Clone)]
pub struct VulkanLibrary {
    get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
    pub entry: VkEntryFn,
}

impl VulkanLibrary {
    /// # Safety
    /// Opening the library runs its initialisers, so the library must be trusted. If it exports `vkGetInstanceProcAddr`, that export must be a Vulkan loader's entry point.
    pub unsafe fn load() -> Result<Self, LoadError> {
        unsafe { Self::load_from(LIBVULKAN_SONAME) }
    }

    /// # Safety
    /// Opening the library runs its initialisers, so the library must be trusted. If it exports `vkGetInstanceProcAddr`, that export must be a Vulkan loader's entry point.
    #[cfg(target_os = "linux")]
    pub unsafe fn load_from(library: &CStr) -> Result<Self, LoadError> {
        let name = library.to_string_lossy().into_owned();
        unsafe {
            let handle = sys::dlopen(library.as_ptr(), sys::RTLD_NOW | sys::RTLD_LOCAL);
            if handle.is_null() {
                return Err(LoadError::LibraryNotFound {
                    library: name,
                    reason: CStr::from_ptr(sys::dlerror())
                        .to_string_lossy()
                        .into_owned(),
                });
            }
            let sym = sys::dlsym(handle, c"vkGetInstanceProcAddr".as_ptr());
            if sym.is_null() {
                sys::dlclose(handle);
                return Err(LoadError::MissingEntryPoint { library: name });
            }
            let gipa =
                core::mem::transmute::<*mut core::ffi::c_void, PFN_vkGetInstanceProcAddr>(sym);
            let entry = VkEntryFn::load(|n| gipa(VkInstance::null(), n.as_ptr()));
            Ok(Self {
                get_instance_proc_addr: gipa,
                entry,
            })
        }
    }

    /// # Safety
    /// Opening the library runs its initialisers, so the library must be trusted. If it exports `vkGetInstanceProcAddr`, that export must be a Vulkan loader's entry point.
    #[cfg(not(target_os = "linux"))]
    pub unsafe fn load_from(_library: &CStr) -> Result<Self, LoadError> {
        Err(LoadError::UnsupportedPlatform)
    }

    /// # Safety
    /// `instance` must be a live instance created through this library. The returned table may be used only while `instance` is alive.
    pub unsafe fn load_instance(&self, instance: VkInstance) -> VkInstanceFn {
        let gipa = self.get_instance_proc_addr;
        unsafe { VkInstanceFn::load(|n| gipa(instance, n.as_ptr())) }
    }
}

/// # Safety
/// When `instance_fn` has `vkGetDeviceProcAddr`, `device` must be a live device created from the instance that table was loaded for, and the returned table may be used only while `device` is alive. When it has none, `device` is not used.
pub unsafe fn load_device(instance_fn: &VkInstanceFn, device: VkDevice) -> Option<VkDeviceFn> {
    let gdpa: PFN_vkGetDeviceProcAddr = instance_fn.vkGetDeviceProcAddr?;
    Some(unsafe { VkDeviceFn::load(|n| gdpa(device, n.as_ptr())) })
}
