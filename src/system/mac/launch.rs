//! What macOS tells the app itself: that it is started, or opened again.

use objc2::{
    MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol},
};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::NSNotification;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "JustSpeakStart"]
    pub struct Start;

    // SAFETY: nothing to keep to.
    unsafe impl NSObjectProtocol for Start {}

    // SAFETY: the methods have the arguments the protocol gives.
    unsafe impl NSApplicationDelegate for Start {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            super::launched(self.mtm());
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn opened_again(&self, _: &NSApplication, _: bool) -> bool {
            super::opened_again(self.mtm());
            false
        }
    }
);

impl Start {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: the usual way to make an object.
        unsafe { msg_send![super(Self::alloc(mtm).set_ivars(())), init] }
    }
}
