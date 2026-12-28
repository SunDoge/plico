use super::*;
use gallery::component_preview::ComponentPreview;
use plico_renderer::{Point, UiEvent, WindowMetrics};
use std::time::Duration;

#[tyle::export]
pub fn preview_names() -> Vec<String> {
    ComponentPreview::slugs().map(str::to_owned).collect()
}

#[tyle::export]
pub fn mount_preview(slug: String) -> bool {
    reset();
    let Some(preview) = ComponentPreview::from_slug(&slug) else {
        return false;
    };
    UI.set(Some(TreeTester::new(Fixture::Preview(preview, false))));
    true
}

#[tyle::export]
pub fn visible(role: String, label: String) -> bool {
    with_ui(|ui| {
        let tree = ui.semantics();
        let role = SemanticRole::from_name(&role).expect("unknown role");
        tree.node_by_role(role, &label, None)
            .is_some_and(|n| positive(n.bounds))
    })
}

fn positive([x, y, right, bottom]: [f32; 4]) -> bool {
    x < right && y < bottom
}

#[tyle::export]
pub fn visible_labels() -> Vec<String> {
    with_ui(|ui| {
        ui.semantics()
            .exposed()
            .filter(|n| positive(n.bounds))
            .filter_map(|n| n.label.clone())
            .collect()
    })
}

#[tyle::export]
pub fn has_text(label: String) -> bool {
    with_ui(|ui| ui.has_text(&label))
}

#[tyle::export]
pub fn advance(ns: i64) {
    let delta = Duration::from_nanos(ns.try_into().expect("negative duration"));
    with_ui_mut(|ui| ui.advance(delta));
}

#[tyle::export]
pub fn settle() {
    with_ui_mut(|ui| {
        assert!(
            ui.settle_for(120, Duration::from_nanos(16_666_667)),
            "did not settle after 120 frames"
        )
    });
}

#[tyle::export]
pub fn frame_pending() -> bool {
    with_ui(|ui| ui.frame_pending())
}

#[tyle::export]
pub fn reduced_motion(enabled: bool) {
    with_ui_mut(|ui| {
        ui.send_event(UiEvent::WindowMetrics(
            WindowMetrics::default().with_reduced_motion(enabled),
        ));
    });
}

#[tyle::export]
pub fn scroll_at(x: f64, y: f64, dx: f64, dy: f64) {
    with_ui_mut(|ui| ui.dispatch_event(UiEvent::scroll_pixels(Point { x, y }, [dx, dy])));
}

#[tyle::export]
pub fn ime_preedit(text: String) {
    with_ui_mut(|ui| ui.dispatch_event(UiEvent::ime_preedit(text, None)));
}

#[tyle::export]
pub fn ime_commit(text: String) {
    with_ui_mut(|ui| ui.dispatch_event(UiEvent::ime_commit(text)));
}

#[derive(tyle::Tyle)]
pub struct TextBounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[tyle::export]
pub fn text_bounds(label: String) -> TextBounds {
    with_ui(|ui| {
        let rect = ui.text_bounds(&label).expect("missing placed text");
        TextBounds {
            left: rect.x0,
            top: rect.y0,
            right: rect.x1,
            bottom: rect.y1,
        }
    })
}

/// Keep a second tree alive to check that local appearance and state stay scoped.
#[tyle::export]
pub fn mount_peer_preview(slug: String) -> bool {
    let Some(preview) = ComponentPreview::from_slug(&slug) else {
        return false;
    };
    PEER.set(Some(TreeTester::new(Fixture::Preview(preview, false))));
    true
}

#[tyle::export]
pub fn swap_preview() {
    CLIPBOARD.with(|a| PEER_CLIPBOARD.with(|b| a.swap(b)));
    UI.with(|active| {
        PEER.with(|other| {
            assert!(active.borrow().is_some() && other.borrow().is_some());
            active.swap(other);
        })
    });
}

#[tyle::export]
pub fn large_text(enabled: bool) {
    update(|view| {
        let Fixture::Preview(_, large) = view else {
            panic!("mount preview first")
        };
        *large = enabled;
    });
}
