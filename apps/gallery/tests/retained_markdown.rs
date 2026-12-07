use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, SemanticAction, SemanticRole, SemanticToggleState,
    UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester};

fn chat() -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Markdown);
    TreeTester::with_viewport(view, Size::new(1120., 740.))
}

fn check(test: &mut TreeTester<RetainedGallery>, label: &str) {
    let target = test
        .semantics()
        .node_by_role(SemanticRole::CheckBox, label, None)
        .unwrap()
        .id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    test.frame();
}

#[test]
fn retained_reply_preserves_tasks_rich_paragraphs_and_replay() {
    let mut test = chat();
    test.click_button("Pause arrival");
    let received = test.view().markdown_chat.stream.received().len();
    test.advance(Duration::from_secs(1));
    assert_eq!(test.view().markdown_chat.stream.received().len(), received);
    test.click_button("Resume");
    test.advance(Duration::from_millis(400));
    assert!(test.view().markdown_chat.stream.received().len() > received);

    test.click_button("Send remaining");
    assert!(test.settle_for(120, Duration::from_millis(16)));
    assert!(test.has_text("Complete"));
    let doc = test.view().markdown_chat.stream.document();
    let paragraph = &doc.blocks()[1].children[0];
    assert!(paragraph.spans.len() >= 3);
    assert!(test.text_bounds(&paragraph.text).is_some());
    assert!(test.text_bounds("128").is_some());
    assert!(test.text_bounds("Note").is_some());

    check(&mut test, "Let new content arrive at a steady pace.");
    assert!(
        test.view()
            .markdown_chat
            .stream
            .received()
            .contains("- [x] Let new content")
    );
    test.click_button("Replay");
    assert!(test.view().markdown_chat.stream.is_receiving());
    assert!(
        !test
            .view()
            .markdown_chat
            .stream
            .received()
            .contains("- [x] Let new content")
    );
}

#[test]
fn wheel_up_releases_follow_and_explicit_resume_returns_to_the_tail() {
    let mut test = chat();
    test.click_button("Send remaining");
    assert!(test.settle_for(120, Duration::from_millis(16)));
    assert!(test.view().markdown_chat.follow);

    let [left, top, right, bottom] = test.find("Reply").unwrap().bounds;
    let event = UiEvent::Wheel(WheelEvent {
        position: Point {
            x: f64::from((left + right) * 0.5),
            y: f64::from((top + bottom) * 0.5),
        },
        delta_x: 0.,
        delta_y: -220.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    });
    assert!(test.source.dispatch(&mut test.text, event).handled);
    test.frame();
    assert!(!test.view().markdown_chat.follow);
    check(&mut test, "Follow reply");
    let checkbox = test
        .semantics()
        .node_by_role(SemanticRole::CheckBox, "Follow reply", None)
        .unwrap()
        .clone();
    assert_eq!(checkbox.states.checked, Some(SemanticToggleState::On));
    assert!(test.view().markdown_chat.follow);
}

#[test]
#[cfg(all(feature = "host", not(target_arch = "wasm32")))]
fn inline_anchor_and_email_activate_at_their_glyph_positions() {
    let mut test = chat();
    test.resize(1120, 2400);
    test.click_button("Send remaining");
    assert!(test.settle_for(120, Duration::from_millis(16)));

    let links = test.text_bounds("Go to the end · Email example").unwrap();
    test.click_point((links.x0 + 6.) as f32, links.center().y as f32);
    assert!(!test.view().markdown_chat.follow);
    assert!(test.source.take_effect().is_none());

    let links = test.text_bounds("Go to the end · Email example").unwrap();
    let y = links.center().y;
    let text_id = test.find("Go to the end · Email example").unwrap().id;
    let last_link_pixel = (0..links.width().ceil() as usize)
        .rev()
        .find(|x| {
            test.source
                .pointer_target(
                    Point {
                        x: links.x0 + *x as f64,
                        y,
                    },
                    plico_renderer::PointerButton::Primary,
                )
                .is_some_and(|(target, _)| target == text_id)
        })
        .expect("the email link should have a hit region");
    test.click_point((links.x0 + last_link_pixel as f64) as f32, y as f32);
    assert!(
        matches!(test.source.take_effect().map(|effect| effect.payload),
        Some(plico_desktop::EffectPayload::OpenUrl { url }) if url == "mailto:hello@example.org?subject=Markdown")
    );
}
