//! Behind-window vibrancy, following MyGO internal/darwin/window.go
//! SetVibrancy (492277acc, MIT). See third_party/README.md.
use std::sync::Arc;

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowOrderingMode,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

pub(super) struct Blur(Retained<NSVisualEffectView>);

impl Drop for Blur {
    fn drop(&mut self) {
        self.0.removeFromSuperview();
    }
}

pub(super) fn install(window: &Arc<dyn Window>) -> Option<Blur> {
    let mtm = MainThreadMarker::new()?;
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: winit owns the live NSView on this AppKit thread. We only
    // borrow it while installing its sibling in the same view hierarchy.
    let surface = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    // SAFETY: the surface is attached to winit's content view on this thread.
    let parent = unsafe { surface.superview() }?;
    let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), surface.frame());
    effect.setAutoresizingMask(surface.autoresizingMask());
    effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    effect.setMaterial(NSVisualEffectMaterial::Sidebar);
    effect.setState(NSVisualEffectState::FollowsWindowActiveState);
    // Order below all content, including any WebKit sibling. The parent
    // already clips both this view and the Metal surface to the window contour.
    parent.addSubview_positioned_relativeTo(&effect, NSWindowOrderingMode::Below, None);
    Some(Blur(effect))
}
