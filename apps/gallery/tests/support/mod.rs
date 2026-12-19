//! Shared inputs and page setup for Gallery integration tests.

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{Modifiers, Point, PointerButton, PointerPhase, UiEvent};
use plico_tree::{Size, TreeTester, TreeView};

pub fn gallery_at(page: Page) -> RetainedGallery {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(page);
    view
}

pub fn mount(page: Page, width: f32, height: f32) -> TreeTester<RetainedGallery> {
    TreeTester::with_viewport(gallery_at(page), Size::new(width, height))
}

pub fn center([left, top, right, bottom]: [f32; 4]) -> Point {
    Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    }
}

#[allow(dead_code, reason = "only the page suite simulates a primary drag")]
pub fn primary_drag<V: TreeView>(ui: &mut TreeTester<V>, from: Point, to: Point) {
    for (phase, position) in [
        (PointerPhase::Down, from),
        (PointerPhase::Move, to),
        (PointerPhase::Up, to),
    ] {
        ui.dispatch_event(UiEvent::mouse(
            phase,
            position,
            (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            u32::from(phase != PointerPhase::Up),
            Modifiers::empty(),
        ));
    }
}
