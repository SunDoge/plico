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
fn reply_finishes_keeps_paragraphs_within_the_transcript_and_becomes_idle() {
    let mut test = chat();
    for _ in 0..160 {
        test.advance(Duration::from_millis(100));
    }
    let stream = &test.view().markdown_chat.stream;
    assert!(!stream.is_receiving());
    assert!(!stream.is_revealing());
    assert_eq!(stream.received(), gallery::markdown_chat::REPLY);
    let paragraph = &stream.document().blocks()[1].children[0];
    assert!(paragraph.spans.len() >= 3);
    let bounds = test.text_bounds(&paragraph.text).unwrap();
    let viewport = test.find("Reply").unwrap().bounds;
    assert!(bounds.x0 >= f64::from(viewport[0]) && bounds.x1 <= f64::from(viewport[2]));
    assert!(!test.frame_pending());
    let parsed_bytes = stream.document().parsed_bytes;
    test.advance(Duration::from_secs(1));
    assert_eq!(
        test.view().markdown_chat.stream.document().parsed_bytes,
        parsed_bytes
    );
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert_eq!(test.source.tree.last_created_nodes(), 0);
    assert!(!test.frame_pending());
}

#[test]
fn wheel_up_releases_follow_and_explicit_resume_returns_to_the_tail() {
    use plico_tree::widgets::ScrollWidget;

    fn transcript_offset(test: &TreeTester<RetainedGallery>) -> (f32, f32) {
        use plico_tree::{NodeId, Tree};

        fn find(tree: &Tree, root: NodeId, target: u64) -> Option<NodeId> {
            if root.raw() == target {
                return Some(root);
            }
            tree.mounted_children(root)
                .find_map(|child| find(tree, child, target))
        }

        let target = test.find("Reply").unwrap().id;
        let tree = &test.source.tree;
        let node = find(tree, tree.root(), target).unwrap();
        let scroll = tree
            .mounted_widget(node)
            .unwrap()
            .as_any()
            .downcast_ref::<ScrollWidget>()
            .unwrap();
        (scroll.offset(), scroll.max_scroll())
    }

    for delta in [-150., -0.5] {
        let mut test = chat();
        test.resize(900, 700);
        check(&mut test, "Reduce motion");
        test.click_button("Send remaining");
        assert!(test.settle_for(120, Duration::from_millis(16)));
        assert!(test.view().markdown_chat.follow);
        let (bottom, max) = transcript_offset(&test);
        assert!(bottom > 0. && (bottom - max).abs() < 0.1);

        let [left, top, right, bottom_edge] = test.find("Reply").unwrap().bounds;
        let event = UiEvent::Wheel(WheelEvent {
            position: Point {
                x: f64::from((left + right) * 0.5),
                y: f64::from((top + bottom_edge) * 0.5),
            },
            delta_x: 0.,
            delta_y: delta,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        });
        assert!(test.source.dispatch(&mut test.text, event).handled);
        test.frame();
        assert!(test.settle_for(120, Duration::from_millis(16)));
        assert!(!test.view().markdown_chat.follow);
        assert!(transcript_offset(&test).0 < bottom);
        check(&mut test, "Follow reply");
        let checkbox = test
            .semantics()
            .node_by_role(SemanticRole::CheckBox, "Follow reply", None)
            .unwrap()
            .clone();
        assert_eq!(checkbox.states.checked, Some(SemanticToggleState::On));
        assert!(test.view().markdown_chat.follow);
        let (offset, max) = transcript_offset(&test);
        assert!((offset - max).abs() < 0.1);
    }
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

#[test]
fn authored_link_preview_is_delayed_and_anchored_at_the_link() {
    let mut test = chat();
    test.resize(1120, 2400);
    check(&mut test, "Reduce motion");
    test.click_button("Send remaining");
    assert!(test.settle_for(120, Duration::from_millis(16)));

    let [left, top, right, bottom] = test
        .semantics()
        .node_by_role(SemanticRole::Link, "Check", None)
        .expect("laid-out inline link")
        .bounds;
    let link = plico::drawing::Rect::new(left.into(), top.into(), right.into(), bottom.into());
    let move_pointer = |test: &mut plico_tree::TreeTester<_>, position| {
        test.source.dispatch(
            &mut test.text,
            UiEvent::Pointer(plico_renderer::PointerEvent {
                phase: plico_renderer::PointerPhase::Move,
                position,
                button: None,
                buttons: 0,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        );
        test.frame();
    };
    let label = "CommonMark specification\nhttps://commonmark.org/";
    let bounds = |test: &plico_tree::TreeTester<_>| {
        test.semantics()
            .node_by_role(SemanticRole::Tooltip, label, None)
            .map(|node| node.bounds)
            .filter(|[left, top, right, bottom]| left < right && top < bottom)
    };

    move_pointer(
        &mut test,
        Point {
            x: link.center().x,
            y: link.center().y,
        },
    );
    test.advance(Duration::from_millis(599));
    assert!(bounds(&test).is_none());
    test.advance(Duration::from_millis(1));
    let [left, _, right, bottom] = bounds(&test).expect("preview over link");
    assert!((f64::from((left + right) / 2.) - link.center().x).abs() < 3.);
    assert!(f64::from(bottom) <= link.y0);
    move_pointer(
        &mut test,
        Point {
            x: link.x1 + 6.,
            y: link.center().y,
        },
    );
    assert!(bounds(&test).is_none());
}
