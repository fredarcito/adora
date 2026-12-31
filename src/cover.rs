//! Fills a monitor at once. The full screen of macOS grows from a corner and moves to
//! another desktop, which the church would see at the start of every projection.
use winit::{
    event_loop::ActiveEventLoop,
    monitor::MonitorHandle,
    window::{Fullscreen, Window},
};

/// Whether this monitor is covered without the full screen of the system. The monitor
/// where Adora is operated keeps the one of the system, which can always be left.
pub fn direct(el: &ActiveEventLoop, m: &MonitorHandle) -> bool {
    cfg!(target_os = "macos") && el.primary_monitor().is_some_and(|p| &p != m)
}
/// Fill the monitor. Returns whether it was done directly.
pub fn on(window: &Window, el: &ActiveEventLoop, m: MonitorHandle, covered: bool) -> bool {
    #[cfg(target_os = "macos")]
    if direct(el, &m) && window.fullscreen().is_none() {
        window.set_decorations(false);
        if mac::place(window, &m) {
            return true;
        }
    }
    let _ = el;
    off(window, covered);
    window.set_fullscreen(Some(Fullscreen::Borderless(Some(m))));
    false
}
/// Back to a normal window.
pub fn off(window: &Window, covered: bool) {
    window.set_fullscreen(None);
    if covered {
        #[cfg(target_os = "macos")]
        mac::release(window);
        window.set_decorations(true);
        let _ = window.request_inner_size(winit::dpi::LogicalSize::new(960, 540));
    }
}
#[cfg(target_os = "macos")]
mod mac {
    use objc2::{
        encode::{Encode, Encoding},
        msg_send,
        runtime::AnyObject,
    };
    use winit::{
        monitor::MonitorHandle,
        platform::macos::MonitorHandleExtMacOS,
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::Window,
    };
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Pair(f64, f64);
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect(Pair, Pair);
    const POINT: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    const SIZE: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    // SAFETY: same layout as CGRect on 64 bits.
    unsafe impl Encode for Rect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[POINT, SIZE]);
    }
    fn native(window: &Window) -> Option<*mut AnyObject> {
        let RawWindowHandle::AppKit(h) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        // SAFETY: the live NSView of this window, used on the main thread.
        let window: *mut AnyObject = unsafe { msg_send![view, window] };
        (!window.is_null()).then_some(window)
    }
    pub fn place(window: &Window, m: &MonitorHandle) -> bool {
        let (Some(w), Some(screen)) = (native(window), m.ns_screen()) else {
            return false;
        };
        let screen = screen as *mut AnyObject;
        // SAFETY: live objects, on the main thread, with the documented types.
        unsafe {
            let frame: Rect = msg_send![screen, frame];
            // No opening animation.
            let _: () = msg_send![w, setAnimationBehavior: 2isize];
            // On every desktop, still, and next to full screen programs.
            let _: () = msg_send![w, setCollectionBehavior: 273usize];
            // Above the menu bar and the Dock of that monitor.
            let _: () = msg_send![w, setLevel: 25isize];
            let _: () = msg_send![w, setMovable: false];
            // The shadow leaves a thin line around the picture.
            let _: () = msg_send![w, setHasShadow: false];
            let _: () = msg_send![w, setFrame: frame, display: true];
            // In sight, without taking the keyboard from Adora.
            let _: () = msg_send![w, orderFrontRegardless];
        }
        true
    }
    pub fn release(window: &Window) {
        if let Some(w) = native(window) {
            // SAFETY: as above.
            unsafe {
                let _: () = msg_send![w, setCollectionBehavior: 128usize];
                let _: () = msg_send![w, setLevel: 0isize];
                let _: () = msg_send![w, setMovable: true];
                let _: () = msg_send![w, setHasShadow: true];
            }
        }
    }
}
