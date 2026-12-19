use dispatch2::MainThreadBound;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_ui_kit::UIView;
use plico_wgpu::SurfaceHost;
use raw_window_handle::*;

pub struct Window(pub MainThreadBound<Retained<UIView>>);
impl Window {
    fn view(&self) -> &UIView {
        self.0
            .get(MainThreadMarker::new().expect("UIKit main thread"))
    }
}
impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let mtm = MainThreadMarker::new().ok_or(HandleError::Unavailable)?;
        let ptr = std::ptr::NonNull::from(&**self.0.get(mtm)).cast();
        // SAFETY: The view is retained for this borrow and only exposed on the main thread.
        unsafe { Ok(WindowHandle::borrow_raw(UiKitWindowHandle::new(ptr).into())) }
    }
}
impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::uikit())
    }
}
impl SurfaceHost for Window {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        let size = self.view().bounds().size;
        dpi::LogicalSize::new(size.width, size.height).to_physical(self.scale_factor())
    }
    fn scale_factor(&self) -> f64 {
        self.view().contentScaleFactor()
    }
    fn show(&self) {}
    fn pre_present_notify(&self) {}
}
