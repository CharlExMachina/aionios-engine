//! Runtime loading of the Vulkan loader library with `dlopen`.

use core::ffi::CStr;
use core::fmt;

use crate::{
    PFN_vkGetDeviceProcAddr, PFN_vkGetInstanceProcAddr, VkDevice, VkDeviceFn, VkEntryFn,
    VkInstance, VkInstanceFn,
};

/// The Vulkan loader's soname on Linux.
pub const LIBVULKAN_SONAME: &CStr = c"libvulkan.so.1";

#[cfg(target_os = "linux")]
mod sys {
    use core::ffi::{c_char, c_int, c_void};
    pub const RTLD_NOW: c_int = 2;
    pub const RTLD_LOCAL: c_int = 0;
    // glibc 2.34+ and musl provide these in libc itself; std already links it.
    unsafe extern "C" {
        pub fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        pub fn dlerror() -> *mut c_char;
        pub fn dlclose(handle: *mut c_void) -> c_int;
    }
}

/// Why the Vulkan loader could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// `dlopen` failed: no Vulkan loader is installed, or it cannot be found.
    LibraryNotFound {
        /// The library that was requested.
        library: String,
        /// `dlerror()` text.
        reason: String,
    },
    /// The library has no `vkGetInstanceProcAddr` export.
    MissingEntryPoint {
        /// The library that was opened.
        library: String,
    },
    /// Runtime loading is only implemented for Linux.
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

/// The opened Vulkan loader and its global commands.
///
/// # What stays valid
///
/// After a successful load the library is never closed, so the code behind
/// every function pointer resolved through it stays mapped for the life of
/// the process. That is the only lifetime this type extends. Vulkan objects
/// keep their own lifetimes: an instance or device is valid from its creation
/// until it is destroyed, and a dispatch table loaded for it may only be
/// called while it is alive.
///
/// # What a `Some` slot means
///
/// A `Some` command in [`VkEntryFn`], [`VkInstanceFn`] or [`VkDeviceFn`] means
/// only that the loader or driver returned a pointer for that exact name.
/// The loader returns pointers for commands whose extension was not enabled
/// (instance-level lookups of device-extension commands, for example), and
/// returns nothing for a core command beyond the version in use. Before
/// calling one, check that the API version, extension (supported *and*
/// enabled) and feature bits it needs are present, and that the instance or
/// device the table was loaded for is alive.
#[derive(Copy, Clone)]
pub struct VulkanLibrary {
    get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
    /// Global commands (`vkCreateInstance`, `vkEnumerateInstance*`).
    pub entry: VkEntryFn,
}

impl VulkanLibrary {
    /// Open `libvulkan.so.1` and resolve the global commands.
    ///
    /// # Safety
    /// Opening a shared library runs its initialisers; the Vulkan loader found
    /// on the library path is trusted.
    pub unsafe fn load() -> Result<Self, LoadError> {
        // SAFETY: forwarded to the caller.
        unsafe { Self::load_from(LIBVULKAN_SONAME) }
    }

    /// Open a specific Vulkan loader library (a soname or a path).
    ///
    /// # Safety
    /// As [`VulkanLibrary::load`]; `library` must be a Vulkan loader.
    #[cfg(target_os = "linux")]
    pub unsafe fn load_from(library: &CStr) -> Result<Self, LoadError> {
        let name = library.to_string_lossy().into_owned();
        // SAFETY: `library` is NUL-terminated; dlopen/dlsym/dlerror/dlclose
        // are thread-safe in glibc and musl. On success the handle is never
        // closed (see "What stays valid"); a library without the entry point
        // is closed before returning, and nothing from it was kept.
        unsafe {
            let handle = sys::dlopen(library.as_ptr(), sys::RTLD_NOW | sys::RTLD_LOCAL);
            if handle.is_null() {
                let err = sys::dlerror();
                let reason = if err.is_null() {
                    "unknown dlopen error".to_string()
                } else {
                    CStr::from_ptr(err).to_string_lossy().into_owned()
                };
                return Err(LoadError::LibraryNotFound {
                    library: name,
                    reason,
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

    /// Runtime loading is Linux-only; other platforms use their native API.
    ///
    /// # Safety
    /// Always safe; returns [`LoadError::UnsupportedPlatform`].
    #[cfg(not(target_os = "linux"))]
    pub unsafe fn load_from(_library: &CStr) -> Result<Self, LoadError> {
        Err(LoadError::UnsupportedPlatform)
    }

    /// `vkGetInstanceProcAddr` from the loader.
    pub fn get_instance_proc_addr(&self) -> PFN_vkGetInstanceProcAddr {
        self.get_instance_proc_addr
    }

    /// Resolve every instance-level command for `instance`.
    ///
    /// Each slot is `None` when the loader returned NULL for that name; a
    /// `Some` slot is only a successful lookup (see [`VulkanLibrary`]).
    ///
    /// # Safety
    /// `instance` must be a live instance created through this library. The
    /// returned table may only be used while `instance` is alive.
    pub unsafe fn load_instance(&self, instance: VkInstance) -> VkInstanceFn {
        let gipa = self.get_instance_proc_addr;
        // SAFETY: the loader returns NULL or the named command for `instance`.
        unsafe { VkInstanceFn::load(|n| gipa(instance, n.as_ptr())) }
    }
}

/// Resolve every device-level command for `device`.
///
/// Returns `None` when `instance_fn` has no `vkGetDeviceProcAddr`. Each slot
/// of the table is `None` when the driver returned NULL for that name; a
/// `Some` slot is only a successful lookup (see [`VulkanLibrary`]).
///
/// # Safety
/// `device` must be a live device created from the instance `instance_fn` was
/// loaded for. The returned table may only be used while `device` is alive.
pub unsafe fn load_device(instance_fn: &VkInstanceFn, device: VkDevice) -> Option<VkDeviceFn> {
    let gdpa: PFN_vkGetDeviceProcAddr = instance_fn.vkGetDeviceProcAddr?;
    // SAFETY: the driver returns NULL or the named command for `device`.
    Some(unsafe { VkDeviceFn::load(|n| gdpa(device, n.as_ptr())) })
}
