#[path = "support/switch.rs"]
mod switch;
#[path = "support/window_system.rs"]
mod window_system;

use std::ffi::CStr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};

use aion_vk_sys::*;

const REQUIRE: &str = "AION_VK_SMOKE_REQUIRE";
const PROFILE: &str = "AION_VK_SMOKE_PROFILE";

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Mode {
    Probe,
    Required,
    RadvReference,
}

impl Mode {
    fn from_values(required: bool, profile: Option<&str>) -> Result<Mode, String> {
        match profile {
            None | Some("default") if required => Ok(Mode::Required),
            None | Some("default") => Ok(Mode::Probe),
            Some("radv-reference") => Ok(Mode::RadvReference),
            Some(v) => Err(format!(
                "{PROFILE}={v:?}: expected `default` or `radv-reference`"
            )),
        }
    }

    fn from_env() -> Mode {
        let required = switch::env_flag(REQUIRE);
        Mode::from_values(required, switch::env_value(PROFILE).as_deref())
            .unwrap_or_else(|e| panic!("{e}"))
    }

    fn required_by(self) -> Option<&'static str> {
        match self {
            Mode::Probe => None,
            Mode::Required => Some("AION_VK_SMOKE_REQUIRE=1"),
            Mode::RadvReference => Some("AION_VK_SMOKE_PROFILE=radv-reference"),
        }
    }

    fn conclude(self, what: &str, outcome: Result<(), String>) {
        if let Err(reason) = outcome {
            switch::skip(what, REQUIRE, self.required_by(), &reason);
        }
    }
}

fn instance_version(entry: &VkEntryFn) -> u32 {
    match entry.vkEnumerateInstanceVersion {
        None => VK_API_VERSION_1_0,
        Some(enumerate) => {
            let mut version = 0;
            check(
                unsafe { enumerate(&mut version) },
                "vkEnumerateInstanceVersion",
            );
            version
        }
    }
}

fn instance_created(result: VkResult) -> Result<(), String> {
    match result {
        VkResult::SUCCESS => Ok(()),
        VkResult::ERROR_INCOMPATIBLE_DRIVER => Err(
            "vkCreateInstance found no compatible Vulkan driver (VK_ERROR_INCOMPATIBLE_DRIVER)"
                .into(),
        ),
        other => panic!("vkCreateInstance(1.4) failed: {other:?}"),
    }
}

fn foreign_window_system_lines(output: &str) -> Vec<String> {
    let needles = window_system::needles();
    output
        .lines()
        .filter(|l| window_system::tokens(l).any(|t| window_system::foreign_token(t, &needles)))
        .map(|l| l.trim().to_string())
        .collect()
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
    let text = unsafe { CStr::from_ptr((*data).pMessage) }
        .to_string_lossy()
        .into_owned();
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
    let mode = Mode::from_env();
    if std::env::var_os("VK_LOADER_LAYERS_DISABLE").is_none() {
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
        "VK_LOADER_LAYERS_DISABLE={} mode={mode:?}",
        std::env::var("VK_LOADER_LAYERS_DISABLE").unwrap_or_default(),
    );
    mode.conclude("Vulkan smoke test", run_vulkan(mode));
}

#[cfg(target_os = "linux")]
#[test]
fn smoke_binary_imports_no_foreign_window_system() {
    let mode = Mode::from_env();
    let exe = std::env::current_exe().expect("current_exe");
    let nm = match tool_output("nm", &["-C"], &exe) {
        Ok(text) => text,
        Err(e) => return mode.conclude("symbol scan", Err(e)),
    };
    let symbols = nm.lines().count();
    assert!(
        symbols >= 100,
        "nm listed only {symbols} symbols; is the binary stripped?"
    );
    let found = foreign_window_system_lines(&nm);
    assert!(
        found.is_empty(),
        "foreign window-system symbols in {}:\n{}",
        exe.display(),
        found.join("\n")
    );
    let ldd = match tool_output("ldd", &[], &exe) {
        Ok(text) => text,
        Err(e) => return mode.conclude("library scan", Err(e)),
    };
    let found = foreign_window_system_lines(&ldd);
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

#[test]
fn import_filter_catches_fixtures() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gate_data/fixtures");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).expect("read fixture");
    for bad in ["nm_bad.txt", "ldd_bad.txt"] {
        let text = read(bad);
        let wanted: Vec<&str> = text.lines().filter(|l| !l.contains("linux-vdso")).collect();
        assert_eq!(
            foreign_window_system_lines(&text).len(),
            wanted.len(),
            "{bad}: every line must be caught: {:?}",
            foreign_window_system_lines(&text)
        );
    }
    for clean in ["nm_clean.txt", "ldd_clean.txt"] {
        let found = foreign_window_system_lines(&read(clean));
        assert!(found.is_empty(), "{clean}: false hits {found:?}");
    }
}

#[test]
fn switch_values_follow_the_readme() {
    assert_eq!(switch::switch_value(REQUIRE, None), Ok(false));
    assert_eq!(switch::switch_value(REQUIRE, Some("0")), Ok(false));
    assert_eq!(switch::switch_value(REQUIRE, Some("1")), Ok(true));
    for bad in ["", "wrong", "true", " 1"] {
        assert!(
            switch::switch_value(REQUIRE, Some(bad)).is_err(),
            "{bad:?} was accepted"
        );
    }
    assert_eq!(Mode::from_values(false, None), Ok(Mode::Probe));
    assert_eq!(Mode::from_values(true, Some("default")), Ok(Mode::Required));
    assert_eq!(
        Mode::from_values(false, Some("radv-reference")),
        Ok(Mode::RadvReference)
    );
    assert!(Mode::from_values(false, Some("")).is_err());
    assert!(Mode::from_values(true, Some("radv")).is_err());
}

#[test]
fn skips_fail_only_when_required() {
    Mode::Probe.conclude("policy check", Err("no device".into()));
    Mode::Required.conclude("policy check", Ok(()));
    for mode in [Mode::Required, Mode::RadvReference] {
        let r = catch_unwind(|| mode.conclude("policy check", Err("no device".into())));
        assert!(r.is_err(), "{mode:?} skipped instead of failing");
    }
}

#[test]
fn absent_instance_version_query_means_vulkan_1_0() {
    let entry = unsafe { VkEntryFn::load(|_| None) };
    assert!(entry.vkEnumerateInstanceVersion.is_none());
    assert_eq!(instance_version(&entry), VK_API_VERSION_1_0);
}

#[test]
fn no_compatible_driver_is_a_skip_reason_and_other_errors_fail() {
    assert_eq!(instance_created(VkResult::SUCCESS), Ok(()));
    let reason = instance_created(VkResult::ERROR_INCOMPATIBLE_DRIVER).unwrap_err();
    assert!(reason.contains("no compatible Vulkan driver"), "{reason}");
    let r = catch_unwind(AssertUnwindSafe(|| {
        instance_created(VkResult::ERROR_INITIALIZATION_FAILED)
    }));
    assert!(r.is_err(), "an unrelated vkCreateInstance error must fail");
}

#[test]
fn host_without_drivers_skips_by_default_and_fails_when_required() {
    let drivers = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("aion-vk-sys-no-drivers-{}", std::process::id()));
    std::fs::create_dir_all(&drivers).expect("create empty driver directory");
    let exe = std::env::current_exe().expect("current_exe");
    let run = |require: &str| {
        Command::new(&exe)
            .args([
                "--exact",
                "headless_vulkan_smoke",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("VK_DRIVER_FILES", &drivers)
            .env("VK_LOADER_LAYERS_DISABLE", "~implicit~")
            .env(REQUIRE, require)
            .env_remove(PROFILE)
            .output()
            .unwrap_or_else(|e| panic!("running {}: {e}", exe.display()))
    };
    let default = run("0");
    let stdout = String::from_utf8_lossy(&default.stdout);
    assert!(
        default.status.success(),
        "default mode failed without drivers:\n{stdout}{}",
        String::from_utf8_lossy(&default.stderr)
    );
    let skipped = stdout
        .lines()
        .find(|l| l.starts_with("SKIPPED Vulkan smoke test"))
        .unwrap_or_else(|| panic!("default mode did not skip:\n{stdout}"));
    println!("default mode: {skipped}");
    let required = run("1");
    assert!(
        !required.status.success(),
        "required mode passed without drivers:\n{}",
        String::from_utf8_lossy(&required.stdout)
    );
}

fn run_vulkan(mode: Mode) -> Result<(), String> {
    let lib = unsafe { VulkanLibrary::load() }.map_err(|e| e.to_string())?;
    let e = &lib.entry;
    let loader_version = instance_version(e);
    println!(
        "loader: instance version {} (bindings generated from {})",
        version(loader_version),
        version(VK_HEADER_VERSION_COMPLETE)
    );
    if loader_version < VK_API_VERSION_1_4 {
        return Err(format!(
            "the Vulkan loader is {}, older than 1.4",
            version(loader_version)
        ));
    }

    let mut n = 0;
    check(
        unsafe { e.vkEnumerateInstanceLayerProperties.unwrap()(&mut n, ptr::null_mut()) },
        "layer count",
    );
    let mut layers = vec![VkLayerProperties::default(); n as usize];
    check(
        unsafe { e.vkEnumerateInstanceLayerProperties.unwrap()(&mut n, layers.as_mut_ptr()) },
        "layers",
    );
    let layer_names: Vec<String> = layers.iter().map(|l| cstr_array(&l.layerName)).collect();
    println!("instance layers available: {layer_names:?}");
    let validation = c"VK_LAYER_KHRONOS_validation";
    if !layer_names
        .iter()
        .any(|l| l == validation.to_str().unwrap())
    {
        return Err(
            "VK_LAYER_KHRONOS_validation is not installed (Arch: vulkan-validation-layers, \
             Debian: vulkan-validationlayers)"
                .into(),
        );
    }

    let mut n = 0;
    check(
        unsafe {
            e.vkEnumerateInstanceExtensionProperties.unwrap()(ptr::null(), &mut n, ptr::null_mut())
        },
        "instance extension count",
    );
    let mut exts = vec![VkExtensionProperties::default(); n as usize];
    check(
        unsafe {
            e.vkEnumerateInstanceExtensionProperties.unwrap()(
                ptr::null(),
                &mut n,
                exts.as_mut_ptr(),
            )
        },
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
        return Err("the loader does not report VK_EXT_debug_utils".into());
    }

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
    unsafe { vk_push_next(&mut create_info, &mut messenger_info) };
    let mut instance = VkInstance::null();
    instance_created(unsafe {
        e.vkCreateInstance.unwrap()(&create_info, ptr::null(), &mut instance)
    })?;
    let ifn = unsafe { lib.load_instance(instance) };
    let mut messenger = VkDebugUtilsMessengerEXT::null();
    check(
        unsafe {
            ifn.vkCreateDebugUtilsMessengerEXT.unwrap()(
                instance,
                &messenger_info,
                ptr::null(),
                &mut messenger,
            )
        },
        "vkCreateDebugUtilsMessengerEXT",
    );
    println!("instance: Vulkan 1.4 with VK_LAYER_KHRONOS_validation and VK_EXT_debug_utils");

    let mut n = 0;
    check(
        unsafe { ifn.vkEnumeratePhysicalDevices.unwrap()(instance, &mut n, ptr::null_mut()) },
        "device count",
    );
    let mut pds = vec![VkPhysicalDevice::null(); n as usize];
    check(
        unsafe { ifn.vkEnumeratePhysicalDevices.unwrap()(instance, &mut n, pds.as_mut_ptr()) },
        "devices",
    );
    let destroy_instance = || {
        unsafe { ifn.vkDestroyDebugUtilsMessengerEXT.unwrap()(instance, messenger, ptr::null()) };
        unsafe { ifn.vkDestroyInstance.unwrap()(instance, ptr::null()) };
    };
    if pds.is_empty() {
        destroy_instance();
        return Err("the loader reports no physical device".into());
    }

    let reference = mode == Mode::RadvReference;
    let mut radv_devices = 0;
    let mut chosen: Option<(VkPhysicalDevice, bool, u32)> = None;
    for (i, &pd) in pds.iter().enumerate() {
        let mut n = 0;
        check(
            unsafe {
                ifn.vkEnumerateDeviceExtensionProperties.unwrap()(
                    pd,
                    ptr::null(),
                    &mut n,
                    ptr::null_mut(),
                )
            },
            "device extension count",
        );
        let mut exts = vec![VkExtensionProperties::default(); n as usize];
        check(
            unsafe {
                ifn.vkEnumerateDeviceExtensionProperties.unwrap()(
                    pd,
                    ptr::null(),
                    &mut n,
                    exts.as_mut_ptr(),
                )
            },
            "device extensions",
        );
        let dev_ext: Vec<String> = exts.iter().map(|x| cstr_array(&x.extensionName)).collect();
        let has = |name: &CStr| dev_ext.iter().any(|e| e == name.to_str().unwrap());

        let mut driver = VkPhysicalDeviceDriverProperties::default();
        let mut drm = VkPhysicalDeviceDrmPropertiesEXT::default();
        let mut props = VkPhysicalDeviceProperties2::default();
        unsafe { vk_push_next(&mut props, &mut driver) };
        if has(VK_EXT_PHYSICAL_DEVICE_DRM_EXTENSION_NAME) {
            unsafe { vk_push_next(&mut props, &mut drm) };
        }
        unsafe { ifn.vkGetPhysicalDeviceProperties2.unwrap()(pd, &mut props) };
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

    let (pd, _, device_api) = chosen.unwrap();
    if device_api < VK_API_VERSION_1_3 {
        destroy_instance();
        return Err(format!(
            "the chosen device reports Vulkan {}, older than 1.3",
            version(device_api)
        ));
    }
    let mut f12 = VkPhysicalDeviceVulkan12Features::default();
    let mut f13 = VkPhysicalDeviceVulkan13Features::default();
    let mut f14 = VkPhysicalDeviceVulkan14Features::default();
    let mut features = VkPhysicalDeviceFeatures2::default();
    unsafe { vk_push_next(&mut features, &mut f12) };
    unsafe { vk_push_next(&mut features, &mut f13) };
    if device_api >= VK_API_VERSION_1_4 {
        unsafe { vk_push_next(&mut features, &mut f14) };
    }
    unsafe { ifn.vkGetPhysicalDeviceFeatures2.unwrap()(pd, &mut features) };
    println!(
        "chosen device features: timelineSemaphore={} dynamicRendering={} synchronization2={} maintenance5={} pushDescriptor={}",
        f12.timelineSemaphore,
        f13.dynamicRendering,
        f13.synchronization2,
        f14.maintenance5,
        f14.pushDescriptor
    );

    let mut nq = 0;
    unsafe { ifn.vkGetPhysicalDeviceQueueFamilyProperties.unwrap()(pd, &mut nq, ptr::null_mut()) };
    let mut qf = vec![VkQueueFamilyProperties::default(); nq as usize];
    unsafe { ifn.vkGetPhysicalDeviceQueueFamilyProperties.unwrap()(pd, &mut nq, qf.as_mut_ptr()) };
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
    unsafe { vk_push_next(&mut device_info, &mut enable13) };
    unsafe { vk_push_next(&mut device_info, &mut enable12) };
    let mut device = VkDevice::null();
    check(
        unsafe { ifn.vkCreateDevice.unwrap()(pd, &device_info, ptr::null(), &mut device) },
        "vkCreateDevice",
    );
    let dfn = unsafe { load_device(&ifn, device) }.expect("vkGetDeviceProcAddr");
    let mut queue = VkQueue::null();
    unsafe { dfn.vkGetDeviceQueue.unwrap()(device, family, 0, &mut queue) };
    assert!(!queue.is_null());

    let mut timeline = VkSemaphoreTypeCreateInfo {
        semaphoreType: VkSemaphoreType::TIMELINE,
        initialValue: 0,
        ..Default::default()
    };
    let mut sem_info = VkSemaphoreCreateInfo::default();
    unsafe { vk_push_next(&mut sem_info, &mut timeline) };
    let mut sem = VkSemaphore::null();
    check(
        unsafe { dfn.vkCreateSemaphore.unwrap()(device, &sem_info, ptr::null(), &mut sem) },
        "vkCreateSemaphore",
    );
    let signal = VkSemaphoreSignalInfo {
        semaphore: sem,
        value: 7,
        ..Default::default()
    };
    check(
        unsafe { dfn.vkSignalSemaphore.unwrap()(device, &signal) },
        "vkSignalSemaphore",
    );
    let mut value = 0u64;
    check(
        unsafe { dfn.vkGetSemaphoreCounterValue.unwrap()(device, sem, &mut value) },
        "vkGetSemaphoreCounterValue",
    );
    assert_eq!(value, 7);
    check(
        unsafe { dfn.vkDeviceWaitIdle.unwrap()(device) },
        "vkDeviceWaitIdle",
    );
    unsafe { dfn.vkDestroySemaphore.unwrap()(device, sem, ptr::null()) };
    unsafe { dfn.vkDestroyDevice.unwrap()(device, ptr::null()) };
    println!(
        "logical device: created, queue {queue:?}, timeline semaphore reached {value}, destroyed"
    );

    destroy_instance();
    let v = VALIDATION_MESSAGES.load(Ordering::SeqCst);
    println!(
        "validation messages: {v} (loader warnings: {}, info/verbose messages: {})",
        LOADER_WARNINGS.load(Ordering::SeqCst),
        OTHER_MESSAGES.load(Ordering::SeqCst)
    );
    assert_eq!(v, 0, "validation reported {v} messages");
    Ok(())
}
