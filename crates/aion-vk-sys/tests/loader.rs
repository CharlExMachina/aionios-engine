use std::ffi::CStr;

use aion_vk_sys::*;

extern "system" fn fake_create_device(
    _physical_device: VkPhysicalDevice,
    _create_info: *const VkDeviceCreateInfo,
    _allocator: *const VkAllocationCallbacks,
    _device: *mut VkDevice,
) -> VkResult {
    VkResult::ERROR_INITIALIZATION_FAILED
}

extern "system" fn fake_get_calibrated_timestamps(
    _device: VkDevice,
    _count: u32,
    _infos: *const VkCalibratedTimestampInfoKHR,
    _timestamps: *mut u64,
    _max_deviation: *mut u64,
) -> VkResult {
    VkResult::ERROR_INITIALIZATION_FAILED
}

extern "system" fn fake_get_calibrateable_time_domains(
    _physical_device: VkPhysicalDevice,
    _count: *mut u32,
    _domains: *mut VkTimeDomainKHR,
) -> VkResult {
    VkResult::ERROR_INITIALIZATION_FAILED
}

type Entry = (&'static str, PFN_vkVoidFunction);

fn create_device_entry() -> Entry {
    let f: PFN_vkCreateDevice = fake_create_device;
    let f = unsafe { core::mem::transmute::<PFN_vkCreateDevice, PFN_vkVoidFunction>(f) };
    ("vkCreateDevice", f)
}

fn calibrated_timestamps_entry() -> Entry {
    let f: PFN_vkGetCalibratedTimestampsEXT = fake_get_calibrated_timestamps;
    let f =
        unsafe { core::mem::transmute::<PFN_vkGetCalibratedTimestampsEXT, PFN_vkVoidFunction>(f) };
    ("vkGetCalibratedTimestampsEXT", f)
}

fn time_domains_entry() -> Entry {
    let f: PFN_vkGetPhysicalDeviceCalibrateableTimeDomainsEXT = fake_get_calibrateable_time_domains;
    let f = unsafe {
        core::mem::transmute::<PFN_vkGetPhysicalDeviceCalibrateableTimeDomainsEXT, PFN_vkVoidFunction>(
            f,
        )
    };
    ("vkGetPhysicalDeviceCalibrateableTimeDomainsEXT", f)
}

fn resolver<'a>(
    known: &'a [Entry],
    asked: &'a mut Vec<String>,
) -> impl FnMut(&CStr) -> Option<PFN_vkVoidFunction> + 'a {
    move |name: &CStr| {
        let name = name.to_str().expect("utf-8 command name");
        asked.push(name.to_string());
        known.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
    }
}

#[test]
fn absent_commands_stay_none() {
    let mut asked = Vec::new();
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
    let table = unsafe { VkInstanceFn::load(resolver(&[create_device_entry()], &mut asked)) };
    assert_eq!(
        table.vkCreateDevice.map(|f| f as usize),
        Some(fake_create_device as PFN_vkCreateDevice as usize)
    );
    assert!(table.vkDestroyInstance.is_none());
    assert!(table.vkGetDeviceProcAddr.is_none());
}

#[test]
fn ext_only_alias_lookup_fills_only_the_ext_slot() {
    let mut asked = Vec::new();
    let dev = unsafe { VkDeviceFn::load(resolver(&[calibrated_timestamps_entry()], &mut asked)) };
    assert_eq!(
        dev.vkGetCalibratedTimestampsEXT.map(|f| f as usize),
        Some(fake_get_calibrated_timestamps as PFN_vkGetCalibratedTimestampsEXT as usize)
    );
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
    let known = [time_domains_entry()];
    let inst = unsafe { VkInstanceFn::load(resolver(&known, &mut asked)) };
    assert_eq!(
        inst.vkGetPhysicalDeviceCalibrateableTimeDomainsEXT
            .map(|f| f as usize),
        Some(
            fake_get_calibrateable_time_domains
                as PFN_vkGetPhysicalDeviceCalibrateableTimeDomainsEXT as usize
        )
    );
    assert!(
        inst.vkGetPhysicalDeviceCalibrateableTimeDomainsKHR
            .is_none()
    );
}

#[test]
fn load_device_without_get_device_proc_addr_is_none() {
    let mut asked = Vec::new();
    let inst = unsafe { VkInstanceFn::load(resolver(&[], &mut asked)) };
    assert!(unsafe { load_device(&inst, VkDevice::null()) }.is_none());
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::path::{Path, PathBuf};

    fn mapped(path: &Path) -> bool {
        let path = path.to_str().expect("utf-8 path");
        std::fs::read_to_string("/proc/self/maps")
            .expect("read /proc/self/maps")
            .lines()
            .any(|l| l.ends_with(path))
    }

    fn library_without_entry_point() -> PathBuf {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("aion-vk-sys-loader-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create fixture dir");
        let source = dir.join("no_entry_point.c");
        std::fs::write(
            &source,
            "int aion_vk_sys_no_entry_point(void) { return 7; }\n",
        )
        .expect("write fixture source");
        let library = dir.join("libaion_vk_sys_no_entry_point.so");
        let target = format!("{}-unknown-linux-gnu", std::env::consts::ARCH);
        let compiler = cc::Build::new()
            .cargo_metadata(false)
            .cargo_warnings(false)
            .target(&target)
            .host(&target)
            .opt_level(0)
            .out_dir(&dir)
            .try_get_compiler()
            .expect("the C compiler that links this test binary");
        let out = compiler
            .to_command()
            .args(["-shared", "-fPIC", "-o"])
            .arg(&library)
            .arg(&source)
            .output()
            .expect("run the C compiler");
        assert!(
            out.status.success(),
            "building {} failed:\n{}",
            library.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        library
    }

    #[test]
    fn missing_library_names_the_library_and_the_package() {
        let path = c"/nonexistent/aion-vk-sys-test/libvulkan.so.1";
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

    #[test]
    fn library_without_entry_point_is_rejected() {
        match unsafe { VulkanLibrary::load_from(c"libc.so.6") } {
            Err(LoadError::MissingEntryPoint { library }) => {
                assert_eq!(library, "libc.so.6");
                let text = LoadError::MissingEntryPoint { library }.to_string();
                assert!(text.contains("vkGetInstanceProcAddr"), "{text}");
            }
            Err(other) => panic!("libc.so.6: unexpected {other:?}"),
            Ok(_) => panic!("libc.so.6 loaded as a Vulkan loader"),
        }
    }

    #[test]
    fn rejected_library_is_closed() {
        let library = library_without_entry_point();
        assert!(
            !mapped(&library),
            "{} is mapped before the test loads it",
            library.display()
        );
        let c = std::ffi::CString::new(library.to_str().expect("utf-8 path")).unwrap();
        match unsafe { VulkanLibrary::load_from(&c) } {
            Err(LoadError::MissingEntryPoint { .. }) => {}
            Err(other) => panic!("{}: unexpected {other:?}", library.display()),
            Ok(_) => panic!("{} loaded as a Vulkan loader", library.display()),
        }
        assert!(
            !mapped(&library),
            "{} is still mapped after MissingEntryPoint: the handle leaked",
            library.display()
        );
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn runtime_loading_is_linux_only() {
    let err = unsafe { VulkanLibrary::load() }.err().expect("not Linux");
    assert_eq!(err, LoadError::UnsupportedPlatform);
}
