use plico::prelude::*;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Disclosure {
    open: bool,
}

impl HostView for Disclosure {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        collapsible(cx, "Details", &mut self.open, |cx| {
            column(cx).height(80.).shrink(0.).children(|cx| {
                button(cx).text("Inner action");
            });
        });
    }
}

fn placed_text<'a, V: HostView>(
    source: &'a plico_runtime::Source<V>,
    label: &str,
) -> Option<&'a plico_renderer::layout::PlacedNode> {
    source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some(label))
}

#[test]
fn collapsible_grows_clips_and_retires_content_on_the_injected_clock() {
    use plico::VirtualClock;
    use plico_renderer::{FrameSource, SemanticAction, SemanticRole, TextContext};
    use std::time::Duration;

    let clock = VirtualClock::default();
    let mut source = plico_runtime::Source::with_clock(Disclosure::default(), clock.clone());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 360, 240);
    let details = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Details", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target: details }));
    source.build_frame(&mut text, 360, 240);

    clock.advance(Duration::from_millis(100)).unwrap();
    source.build_frame(&mut text, 360, 240);
    let action = placed_text(&source, "Inner action").expect("opening content stays mounted");
    let [_, y0, _, y1] = action.clip.expect("animated panel clips its content");
    let height = y1 - y0;
    assert!(
        height > 0. && height < 88.,
        "midpoint panel height: {height}"
    );

    clock.advance(Duration::from_millis(150)).unwrap();
    source.build_frame(&mut text, 360, 240);
    let action = placed_text(&source, "Inner action").unwrap();
    assert!(
        action
            .clip
            .is_none_or(|[_, top, _, bottom]| bottom - top >= 88.)
    );

    let details = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Details", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target: details }));
    source.build_frame(&mut text, 360, 240);
    clock.advance(Duration::from_millis(100)).unwrap();
    source.build_frame(&mut text, 360, 240);
    assert!(placed_text(&source, "Inner action").is_some());
    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::Button, "Inner action", None)
            .is_none(),
        "closing content must not remain interactive"
    );

    clock.advance(Duration::from_millis(150)).unwrap();
    source.build_frame(&mut text, 360, 240);
    assert!(placed_text(&source, "Inner action").is_none());
    assert!(!source.has_anim());
}

#[test]
fn collapsible_reduced_motion_mounts_and_unmounts_without_retirement() {
    use plico_renderer::{
        FrameSource, SemanticAction, SemanticRole, TextContext, UiEvent, WindowMetrics,
    };

    let mut source = plico_runtime::Source::new(Disclosure::default());
    source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 360, 240);
    let click_details = |source: &mut plico_runtime::Source<Disclosure>| {
        let target = source
            .semantics()
            .node_by_role(SemanticRole::Button, "Details", None)
            .unwrap()
            .id;
        assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    };
    click_details(&mut source);
    source.build_frame(&mut text, 360, 240);
    assert!(placed_text(&source, "Inner action").is_some());
    assert!(!source.has_anim());

    click_details(&mut source);
    source.build_frame(&mut text, 360, 240);
    assert!(placed_text(&source, "Inner action").is_none());
    assert!(!source.has_anim());
}

#[derive(Default)]
struct DisclosureGroup {
    first: bool,
    last: bool,
}

impl HostView for DisclosureGroup {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        accordion_base(cx).children(|cx| {
            collapsible_base(
                cx,
                "First",
                &mut self.first,
                |button, progress| {
                    button
                        .children(|cx| {
                            text!(cx, "Open {progress:.2}");
                        })
                        .response
                },
                |cx| {
                    button(cx).text("Inner");
                },
            );
            let mut disabled = false;
            collapsible_base(
                cx,
                "Disabled",
                &mut disabled,
                |button, _| {
                    button
                        .disabled(true)
                        .children(|cx| {
                            text(cx, "Disabled");
                        })
                        .response
                },
                |_| {},
            );
            accordion_item(cx, "Last", &mut self.last, |cx| {
                text(cx, "Last panel");
            });
        });
    }
}

#[test]
fn accordion_keys_skip_content_and_disabled_headers_but_tab_enters_the_panel() {
    let mut ui = Tester::new(DisclosureGroup::default(), 360, 240).unwrap();
    let focused = |ui: &Tester<DisclosureGroup>, label| {
        assert_eq!(ui.snapshot().focus, Some(ui.find(label).unwrap().id));
    };
    ui.key("Tab").unwrap();
    focused(&ui, "First");
    ui.key("Enter").unwrap();
    ui.advance(std::time::Duration::from_millis(100)).unwrap();
    assert!(ui.view().first);
    ui.key("ArrowDown").unwrap();
    focused(&ui, "Last");
    ui.key("Space").unwrap();
    assert!(ui.view().first && ui.view().last);
    ui.key("Home").unwrap();
    focused(&ui, "First");
    ui.key("End").unwrap();
    focused(&ui, "Last");
    ui.key("ArrowUp").unwrap();
    focused(&ui, "First");
    ui.key("Tab").unwrap();
    focused(&ui, "Inner");
    ui.key("ArrowDown").unwrap();
    focused(&ui, "Inner");
}
