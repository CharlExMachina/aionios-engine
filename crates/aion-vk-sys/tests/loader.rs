//! Loader error paths and dispatch-table resolution, without a Vulkan driver.
//!
//! The `dlopen` tests are Linux-only (other platforms return
//! `UnsupportedPlatform`, checked below). This binary opens no Vulkan loader,
//! so `/proc/self/maps` shows only what these tests map.

use std::ffi::CStr;

use aion_vk_sys::*;

unsafe extern "system" fn dummy_command() {}

fn dummy() -> PFN_vkVoidFunction {
    dummy_command
}

/// A resolver that returns `dummy` for the listed names only, and records
/// every name it was asked for.
fn resolver<'a>(
    known: &'a [&'a str],
    asked: &'a mut Vec<String>,
) -> impl FnMut(&CStr) -> Option<PFN_vkVoidFunction> + 'a {
    move |name: &CStr| {
        let name = name.to_str().expect("utf-8 command name");
        asked.push(name.to_string());
        known.contains(&name).then(dummy)
    }
}

fn is_dummy<F: Copy>(f: Option<F>) -> bool {
    assert_eq!(size_of::<F>(), size_of::<usize>());
    // SAFETY: every `PFN_*` is a function pointer, the same size as `usize`.
    f.is_some_and(|f| unsafe { core::mem::transmute_copy::<F, usize>(&f) } == dummy() as usize)
}

#[test]
fn absent_commands_stay_none() {
    let mut asked = Vec::new();
    // SAFETY: the resolver returns None or `dummy`, which is never called.
    let table = unsafe { VkInstanceFn::load(resolver(&[], &mut asked)) };
    assert!(table.vkCreateDevice.is_none());
    assert!(table.vkGetDeviceProcAddr.is_none());
    assert!(
        table
            .vkGetPhysicalDeviceCalibrateableTimeDomainsKHR
            .is_none()
    );
    assert!(asked.iter().any(|n| n == "vkCreateDevice"));

    let mut asked = Vec::new();
    // SAFETY: as above.
    let table = unsafe { VkInstanceFn::load(resolver(&["vkCreateDevice"], &mut asked)) };
    assert!(is_dummy(table.vkCreateDevice));
    assert!(table.vkDestroyInstance.is_none());
    assert!(table.vkGetDeviceProcAddr.is_none());
}

/// Each alias has its own slot, looked up by its exact name: a driver that
/// only exposes the EXT spelling fills only the EXT slot.
#[test]
fn ext_only_alias_lookup_fills_only_the_ext_slot() {
    let mut asked = Vec::new();
    // SAFETY: as above.
    let dev = unsafe { VkDeviceFn::load(resolver(&["vkGetCalibratedTimestampsEXT"], &mut asked)) };
    assert!(is_dummy(dev.vkGetCalibratedTimestampsEXT));
    assert!(dev.vkGetCalibratedTimestampsKHR.is_none());
    assert_eq!(
        asked
            .iter()
            .filter(|n| n.starts_with("vkGetCalibratedTimestamps"))
            .count(),
        2,
        "each spelling is asked for exactly once"
    );

    let mut asked = Vec::new();
    let names = ["vkGetPhysicalDeviceCalibrateableTimeDomainsEXT"];
    // SAFETY: as above.
    let inst = unsafe { VkInstanceFn::load(resolver(&names, &mut asked)) };
    assert!(is_dummy(
        inst.vkGetPhysicalDeviceCalibrateableTimeDomainsEXT
    ));
    assert!(
        inst.vkGetPhysicalDeviceCalibrateableTimeDomainsKHR
            .is_none()
    );
}

#[test]
fn load_device_without_get_device_proc_addr_is_none() {
    let mut asked = Vec::new();
    // SAFETY: as above.
    let inst = unsafe { VkInstanceFn::load(resolver(&[], &mut asked)) };
    // SAFETY: `load_device` returns before using `device` when the table has
    // no vkGetDeviceProcAddr.
    assert!(unsafe { load_device(&inst, VkDevice::null()) }.is_none());
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    /// True when a file of library `soname` (`libz.so.1` -> any mapped
    /// `libz.so*`, since the soname is usually a symlink to a versioned file)
    /// is mapped into this process.
    fn mapped(soname: &str) -> bool {
        let stem = &soname[..soname.find(".so").expect("soname") + 3];
        let maps = std::fs::read_to_string("/proc/self/maps").expect("read /proc/self/maps");
        maps.lines()
            .filter_map(|l| l.rsplit('/').next())
            .any(|file| file.starts_with(stem))
    }

    #[test]
    fn missing_library_names_the_library_and_the_package() {
        let path = c"/nonexistent/aion-vk-sys-test/libvulkan.so.1";
        // SAFETY: the path does not exist, so nothing is loaded.
        let err = unsafe { VulkanLibrary::load_from(path) }
            .err()
            .expect("a missing library must not load");
        match &err {
            LoadError::LibraryNotFound { library, reason } => {
                assert_eq!(library, path.to_str().unwrap());
                assert!(!reason.is_empty(), "dlerror text is missing");
            }
            other => panic!("expected LibraryNotFound, got {other:?}"),
        }
        let text = err.to_string();
        assert!(text.contains(path.to_str().unwrap()), "{text}");
        assert!(text.contains("vulkan-icd-loader"), "{text}");
        assert!(text.contains("libvulkan1"), "{text}");
    }

    /// A real library without `vkGetInstanceProcAddr` is rejected, and is
    /// closed again (review F5: the handle used to leak).
    #[test]
    fn non_vulkan_library_is_rejected_and_unloaded() {
        // Any small system library this process has not mapped yet.
        let candidates = ["libz.so.1", "libresolv.so.2", "libm.so.6"];
        let mut tried = Vec::new();
        for name in candidates {
            if mapped(name) {
                tried.push(format!("{name}: already mapped"));
                continue;
            }
            let c = std::ffi::CString::new(name).unwrap();
            // SAFETY: a plain system library; its initialisers are trusted.
            match unsafe { VulkanLibrary::load_from(&c) } {
                Err(LoadError::MissingEntryPoint { library }) => {
                    assert_eq!(library, name);
                    let text = LoadError::MissingEntryPoint { library }.to_string();
                    assert!(text.contains("vkGetInstanceProcAddr"), "{text}");
                    assert!(
                        !mapped(name),
                        "{name} is still mapped after MissingEntryPoint: the handle leaked"
                    );
                    println!("{name}: rejected and unloaded ({tried:?})");
                    return;
                }
                Err(LoadError::LibraryNotFound { reason, .. }) => {
                    tried.push(format!("{name}: {reason}"));
                }
                Err(other) => panic!("{name}: unexpected {other:?}"),
                Ok(_) => panic!("{name} loaded as a Vulkan loader"),
            }
        }
        panic!("no candidate library to test with: {tried:?}");
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn runtime_loading_is_linux_only() {
    // SAFETY: always safe off Linux.
    let err = unsafe { VulkanLibrary::load() }.err().expect("not Linux");
    assert_eq!(err, LoadError::UnsupportedPlatform);
}
