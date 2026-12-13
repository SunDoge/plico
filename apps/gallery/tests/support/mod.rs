//! Shared inputs and semantic lookups for Gallery integration tests.
#![allow(dead_code, reason = "each integration test uses different fixtures")]

#[path = "../../../../tests/support/pointer.rs"]
pub mod pointer_events;

#[path = "../../../../tests/support/semantic.rs"]
mod semantic;

#[cfg(all(feature = "host", not(target_arch = "wasm32")))]
pub mod gif;

#[allow(
    unused_imports,
    reason = "each integration test uses different fixtures"
)]
pub use semantic::{activate, node, set_value};

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{Modifiers, Point, PointerButton, PointerPhase, UiEvent};
use plico_tree::{Size, TreeTester, TreeView};

pub fn mount(page: Page, width: f32, height: f32) -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(page);
    TreeTester::with_viewport(view, Size::new(width, height))
}

pub fn dispatch_frame<V: TreeView>(ui: &mut TreeTester<V>, event: UiEvent) {
    ui.source.dispatch(&mut ui.text, event);
    ui.frame();
}

pub fn center([left, top, right, bottom]: [f32; 4]) -> Point {
    Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    }
}

pub fn primary_drag<V: TreeView>(ui: &mut TreeTester<V>, from: Point, to: Point) {
    for (phase, position) in [
        (PointerPhase::Down, from),
        (PointerPhase::Move, to),
        (PointerPhase::Up, to),
    ] {
        dispatch_frame(
            ui,
            pointer_events::event(
                phase,
                position,
                (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                u32::from(phase != PointerPhase::Up),
                Modifiers::empty(),
            ),
        );
    }
}
