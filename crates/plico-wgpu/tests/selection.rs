#![cfg(all(feature = "system-text", target_os = "linux"))]
use crate::render_fixture::render_on_white;
#[path = "../../../tests/support/key.rs"]
mod key_events;
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;

use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerPhase, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};
use plico_wgpu::Renderer;
use std::time::Duration;

const PARAGRAPH: &str = "one two three\n中文与日本語 · e\u{301} · 👩‍💻";
const VIEWPORT: (u32, u32) = (400, 180);

struct Demo {
    shows: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().padding(20.).selectable(true).show(ui, |ui| {
            text(PARAGRAPH).font_size(20.).show(ui);
        });
    }
}

fn render_pixels(renderer: &mut Renderer, test: &mut TreeTester<Demo>, scale: f64) -> Vec<u8> {
    test.source
        .render_frame(&mut test.scene, &mut test.text, VIEWPORT, scale)
        .unwrap();
    let size = [
        (f64::from(VIEWPORT.0) * scale) as u32,
        (f64::from(VIEWPORT.1) * scale) as u32,
    ];
    render_on_white(renderer, &test.scene, size, true)
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn tree_word_selection_highlights_and_copies_at_fractional_dpi() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 2.] {
        let viewport = Size::new(VIEWPORT.0 as f32, VIEWPORT.1 as f32);
        let mut test = TreeTester::with_viewport(Demo { shows: 0 }, viewport);
        renderer.configure_text(&mut test.text, scale).unwrap();
        let before = render_pixels(&mut renderer, &mut test, scale);
        let fragments = test.text_fragments(PARAGRAPH, 4..7).unwrap();
        assert!(!fragments.is_empty());
        assert!(
            fragments
                .iter()
                .all(|rect| rect.width() > 0. && rect.height() > 0.)
        );
        let caret = test.text_caret(PARAGRAPH, 5).unwrap();
        let point = Point {
            x: caret.x0 + 0.1,
            y: caret.center().y,
        };
        let shows = test.view().shows;
        for _ in 0..2 {
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                test.source.handle_event(pointer_events::event(
                    phase,
                    point,
                    Some(PointerButton::Primary),
                    u32::from(phase == PointerPhase::Down),
                    Modifiers::empty(),
                ));
            }
            test.advance(Duration::from_millis(100));
        }
        assert_eq!(
            test.source.selected_text().as_deref(),
            Some("two"),
            "scale={scale}"
        );
        let after = render_pixels(&mut renderer, &mut test, scale);
        assert_ne!(before, after, "selection was not painted at scale={scale}");
        assert_eq!(test.view().shows, shows, "selection reran declarations");
        let response = test.source.handle_event(UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            "c",
            Modifiers::CONTROL,
        )));
        assert!(matches!(response.clipboard, Some(ClipboardRequest::Write(text)) if text == "two"));

        test.source
            .handle_event(key_events::press("Escape", Modifiers::empty()));
        let cleared = render_pixels(&mut renderer, &mut test, scale);
        assert!(
            before == cleared,
            "clearing selection left stale pixels at scale={scale}"
        );
        assert_eq!(test.view().shows, shows);
    }
}
