//! Headless smoke test: no surface, no window.
//!
//! Loads `libvulkan.so.1`, creates a Vulkan 1.4 instance with the Khronos
//! validation layer and a debug-utils messenger, lists every physical device
//! with its driver and allowlisted extensions, reads features through a pNext
//! chain, creates and destroys a logical device with a timeline semaphore, and
//! requires zero validation messages.
//!
//! # Environment
//!
//! - Without `AION_VK_SMOKE_REQUIRE=1`, a host that cannot run the check (no
//!   Vulkan loader, a loader older than 1.4, no validation layer, no physical
//!   device, a device older than Vulkan 1.3) skips it with the reason. With
//!   it, each of those is a failure.
//! - `AION_VK_SMOKE_PROFILE=radv-reference` (the dev machine: Mesa RADV 26.3
//!   on RDNA2/RDNA3) also requires at least one RADV device and, on every RADV
//!   device, the extensions the Linux backend is built around. It implies
//!   `AION_VK_SMOKE_REQUIRE=1`. Without a profile the test only checks that
//!   probing and reporting work.
//! - Implicit layers (MangoHud, Steam overlay, gamescope WSI, device-select on
//!   the dev machine) must be off. When `VK_LOADER_LAYERS_DISABLE` is unset,
//!   the test re-runs itself in a child process with
//!   `VK_LOADER_LAYERS_DISABLE=~implicit~`; it never changes its own
//!   environment.
//!
//! Vulkan CI job (see the crate README):
//! `VK_LOADER_LAYERS_DISABLE='~implicit~' AION_VK_ABI_REQUIRE=1 AION_VK_SMOKE_REQUIRE=1 AION_VK_SMOKE_PROFILE=radv-reference cargo test --locked -p aion-vk-sys -- --nocapture`

mod support;

use std::ffi::CStr;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};

use aion_vk_sys::*;

const REQUIRE: &str = "AION_VK_SMOKE_REQUIRE";
const PROFILE: &str = "AION_VK_SMOKE_PROFILE";

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Profile {
    /// Probe and report only.
    Default,
    /// The dev machine: RADV with the backend's extensions.
    RadvReference,
}

fn profile() -> Profile {
    match std::env::var(PROFILE) {
        Err(std::env::VarError::NotPresent) => Profile::Default,
        Ok(v) if v.is_empty() || v == "default" => Profile::Default,
        Ok(v) if v == "radv-reference" => Profile::RadvReference,
        Ok(v) => panic!("{PROFILE}={v:?}: expected `default` or `radv-reference`"),
        Err(e) => panic!("{PROFILE}: {e}"),
    }
}

/// Which switch, if any, makes a skip a failure.
fn required_by() -> Option<&'static str> {
    if profile() == Profile::RadvReference {
        Some("AION_VK_SMOKE_PROFILE=radv-reference")
    } else if support::env_flag(REQUIRE) {
        Some("AION_VK_SMOKE_REQUIRE=1")
    } else {
        None
    }
}

/// Skip with the reason, or fail when the run requires Vulkan.
fn skip(reason: &str) {
    support::skip("Vulkan smoke test", REQUIRE, required_by(), reason);
}

static VALIDATION_MESSAGES: AtomicU32 = AtomicU32::new(0);
static OTHER_MESSAGES: AtomicU32 = AtomicU32::new(0);
static LOADER_WARNINGS: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn on_message(
    severity: VkDebugUtilsMessageSeverityFlagBitsEXT,
    types: VkDebugUtilsMessageTypeFlagsEXT,
    data: *const VkDebugUtilsMessengerCallbackDataEXT,
    _user: *mut c_void,
) -> VkBool32 {
    // SAFETY: the layer passes a valid callback-data struct for the call.
    let text = unsafe {
        let d = &*data;
        if d.pMessage.is_null() {
            String::new()
        } else {
            CStr::from_ptr(d.pMessage).to_string_lossy().into_owned()
        }
    };
    // Validation messages: any ERROR, or a WARNING from validation or
    // performance checks. The loader's own GENERAL warnings (for example
    // "layer forced disabled" because of VK_LOADER_LAYERS_DISABLE) and INFO or
    // VERBOSE output are counted separately.
    let error = severity.intersects(VkDebugUtilsMessageSeverityFlagsEXT::ERROR);
    let warning = severity.intersects(VkDebugUtilsMessageSeverityFlagsEXT::WARNING);
    let checks = types.intersects(
        VkDebugUtilsMessageTypeFlagsEXT::VALIDATION | VkDebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
    );
    if error || (warning && checks) {
        VALIDATION_MESSAGES.fetch_add(1, Ordering::SeqCst);
        eprintln!("VALIDATION {severity:?} {types:?}: {text}");
    } else if warning {
        LOADER_WARNINGS.fetch_add(1, Ordering::SeqCst);
        println!("loader warning: {text}");
    } else {
        OTHER_MESSAGES.fetch_add(1, Ordering::SeqCst);
    }
    VK_FALSE
}

fn check(r: VkResult, what: &str) {
    assert_eq!(r, VkResult::SUCCESS, "{what} failed: {r:?}");
}

fn cstr_array(a: &[c_char]) -> String {
    // SAFETY: Vulkan fills these fixed arrays with NUL-terminated strings.
    unsafe { CStr::from_ptr(a.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn version(v: u32) -> String {
    format!(
        "{}.{}.{}",
        VK_API_VERSION_MAJOR(v),
        VK_API_VERSION_MINOR(v),
        VK_API_VERSION_PATCH(v)
    )
}

/// Extensions the Linux backend depends on and RADV 26.3 reports on every
/// RDNA2/RDNA3 device of the dev machine (`radv-reference` profile only).
const RADV_REQUIRED: &[&CStr] = &[
    VK_KHR_SWAPCHAIN_EXTENSION_NAME,
    VK_KHR_PRESENT_ID_2_EXTENSION_NAME,
    VK_KHR_PRESENT_WAIT_2_EXTENSION_NAME,
    VK_EXT_PRESENT_TIMING_EXTENSION_NAME,
    VK_KHR_CALIBRATED_TIMESTAMPS_EXTENSION_NAME,
    VK_AMD_ANTI_LAG_EXTENSION_NAME,
    VK_EXT_DESCRIPTOR_HEAP_EXTENSION_NAME,
    VK_EXT_PHYSICAL_DEVICE_DRM_EXTENSION_NAME,
    VK_EXT_HDR_METADATA_EXTENSION_NAME,
    VK_KHR_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME,
];

/// Run `tool` on `exe` (Linux binutils / glibc tools).
#[cfg(target_os = "linux")]
fn tool_output(tool: &str, args: &[&str], exe: &std::path::Path) -> Result<String, String> {
    let out = Command::new(tool)
        .args(args)
        .arg(exe)
        .output()
        .map_err(|e| format!("cannot run {tool}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{tool} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn headless_vulkan_smoke() {
    if std::env::var_os("VK_LOADER_LAYERS_DISABLE").is_none() {
        // Implicit layers off unless the caller already chose: run this test
        // again in a child with the filter set, instead of mutating the
        // environment of a multi-threaded process.
        let exe = std::env::current_exe().expect("current_exe");
        let out = Command::new(&exe)
            .args([
                "--exact",
                "headless_vulkan_smoke",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("VK_LOADER_LAYERS_DISABLE", "~implicit~")
            .output()
            .unwrap_or_else(|e| panic!("re-running {}: {e}", exe.display()));
        println!("re-ran in a child with VK_LOADER_LAYERS_DISABLE=~implicit~:");
        print!("{}", String::from_utf8_lossy(&out.stdout));
        eprint!("{}", String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "smoke child failed: {}", out.status);
        return;
    }
    println!(
        "VK_LOADER_LAYERS_DISABLE={} profile={:?}",
        std::env::var("VK_LOADER_LAYERS_DISABLE").unwrap_or_default(),
        profile()
    );
    // SAFETY: the body is a sequence of raw Vulkan calls with valid, live
    // arguments; each call site checks its result.
    unsafe { run_vulkan() }
}

/// Binary-level counterpart of `tests/platform_gate.rs`: this test binary
/// (which links the crate API used above) has no X11 symbol, defined or
/// imported (`nm`), and loads no X11 library (`ldd`).
#[cfg(target_os = "linux")]
#[test]
fn smoke_binary_imports_no_foreign_window_system() {
    let exe = std::env::current_exe().expect("current_exe");
    let nm = match tool_output("nm", &["-C"], &exe) {
        Ok(text) => text,
        Err(e) => {
            support::skip("symbol scan", REQUIRE, required_by(), &e);
            return;
        }
    };
    let symbols = nm.lines().count();
    assert!(
        symbols >= 100,
        "nm listed only {symbols} symbols; is the binary stripped?"
    );
    let found = support::foreign_window_system_lines(&nm);
    assert!(
        found.is_empty(),
        "foreign window-system symbols in {}:\n{}",
        exe.display(),
        found.join("\n")
    );
    let ldd = match tool_output("ldd", &[], &exe) {
        Ok(text) => text,
        Err(e) => {
            support::skip("library scan", REQUIRE, required_by(), &e);
            return;
        }
    };
    let found = support::foreign_window_system_lines(&ldd);
    assert!(
        found.is_empty(),
        "foreign window-system libraries linked into {}:\n{}",
        exe.display(),
        found.join("\n")
    );
    println!(
        "nm: {symbols} symbols, ldd: {} libraries, no foreign window system in {}",
        ldd.lines().count(),
        exe.display()
    );
}

/// The filter used above, on recorded `nm`/`ldd` output.
#[test]
fn import_filter_catches_fixtures() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gate_data/fixtures");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).expect("read fixture");
    for bad in ["nm_bad.txt", "ldd_bad.txt"] {
        let text = read(bad);
        let wanted: Vec<&str> = text.lines().filter(|l| !l.contains("linux-vdso")).collect();
        assert_eq!(
            support::foreign_window_system_lines(&text).len(),
            wanted.len(),
            "{bad}: every line must be caught: {:?}",
            support::foreign_window_system_lines(&text)
        );
    }
    for clean in ["nm_clean.txt", "ldd_clean.txt"] {
        let found = support::foreign_window_system_lines(&read(clean));
        assert!(found.is_empty(), "{clean}: false hits {found:?}");
    }
}

unsafe fn run_vulkan() {
    let lib = match unsafe { VulkanLibrary::load() } {
        Ok(lib) => lib,
        Err(e) => {
            skip(&e.to_string());
            return;
        }
    };
    let e = &lib.entry;
    unsafe {
        let mut loader_version = 0;
        check(
            e.vkEnumerateInstanceVersion.unwrap()(&mut loader_version),
            "vkEnumerateInstanceVersion",
        );
        println!(
            "loader: instance version {} (bindings generated from {})",
            version(loader_version),
            version(VK_HEADER_VERSION_COMPLETE)
        );
        if loader_version < VK_API_VERSION_1_4 {
            skip(&format!(
                "the Vulkan loader is {}, older than 1.4",
                version(loader_version)
            ));
            return;
        }

        // Layers.
        let mut n = 0;
        check(
            e.vkEnumerateInstanceLayerProperties.unwrap()(&mut n, ptr::null_mut()),
            "layer count",
        );
        let mut layers = vec![VkLayerProperties::default(); n as usize];
        check(
            e.vkEnumerateInstanceLayerProperties.unwrap()(&mut n, layers.as_mut_ptr()),
            "layers",
        );
        let layer_names: Vec<String> = layers.iter().map(|l| cstr_array(&l.layerName)).collect();
        println!("instance layers available: {layer_names:?}");
        let validation = c"VK_LAYER_KHRONOS_validation";
        if !layer_names
            .iter()
            .any(|l| l == validation.to_str().unwrap())
        {
            skip(
                "VK_LAYER_KHRONOS_validation is not installed (Arch: vulkan-validation-layers, \
                 Debian: vulkan-validationlayers)",
            );
            return;
        }

        // Instance extensions.
        let mut n = 0;
        check(
            e.vkEnumerateInstanceExtensionProperties.unwrap()(ptr::null(), &mut n, ptr::null_mut()),
            "instance extension count",
        );
        let mut exts = vec![VkExtensionProperties::default(); n as usize];
        check(
            e.vkEnumerateInstanceExtensionProperties.unwrap()(
                ptr::null(),
                &mut n,
                exts.as_mut_ptr(),
            ),
            "instance extensions",
        );
        let inst_ext: Vec<String> = exts.iter().map(|x| cstr_array(&x.extensionName)).collect();
        let inst_wanted: Vec<&GeneratedExtension> = GENERATED_EXTENSIONS
            .iter()
            .filter(|x| x.kind == ExtensionKind::Instance)
            .collect();
        for x in &inst_wanted {
            let name = x.name.to_str().unwrap();
            println!(
                "  instance ext {name:<40} {}",
                if inst_ext.iter().any(|e| e == name) {
                    "reported"
                } else {
                    "NOT reported"
                }
            );
        }
        if !inst_ext.iter().any(|e| e == "VK_EXT_debug_utils") {
            skip("the loader does not report VK_EXT_debug_utils");
            return;
        }

        // Instance with validation + debug utils; the messenger is also chained
        // into vkCreateInstance so creation/destruction is covered.
        let mut messenger_info = VkDebugUtilsMessengerCreateInfoEXT {
            messageSeverity: VkDebugUtilsMessageSeverityFlagsEXT::VERBOSE
                | VkDebugUtilsMessageSeverityFlagsEXT::INFO
                | VkDebugUtilsMessageSeverityFlagsEXT::WARNING
                | VkDebugUtilsMessageSeverityFlagsEXT::ERROR,
            messageType: VkDebugUtilsMessageTypeFlagsEXT::GENERAL
                | VkDebugUtilsMessageTypeFlagsEXT::VALIDATION
                | VkDebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            pfnUserCallback: Some(on_message),
            ..Default::default()
        };
        let app_info = VkApplicationInfo {
            pApplicationName: c"aion-vk-sys smoke".as_ptr(),
            pEngineName: c"Aionios".as_ptr(),
            apiVersion: VK_API_VERSION_1_4,
            ..Default::default()
        };
        let layer_ptrs = [validation.as_ptr()];
        let ext_ptrs = [VK_EXT_DEBUG_UTILS_EXTENSION_NAME.as_ptr()];
        let mut create_info = VkInstanceCreateInfo {
            pApplicationInfo: &app_info,
            enabledLayerCount: layer_ptrs.len() as u32,
            ppEnabledLayerNames: layer_ptrs.as_ptr(),
            enabledExtensionCount: ext_ptrs.len() as u32,
            ppEnabledExtensionNames: ext_ptrs.as_ptr(),
            ..Default::default()
        };
        vk_push_next(&mut create_info, &mut messenger_info);
        let mut instance = VkInstance::null();
        check(
            e.vkCreateInstance.unwrap()(&create_info, ptr::null(), &mut instance),
            "vkCreateInstance(1.4)",
        );
        let ifn = lib.load_instance(instance);
        let mut messenger = VkDebugUtilsMessengerEXT::null();
        check(
            ifn.vkCreateDebugUtilsMessengerEXT.unwrap()(
                instance,
                &messenger_info,
                ptr::null(),
                &mut messenger,
            ),
            "vkCreateDebugUtilsMessengerEXT",
        );
        println!("instance: Vulkan 1.4 with VK_LAYER_KHRONOS_validation and VK_EXT_debug_utils");

        // Physical devices.
        let mut n = 0;
        check(
            ifn.vkEnumeratePhysicalDevices.unwrap()(instance, &mut n, ptr::null_mut()),
            "device count",
        );
        let mut pds = vec![VkPhysicalDevice::null(); n as usize];
        check(
            ifn.vkEnumeratePhysicalDevices.unwrap()(instance, &mut n, pds.as_mut_ptr()),
            "devices",
        );
        let destroy_instance = || {
            ifn.vkDestroyDebugUtilsMessengerEXT.unwrap()(instance, messenger, ptr::null());
            ifn.vkDestroyInstance.unwrap()(instance, ptr::null());
        };
        if pds.is_empty() {
            destroy_instance();
            skip("the loader reports no physical device");
            return;
        }

        let reference = profile() == Profile::RadvReference;
        let mut radv_devices = 0;
        let mut chosen: Option<(VkPhysicalDevice, bool, u32)> = None;
        for (i, &pd) in pds.iter().enumerate() {
            // Device extensions first: the DRM properties struct is only chained when reported.
            let mut n = 0;
            check(
                ifn.vkEnumerateDeviceExtensionProperties.unwrap()(
                    pd,
                    ptr::null(),
                    &mut n,
                    ptr::null_mut(),
                ),
                "device extension count",
            );
            let mut exts = vec![VkExtensionProperties::default(); n as usize];
            check(
                ifn.vkEnumerateDeviceExtensionProperties.unwrap()(
                    pd,
                    ptr::null(),
                    &mut n,
                    exts.as_mut_ptr(),
                ),
                "device extensions",
            );
            let dev_ext: Vec<String> = exts.iter().map(|x| cstr_array(&x.extensionName)).collect();
            let has = |name: &CStr| dev_ext.iter().any(|e| e == name.to_str().unwrap());

            let mut driver = VkPhysicalDeviceDriverProperties::default();
            let mut drm = VkPhysicalDeviceDrmPropertiesEXT::default();
            let mut props = VkPhysicalDeviceProperties2::default();
            vk_push_next(&mut props, &mut driver);
            if has(VK_EXT_PHYSICAL_DEVICE_DRM_EXTENSION_NAME) {
                vk_push_next(&mut props, &mut drm);
            }
            ifn.vkGetPhysicalDeviceProperties2.unwrap()(pd, &mut props);
            let p = &props.properties;
            println!(
                "GPU{i}: {} | type {:?} | API {} | driver {:?} {} ({}) | vendor 0x{:04x} device 0x{:04x}",
                cstr_array(&p.deviceName),
                p.deviceType,
                version(p.apiVersion),
                driver.driverID,
                cstr_array(&driver.driverName),
                cstr_array(&driver.driverInfo),
                p.vendorID,
                p.deviceID
            );
            if drm.hasRender != 0 {
                println!(
                    "      DRM primary {}:{} render {}:{}",
                    drm.primaryMajor, drm.primaryMinor, drm.renderMajor, drm.renderMinor
                );
            }
            let mut reported = Vec::new();
            let mut missing = Vec::new();
            for x in GENERATED_EXTENSIONS
                .iter()
                .filter(|x| x.kind == ExtensionKind::Device)
            {
                if has(x.name) {
                    reported.push(x.name.to_str().unwrap());
                } else {
                    missing.push(x.name.to_str().unwrap());
                }
            }
            println!(
                "      allowlisted device extensions reported ({}): {}",
                reported.len(),
                reported.join(" ")
            );
            println!(
                "      allowlisted device extensions NOT reported ({}): {}",
                missing.len(),
                missing.join(" ")
            );
            if driver.driverID == VkDriverId::MESA_RADV {
                radv_devices += 1;
                let absent: Vec<&str> = RADV_REQUIRED
                    .iter()
                    .filter(|n| !has(n))
                    .map(|n| n.to_str().unwrap())
                    .collect();
                if reference {
                    assert!(absent.is_empty(), "RADV GPU{i} is missing {absent:?}");
                    println!(
                        "      radv-reference: all {} backend extensions present",
                        RADV_REQUIRED.len()
                    );
                } else {
                    println!(
                        "      RADV backend extensions missing ({}): {}",
                        absent.len(),
                        absent.join(" ")
                    );
                }
            }
            let discrete = p.deviceType == VkPhysicalDeviceType::DISCRETE_GPU;
            if chosen.is_none() || (discrete && !chosen.unwrap().1) {
                chosen = Some((pd, discrete, p.apiVersion));
            }
        }
        if reference {
            assert!(
                radv_devices > 0,
                "{PROFILE}=radv-reference but no RADV device was found"
            );
        }

        // Features through a pNext chain on the chosen device. The engine's
        // minimum is a Vulkan 1.3 device; the 1.4 struct is only chained when
        // the device reports 1.4.
        let (pd, _, device_api) = chosen.unwrap();
        if device_api < VK_API_VERSION_1_3 {
            destroy_instance();
            skip(&format!(
                "the chosen device reports Vulkan {}, older than 1.3",
                version(device_api)
            ));
            return;
        }
        let mut f12 = VkPhysicalDeviceVulkan12Features::default();
        let mut f13 = VkPhysicalDeviceVulkan13Features::default();
        let mut f14 = VkPhysicalDeviceVulkan14Features::default();
        let mut features = VkPhysicalDeviceFeatures2::default();
        vk_push_next(&mut features, &mut f12);
        vk_push_next(&mut features, &mut f13);
        if device_api >= VK_API_VERSION_1_4 {
            vk_push_next(&mut features, &mut f14);
        }
        ifn.vkGetPhysicalDeviceFeatures2.unwrap()(pd, &mut features);
        println!(
            "chosen device features: timelineSemaphore={} dynamicRendering={} synchronization2={} maintenance5={} pushDescriptor={}",
            f12.timelineSemaphore,
            f13.dynamicRendering,
            f13.synchronization2,
            f14.maintenance5,
            f14.pushDescriptor
        );

        // Logical device with one queue, then the device dispatch table.
        let mut nq = 0;
        ifn.vkGetPhysicalDeviceQueueFamilyProperties.unwrap()(pd, &mut nq, ptr::null_mut());
        let mut qf = vec![VkQueueFamilyProperties::default(); nq as usize];
        ifn.vkGetPhysicalDeviceQueueFamilyProperties.unwrap()(pd, &mut nq, qf.as_mut_ptr());
        let family = qf
            .iter()
            .position(|q| q.queueFlags.contains(VkQueueFlags::GRAPHICS))
            .expect("graphics queue family") as u32;
        let priority = 1.0f32;
        let queue_info = VkDeviceQueueCreateInfo {
            queueFamilyIndex: family,
            queueCount: 1,
            pQueuePriorities: &priority,
            ..Default::default()
        };
        let mut enable13 = VkPhysicalDeviceVulkan13Features {
            dynamicRendering: f13.dynamicRendering,
            synchronization2: f13.synchronization2,
            ..Default::default()
        };
        let mut enable12 = VkPhysicalDeviceVulkan12Features {
            timelineSemaphore: f12.timelineSemaphore,
            ..Default::default()
        };
        assert_eq!(
            enable12.timelineSemaphore, VK_TRUE,
            "timelineSemaphore is core 1.2 and required"
        );
        let mut device_info = VkDeviceCreateInfo {
            queueCreateInfoCount: 1,
            pQueueCreateInfos: &queue_info,
            ..Default::default()
        };
        vk_push_next(&mut device_info, &mut enable13);
        vk_push_next(&mut device_info, &mut enable12);
        let mut device = VkDevice::null();
        check(
            ifn.vkCreateDevice.unwrap()(pd, &device_info, ptr::null(), &mut device),
            "vkCreateDevice",
        );
        let dfn = load_device(&ifn, device).expect("vkGetDeviceProcAddr");
        let mut queue = VkQueue::null();
        dfn.vkGetDeviceQueue.unwrap()(device, family, 0, &mut queue);
        assert!(!queue.is_null());

        // A core 1.2 timeline semaphore signalled from the host.
        let mut timeline = VkSemaphoreTypeCreateInfo {
            semaphoreType: VkSemaphoreType::TIMELINE,
            initialValue: 0,
            ..Default::default()
        };
        let mut sem_info = VkSemaphoreCreateInfo::default();
        vk_push_next(&mut sem_info, &mut timeline);
        let mut sem = VkSemaphore::null();
        check(
            dfn.vkCreateSemaphore.unwrap()(device, &sem_info, ptr::null(), &mut sem),
            "vkCreateSemaphore",
        );
        let signal = VkSemaphoreSignalInfo {
            semaphore: sem,
            value: 7,
            ..Default::default()
        };
        check(
            dfn.vkSignalSemaphore.unwrap()(device, &signal),
            "vkSignalSemaphore",
        );
        let mut value = 0u64;
        check(
            dfn.vkGetSemaphoreCounterValue.unwrap()(device, sem, &mut value),
            "vkGetSemaphoreCounterValue",
        );
        assert_eq!(value, 7);
        check(dfn.vkDeviceWaitIdle.unwrap()(device), "vkDeviceWaitIdle");
        dfn.vkDestroySemaphore.unwrap()(device, sem, ptr::null());
        dfn.vkDestroyDevice.unwrap()(device, ptr::null());
        println!(
            "logical device: created, queue {queue:?}, timeline semaphore reached {value}, destroyed"
        );

        destroy_instance();
    }
    let v = VALIDATION_MESSAGES.load(Ordering::SeqCst);
    println!(
        "validation messages: {v} (loader warnings: {}, info/verbose messages: {})",
        LOADER_WARNINGS.load(Ordering::SeqCst),
        OTHER_MESSAGES.load(Ordering::SeqCst)
    );
    assert_eq!(v, 0, "validation reported {v} messages");
}
