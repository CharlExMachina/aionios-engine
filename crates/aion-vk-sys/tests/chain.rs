use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use aion_vk_sys::*;

fn addr<T>(r: &T) -> *const c_void {
    (r as *const T).cast()
}

#[test]
fn pushes_prepend_in_call_order() {
    let mut f12 = VkPhysicalDeviceVulkan12Features::default();
    let mut f13 = VkPhysicalDeviceVulkan13Features::default();
    let mut f14 = VkPhysicalDeviceVulkan14Features::default();
    let mut features = VkPhysicalDeviceFeatures2::default();
    unsafe {
        vk_push_next(&mut features, &mut f12);
        vk_push_next(&mut features, &mut f13);
        vk_push_next(&mut features, &mut f14);
    }
    assert_eq!(features.pNext.cast_const(), addr(&f14));
    assert_eq!(f14.pNext.cast_const(), addr(&f13));
    assert_eq!(f13.pNext.cast_const(), addr(&f12));
    assert!(f12.pNext.is_null());
    assert_eq!(features.sType, VkStructureType::PHYSICAL_DEVICE_FEATURES_2);
    assert_eq!(
        f12.sType,
        VkStructureType::PHYSICAL_DEVICE_VULKAN_1_2_FEATURES
    );
}

#[test]
fn input_chain_with_const_pnext() {
    let mut messenger = VkDebugUtilsMessengerCreateInfoEXT::default();
    let mut info = VkInstanceCreateInfo::default();
    unsafe { vk_push_next(&mut info, &mut messenger) };
    assert_eq!(info.pNext, addr(&messenger));
    assert!(messenger.pNext.is_null());
}

#[test]
fn prelinked_node_is_rejected_before_any_write() {
    let fence = VkSwapchainPresentFenceInfoKHR::default();
    let other = VkSwapchainPresentModeInfoKHR::default();
    let mut present = VkPresentInfoKHR {
        pNext: addr(&other),
        ..Default::default()
    };
    let mut id = VkPresentIdKHR {
        pNext: addr(&fence),
        ..Default::default()
    };
    let r = catch_unwind(AssertUnwindSafe(|| unsafe {
        vk_push_next(&mut present, &mut id)
    }));
    assert!(r.is_err(), "a node with a non-null pNext must be rejected");
    assert_eq!(present.pNext, addr(&other), "base was modified");
    assert_eq!(id.pNext, addr(&fence), "node was modified");
    assert!(fence.pNext.is_null(), "node's successor was modified");
}

#[test]
fn shared_tail_cannot_become_a_self_loop() {
    let mut fence = VkSwapchainPresentFenceInfoKHR::default();
    let fence_ptr: *const c_void = ptr::from_mut(&mut fence).cast_const().cast();
    let mut present = VkPresentInfoKHR {
        pNext: fence_ptr,
        ..Default::default()
    };
    let mut id = VkPresentIdKHR {
        pNext: fence_ptr,
        ..Default::default()
    };
    let r = catch_unwind(AssertUnwindSafe(|| unsafe {
        vk_push_next(&mut present, &mut id)
    }));
    assert!(r.is_err(), "a prelinked node must be rejected");
    let fence_next = unsafe { (*fence_ptr.cast::<VkSwapchainPresentFenceInfoKHR>()).pNext };
    assert!(fence_next.is_null(), "tail now points at itself");
    assert_eq!(present.pNext, fence_ptr);
    assert_eq!(id.pNext, fence_ptr);
}

#[test]
fn pushing_the_current_head_again_is_rejected() {
    let mut f12 = VkPhysicalDeviceVulkan12Features::default();
    let head: *mut c_void = ptr::from_mut(&mut f12).cast();
    let mut features = VkPhysicalDeviceFeatures2 {
        pNext: head,
        ..Default::default()
    };
    let r = catch_unwind(AssertUnwindSafe(|| unsafe {
        vk_push_next(&mut features, &mut f12)
    }));
    assert!(r.is_err(), "re-pushing the head must be rejected");
    assert_eq!(features.pNext, head);
    assert!(f12.pNext.is_null(), "head now points at itself");
}
