use super::super::*;
use aion_present::display::Ticket;
use objc2::AnyThread;
use objc2_quartz_core::{CAMetalDisplayLink, CAMetalDisplayLinkDelegate, CAMetalDisplayLinkUpdate};

#[derive(Default)]
struct Updates {
    armed: Cell<Option<Ticket>>,
    delivery: Cell<Option<(Ticket, Raw<dyn CAMetalDrawable>)>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AionMetalUpdates"]
    #[ivars = Updates]
    struct Receiver;

    unsafe impl NSObjectProtocol for Receiver {}

    unsafe impl CAMetalDisplayLinkDelegate for Receiver {
        #[unsafe(method(metalDisplayLink:needsUpdate:))]
        fn deliver(&self, link: &CAMetalDisplayLink, update: &CAMetalDisplayLinkUpdate) {
            let Some(ticket) = self.ivars().armed.take() else {
                link.setPaused(true);
                return;
            };
            self.ivars().delivery.set(Some((ticket, update.drawable())));
            DispatchQueue::main().exec_async(|| {});
        }
    }
);

pub(super) struct Link {
    link: Retained<CAMetalDisplayLink>,
    receiver: Retained<Receiver>,
}

impl Link {
    pub(super) fn start(screen: &Screen) -> Self {
        let mtm = screen.window.mtm();
        let this = Receiver::alloc(mtm).set_ivars(Updates::default());
        let receiver: Retained<Receiver> = unsafe { msg_send![super(this), init] };
        let link =
            CAMetalDisplayLink::initWithMetalLayer(CAMetalDisplayLink::alloc(), &screen.layer);
        link.setDelegate(Some(ProtocolObject::from_ref(&*receiver)));
        unsafe {
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSDefaultRunLoopMode);
        }
        Self { link, receiver }
    }

    pub(super) fn ready(&self) -> bool {
        self.receiver.ivars().armed.get().is_none()
    }

    pub(super) fn take(&self, ticket: Ticket) -> Option<Raw<dyn CAMetalDrawable>> {
        let updates = self.receiver.ivars();
        if let Some((received, drawable)) = updates.delivery.take()
            && received == ticket
        {
            return Some(drawable);
        }
        updates.armed.set(Some(ticket));
        if self.link.isPaused() {
            self.link.setPaused(false);
        }
        None
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.link.invalidate();
        self.link.setDelegate(None);
    }
}
