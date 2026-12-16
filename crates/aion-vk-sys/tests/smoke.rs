//! Headless smoke test: no surface, no window.
//!
//! Loads `libvulkan.so.1`, creates a Vulkan 1.4 instance with the Khronos
//! validation layer and a debug-utils messenger, lists every physical device
//! with its driver and allowlisted extensions, reads features through a pNext
//! chain, creates and destroys a logical device, and requires zero validation
//! messages. On RADV it also requires the extensions the Linux backend is built
//! around.
//!
//! The same test binary is scanned with `nm` for X11 (Xlib/XCB) symbols.
//!
//! Run it with implicit layers disabled (MangoHud, Steam overlay, gamescope
//! WSI and device-select are installed as implicit layers on the dev machine):
//! `VK_LOADER_LAYERS_DISABLE='~implicit~' cargo test -p aion-vk-sys --test smoke -- --nocapture`.
//! The test sets that variable itself when it is missing. Without a Vulkan
//! loader the Vulkan part is skipped with the reason, unless
//! `AION_VK_SMOKE_REQUIRE=1`.

use std::ffi::CStr;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};

use aion_vk_sys::*;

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
/// RDNA2/RDNA3 device of the dev machine.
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

/// Symbols whose presence means X11 window-system code was linked in.
fn x11_symbols(exe: &std::path::Path) -> Result<Vec<String>, String> {
    let out = Command::new("nm")
        .arg("-C")
        .arg(exe)
        .output()
        .map_err(|e| format!("cannot run nm: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "nm failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let lines = text.lines().count();
    if lines < 100 {
        return Err(format!(
            "nm listed only {lines} symbols; is the binary stripped?"
        ));
    }
    Ok(text
        .lines()
        .filter(|l| {
            let l = l.to_ascii_lowercase();
            l.contains("xlib") || l.contains("xcb") || l.contains("libx11")
        })
        .map(str::to_string)
        .collect())
}

#[test]
fn headless_vulkan_smoke() {
    // 1. Symbol scan of this very binary (it links the whole crate API used below).
    let exe = std::env::current_exe().expect("current_exe");
    match x11_symbols(&exe) {
        Ok(found) => assert!(
            found.is_empty(),
            "X11 symbols in {}:\n{}",
            exe.display(),
            found.join("\n")
        ),
        Err(e) => panic!("symbol scan: {e}"),
    }
    println!("nm: no xlib/xcb symbols in {}", exe.display());

    // 2. Implicit layers off unless the caller already chose.
    if std::env::var_os("VK_LOADER_LAYERS_DISABLE").is_none() {
        // SAFETY: this is the only test in this binary, so no other thread
        // reads or writes the environment.
        unsafe { std::env::set_var("VK_LOADER_LAYERS_DISABLE", "~implicit~") };
    }
    println!(
        "VK_LOADER_LAYERS_DISABLE={}",
        std::env::var("VK_LOADER_LAYERS_DISABLE").unwrap_or_default()
    );

    // SAFETY: the whole body is a sequence of raw Vulkan calls with valid,
    // live arguments; each call site checks its result.
    unsafe { run_vulkan() }
}

unsafe fn run_vulkan() {
    let lib = match unsafe { VulkanLibrary::load() } {
        Ok(lib) => lib,
        Err(e) => {
            if std::env::var_os("AION_VK_SMOKE_REQUIRE").is_some() {
                panic!("{e}");
            }
            println!("SKIPPED Vulkan part: {e}");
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
        assert!(
            loader_version >= VK_API_VERSION_1_4,
            "loader is older than Vulkan 1.4"
        );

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
        assert!(
            layer_names
                .iter()
                .any(|l| l == validation.to_str().unwrap()),
            "VK_LAYER_KHRONOS_validation is not installed; the smoke test requires it"
        );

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
        assert!(inst_ext.iter().any(|e| e == "VK_EXT_debug_utils"));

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
        assert!(!pds.is_empty(), "no physical devices");

        let mut chosen: Option<(VkPhysicalDevice, bool)> = None;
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
                let absent: Vec<&str> = RADV_REQUIRED
                    .iter()
                    .filter(|n| !has(n))
                    .map(|n| n.to_str().unwrap())
                    .collect();
                assert!(absent.is_empty(), "RADV GPU{i} is missing {absent:?}");
                println!(
                    "      RADV: all {} backend extensions present",
                    RADV_REQUIRED.len()
                );
            }
            let discrete = p.deviceType == VkPhysicalDeviceType::DISCRETE_GPU;
            if chosen.is_none() || (discrete && !chosen.unwrap().1) {
                chosen = Some((pd, discrete));
            }
        }

        // Features through a pNext chain on the chosen device.
        let (pd, _) = chosen.unwrap();
        let mut f12 = VkPhysicalDeviceVulkan12Features::default();
        let mut f13 = VkPhysicalDeviceVulkan13Features::default();
        let mut f14 = VkPhysicalDeviceVulkan14Features::default();
        let mut features = VkPhysicalDeviceFeatures2::default();
        vk_push_next(&mut features, &mut f12);
        vk_push_next(&mut features, &mut f13);
        vk_push_next(&mut features, &mut f14);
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

        ifn.vkDestroyDebugUtilsMessengerEXT.unwrap()(instance, messenger, ptr::null());
        ifn.vkDestroyInstance.unwrap()(instance, ptr::null());
    }
    let v = VALIDATION_MESSAGES.load(Ordering::SeqCst);
    println!(
        "validation messages: {v} (loader warnings: {}, info/verbose messages: {})",
        LOADER_WARNINGS.load(Ordering::SeqCst),
        OTHER_MESSAGES.load(Ordering::SeqCst)
    );
    assert_eq!(v, 0, "validation reported {v} messages");
}
