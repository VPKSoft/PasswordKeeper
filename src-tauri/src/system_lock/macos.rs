/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

//! The signals of macOS.

use objc2::{define_class, msg_send, rc::Retained, sel, AnyThread, DefinedClass};
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceSessionDidResignActiveNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{
    ns_string, NSDistributedNotificationCenter, NSNotification, NSNotificationSuspensionBehavior,
    NSObject,
};

define_class!(
    // SAFETY: NSObject has no requirements for its subclasses
    #[unsafe(super(NSObject))]
    #[name = "PasswordKeeperSystemLock"]
    #[ivars = Box<dyn Fn() + Send + Sync>]
    struct Observer;

    impl Observer {
        #[unsafe(method(systemLocked:))]
        fn system_locked(&self, _: &NSNotification) {
            (self.ivars())();
        }
    }
);

impl Observer {
    fn new(on_lock: Box<dyn Fn() + Send + Sync>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(on_lock);
        // SAFETY: this is how NSObject is initialized
        unsafe { msg_send![super(this), init] }
    }
}

/// Calls the function each time the system is locked or goes to sleep.
pub fn listen(on_lock: impl Fn() + Send + Sync + 'static) {
    let observer = Observer::new(Box::new(on_lock));
    let action = sel!(systemLocked:);
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the observer has the method and is never freed
    unsafe {
        // Another user may take the screen without locking it
        for name in [
            NSWorkspaceWillSleepNotification,
            NSWorkspaceSessionDidResignActiveNotification,
        ] {
            workspace.addObserver_selector_name_object(&observer, action, Some(name), None);
        }
        // Apple hasn't documented this one, but there is no other. Without the last argument it would come only when
        // the user returns to the app
        NSDistributedNotificationCenter::defaultCenter()
            .addObserver_selector_name_object_suspensionBehavior(
                &observer,
                action,
                Some(ns_string!("com.apple.screenIsLocked")),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
    }
    // The centers don't keep it
    std::mem::forget(observer);
}
