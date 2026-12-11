use std::sync::{
    Weak as WindowWeak,
    atomic::{AtomicU32, Ordering},
};

use plico_renderer::platform::{EmbeddedViewKey, EmbeddedViewPlacement};
use winit::window::Window;

pub(super) fn next_key() -> Option<EmbeddedViewKey> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let slot = NEXT
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |slot| {
            slot.checked_add(1)
        })
        .ok()?;
    EmbeddedViewKey::from_parts(slot, 1)
}

pub(super) fn is_placed(placements: &[EmbeddedViewPlacement], key: EmbeddedViewKey) -> bool {
    placements.iter().any(|placement| placement.key == key)
}

pub(super) fn request_redraw(window: &WindowWeak<dyn Window>) {
    if let Some(window) = window.upgrade() {
        window.request_redraw();
    }
}
