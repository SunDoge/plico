use android_activity::{AndroidApp, ndk::native_window::NativeWindow, ndk_sys};
use plico_wgpu::SurfaceHost;
use raw_window_handle::*;
use std::{
    cell::Cell,
    ffi::{c_long, c_void},
};

pub struct Surface(pub NativeWindow, pub AndroidApp);

impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: NativeWindow owns an acquired reference throughout this borrow.
        unsafe {
            Ok(WindowHandle::borrow_raw(
                AndroidNdkWindowHandle::new(self.0.ptr().cast()).into(),
            ))
        }
    }
}
impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::android())
    }
}
impl SurfaceHost for Surface {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        dpi::PhysicalSize::new(self.0.width().max(0) as u32, self.0.height().max(0) as u32)
    }
    fn scale_factor(&self) -> f64 {
        self.1.config().density().unwrap_or(160) as f64 / 160.
    }
    fn show(&self) {}
    fn pre_present_notify(&self) {}
}

// The native choreographer delivers callbacks on this Activity's looper.
// Never pass a borrowed host or a window through a pending callback.
thread_local! {
    // Android emulates TLS. Clippy flags the generated accessor despite the const initializer.
    #[allow(clippy::missing_const_for_thread_local)]
    static READY: Cell<bool> = const { Cell::new(false) };
}
unsafe extern "C" fn tick(_: c_long, _: *mut c_void) {
    READY.set(true);
}
pub fn take_tick() -> bool {
    READY.replace(false)
}
pub fn schedule() {
    // SAFETY: android_main runs on a prepared looper. Use the API 24 callback
    // for API 28 devices as well. The timestamp is deliberately ignored.
    unsafe {
        let clock = ndk_sys::AChoreographer_getInstance();
        if clock.is_null() {
            READY.set(true);
        } else {
            ndk_sys::AChoreographer_postFrameCallback(clock, Some(tick), std::ptr::null_mut());
        }
    }
}
