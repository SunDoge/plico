//! The surface keeps its HWND until wgpu releases its last host reference.
use super::*;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, Win32WindowHandle, WindowHandle,
    WindowsDisplayHandle,
};
use std::num::NonZeroIsize;

pub struct Surface {
    pub id: NonZeroIsize,
    pub show_mode: i32,
    pub thread: u32,
}
impl Surface {
    pub fn hwnd(&self) -> HWND {
        self.id.get() as HWND
    }
    pub fn size(&self) -> [u32; 2] {
        let mut r = RECT::default();
        // SAFETY: the surface owns this HWND and the output is writable.
        unsafe {
            GetClientRect(self.hwnd(), &mut r);
        }
        [r.right.max(1) as u32, r.bottom.max(1) as u32]
    }
    pub fn scale(&self) -> f64 {
        // SAFETY: GetDpiForWindow reads the live window.
        let dpi = unsafe { GetDpiForWindow(self.hwnd()) };
        if dpi == 0 { 1. } else { dpi as f64 / 96. }
    }
}
impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: Windows has no borrowed display resources.
        Ok(unsafe { DisplayHandle::borrow_raw(WindowsDisplayHandle::new().into()) })
    }
}
impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: WSI creation must run on the window thread.
        if unsafe { GetCurrentThreadId() } != self.thread {
            return Err(HandleError::Unavailable);
        }
        let mut raw = Win32WindowHandle::new(self.id);
        raw.hinstance =
            NonZeroIsize::new(unsafe { GetWindowLongPtrW(self.hwnd(), GWLP_HINSTANCE) });
        // SAFETY: Plico intercepts WM_CLOSE and owns destruction.
        Ok(unsafe { WindowHandle::borrow_raw(raw.into()) })
    }
}
impl plico_wgpu::SurfaceHost for Surface {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        self.size().into()
    }
    fn scale_factor(&self) -> f64 {
        self.scale()
    }
    fn show(&self) {
        // SAFETY: first successful presentation on the UI thread.
        unsafe {
            ShowWindow(self.hwnd(), self.show_mode);
        }
    }
    fn pre_present_notify(&self) {}
}
impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: DestroyWindow is thread-affine. A renderer worker can only
        // ask the creating thread to destroy the window.
        unsafe {
            if GetCurrentThreadId() == self.thread {
                DestroyWindow(self.hwnd());
            } else {
                PostMessageW(self.hwnd(), window::DESTROY, 0, 0);
            }
        }
    }
}
