use super::super::*;
use block2::RcBlock;
use objc2_metal::{
    MTLCopyAllDevicesWithObserver, MTLDeviceNotificationName,
    MTLDeviceRemovalRequestedNotification, MTLDeviceWasRemovedNotification,
    MTLRemoveDeviceObserver,
};
use std::{ptr::NonNull, sync::Arc};

type Notice = dyn Fn(NonNull<ProtocolObject<dyn MTLDevice>>, NonNull<MTLDeviceNotificationName>);

fn notices() -> [&'static MTLDeviceNotificationName; 2] {
    unsafe {
        [
            MTLDeviceRemovalRequestedNotification,
            MTLDeviceWasRemovedNotification,
        ]
    }
}

fn callback(registry: u64, removed: Arc<AtomicBool>) -> RcBlock<Notice> {
    RcBlock::new(
        move |device: NonNull<ProtocolObject<dyn MTLDevice>>,
              name: NonNull<MTLDeviceNotificationName>| {
            let (id, notification) = unsafe { (device.as_ref().registryID(), name.as_ref()) };
            if id == registry
                && notices().contains(&notification)
                && !removed.swap(true, Ordering::AcqRel)
            {
                DispatchQueue::main().exec_async(|| {});
            }
        },
    )
}

pub(super) struct Removal {
    observer: Raw<dyn NSObjectProtocol>,
    removed: Arc<AtomicBool>,
}

impl Removal {
    pub(super) fn watch(gpu: &Gpu) -> Result<Self> {
        let mut observer = std::ptr::null_mut();
        let removed = Arc::new(AtomicBool::new(false));
        let id = gpu.info.registry_id;
        let handler = callback(id, removed.clone());
        let (devices, observer) = unsafe {
            let devices = MTLCopyAllDevicesWithObserver(
                NonNull::from(&mut observer),
                RcBlock::as_ptr(&handler),
            );
            (devices, Retained::from_raw(observer))
        };
        let observer = observer
            .ok_or_else(|| anyhow::anyhow!("Metal did not register the device observer"))?;
        if !(0..devices.count()).any(|i| devices.objectAtIndex(i).registryID() == id) {
            removed.store(true, Ordering::Release);
        }
        Ok(Self { observer, removed })
    }

    pub(super) fn lost(&self) -> bool {
        self.removed.load(Ordering::Acquire)
    }
}

impl Drop for Removal {
    fn drop(&mut self) {
        unsafe { MTLRemoveDeviceObserver(&self.observer) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removal_invalidates_only_the_attached_device() {
        let gpu = Gpu::new().unwrap();
        let active = Removal::watch(&gpu).unwrap();
        assert!(!active.lost());
        let id = gpu.info.registry_id;
        let device = NonNull::from(&*gpu.device);
        let [request, removal] = notices();
        let notify = callback(id, active.removed.clone());
        callback(id.wrapping_add(1), active.removed.clone()).call((device, NonNull::from(removal)));
        notify.call((device, NonNull::from(&*NSString::from_str("other"))));
        assert!(!active.lost());
        notify.call((device, NonNull::from(request)));
        assert!(active.lost());
        let replacement = Removal::watch(&gpu).unwrap();
        notify.call((device, NonNull::from(removal)));
        assert!(!replacement.lost());
    }
}
