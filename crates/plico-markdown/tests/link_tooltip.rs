use plico::{VirtualClock, prelude::*};
use plico_markdown::{LinkHandlers, LinkPreviewContent, Stream};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerEvent, PointerPhase, SemanticRole,
    TextContext, UiEvent, layout::PlacedNode, scene::layout_node_paragraph,
};
use plico_runtime::{HostView, Source};
use std::time::Duration;

const FIRST_TITLE: &str = "First destination";
const SECOND_URL: &str = "https://second.example/";
const MARKDOWN: &str = concat!(
    "[First](https://first.example/ \"First destination\") and ",
    "[Second](https://second.example/) and [Top](#heading).\n\n",
    "<https://automatic.example/>\n\n# Heading\n",
);

struct Preview {
    stream: Stream,
    preview: Option<String>,
    shows: usize,
}

impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.shows += 1;
        let preview = |url: &str| (url == SECOND_URL).then(|| self.preview.clone()).flatten();
        self.stream.show_with_links(
            cx,
            LinkHandlers {
                preview: Some(&preview),
                ..LinkHandlers::default()
            },
        );
    }
}

fn setup(content: &str, preview: Option<&str>) -> (Source<Preview>, TextContext, VirtualClock) {
    let clock = VirtualClock::default();
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(content);
    stream.finish();
    let mut source = Source::with_clock(
        Preview {
            stream,
            preview: preview.map(str::to_owned),
            shows: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.build_frame(&mut text, 500, 300);
    (source, text, clock)
}

fn hover(source: &mut Source<Preview>, position: Point) {
    assert!(
        source
            .handle_event(UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Move,
                position,
                button: None,
                buttons: 0,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }))
            .request_redraw
    );
}

fn link_center(source: &Source<Preview>, name: &str) -> Point {
    let snapshot = source.semantic_snapshot().unwrap();
    let bounds = snapshot
        .node_by_role(SemanticRole::Link, name, None)
        .unwrap()
        .bounds;
    Point {
        x: f64::from(bounds[0] + bounds[2]) / 2.,
        y: f64::from(bounds[1] + bounds[3]) / 2.,
    }
}

fn tip<'a>(nodes: &'a [PlacedNode], label: &str) -> Option<&'a PlacedNode> {
    nodes
        .iter()
        .find(|node| node.paint.text.as_deref() == Some(label))
}

#[test]
fn hover_is_delayed_then_transfers_between_two_links_in_one_paragraph() {
    let (mut source, mut text, clock) = setup(MARKDOWN, None);
    let first_center = link_center(&source, "First");
    let mut scene = plico_renderer::Scene::new();
    let mut present_tip_count = |source: &mut Source<Preview>, text: &mut TextContext| {
        let (nodes, _, _) = source
            .render_frame(&mut scene, text, (500, 300), 1.)
            .unwrap();
        nodes - source.placed_nodes().len()
    };
    hover(&mut source, first_center);
    assert_eq!(present_tip_count(&mut source, &mut text), 0);
    let shows = source.view().shows;
    assert_eq!(source.wake_delay(), Some(Duration::from_millis(600)));
    clock.advance(Duration::from_millis(599)).unwrap();
    assert_eq!(present_tip_count(&mut source, &mut text), 0);
    clock.advance(Duration::from_millis(1)).unwrap();
    assert_eq!(present_tip_count(&mut source, &mut text), 1);
    assert_eq!(source.view().shows, shows);
    let first = source.build_frame(&mut text, 500, 300);
    assert!(tip(&first, FIRST_TITLE).is_some());

    let second_center = link_center(&source, "Second");
    hover(&mut source, second_center);
    let second = source.build_frame(&mut text, 500, 300);
    assert!(tip(&second, FIRST_TITLE).is_none());
    assert!(tip(&second, SECOND_URL).is_some());
    assert_eq!(source.wake_delay(), None);

    for name in ["Top", "https://automatic.example/"] {
        let center = link_center(&source, name);
        hover(&mut source, center);
        let nodes = source.build_frame(&mut text, 500, 300);
        assert!(tip(&nodes, SECOND_URL).is_none());
        assert!(tip(&nodes, "#heading").is_none());
        assert_eq!(nodes.len(), source.placed_nodes().len());
        assert_eq!(source.wake_delay(), None);
    }
}

#[test]
fn custom_preview_updates_without_losing_link_focus_or_accessible_description() {
    let (mut source, mut text, _) = setup(MARKDOWN, Some("App preview"));
    let key = |name| UiEvent::Key(KeyEvent::logical(KeyPhase::Down, name, Modifiers::empty()));
    source.handle_event(key("Tab"));
    assert!(tip(&source.build_frame(&mut text, 500, 300), FIRST_TITLE).is_some());
    source.handle_event(key("Tab"));
    let nodes = source.build_frame(&mut text, 500, 300);
    assert!(tip(&nodes, "App preview").is_some());
    let snapshot = source.semantic_snapshot().unwrap();
    let second = snapshot
        .node_by_role(SemanticRole::Link, "Second", None)
        .unwrap();
    let id = second.id;
    assert_eq!(snapshot.focus, Some(id));
    assert_eq!(
        second.relations.as_ref().unwrap().description.as_deref(),
        Some(SECOND_URL)
    );

    source.update(|view| view.preview = Some("Updated preview".into()));
    let nodes = source.build_frame(&mut text, 500, 300);
    assert!(tip(&nodes, "App preview").is_none());
    assert!(tip(&nodes, "Updated preview").is_some());
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(id));
    assert!(source.handle_event(key("Escape")).handled);
    assert!(tip(&source.build_frame(&mut text, 500, 300), "Updated preview").is_none());
}

#[test]
fn wrapped_link_tooltip_uses_the_fragment_under_the_pointer() {
    let label = "A long link label that wraps across several lines in a narrow preview";
    let markdown = format!("[{label}](https://example.org/ \"Wrapped tooltip\")");
    let (mut source, mut text, clock) = setup(&markdown, None);
    source.build_frame(&mut text, 155, 300);
    let paragraph = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some(label))
        .unwrap();
    let origin = paragraph.content_origin;
    let fragments = layout_node_paragraph(&mut text, paragraph)
        .unwrap()
        .selection_rects(0..label.len());
    assert!(fragments.len() >= 3);
    let point = |fragment: [f32; 4]| Point {
        x: f64::from(origin[0] + (fragment[0] + fragment[2]) / 2.),
        y: f64::from(origin[1] + (fragment[1] + fragment[3]) / 2.),
    };
    hover(&mut source, point(fragments[0]));
    source.build_frame(&mut text, 155, 300);
    clock.advance(Duration::from_millis(600)).unwrap();
    let first = source.build_frame(&mut text, 155, 300);
    let first_rect = tip(&first, "Wrapped tooltip").unwrap().rect;
    hover(&mut source, point(fragments[1]));
    let next = source.build_frame(&mut text, 155, 300);
    let next_rect = tip(&next, "Wrapped tooltip").unwrap().rect;
    assert_ne!(next_rect, first_rect);
}

#[test]
fn component_preview_mounts_lazily_through_memos_and_passes_input_to_the_link() {
    use plico_renderer::{PointerButton, platform::EffectPayload};
    use std::cell::Cell;

    struct Components {
        stream: Stream,
        builds: Cell<usize>,
    }
    impl HostView for Components {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            let content = |destination: &str| -> Option<LinkPreviewContent<'_>> {
                if destination != SECOND_URL {
                    return None;
                }
                let count = &self.builds;
                Some(Box::new(move |cx, destination| {
                    count.set(count.get() + 1);
                    column(cx)
                        .gap(4)
                        .padding(12)
                        .background(Color::Panel)
                        .children(|cx| {
                            text(cx, "Component preview").weight(700);
                            text(cx, destination);
                        });
                }))
            };
            cx.memo((), |cx| {
                self.stream.show_with_links(
                    cx,
                    LinkHandlers {
                        preview_content: Some(&content),
                        ..LinkHandlers::default()
                    },
                );
            });
        }
    }

    let clock = VirtualClock::default();
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    stream.finish();
    let mut source = Source::with_clock(
        Components {
            stream,
            builds: Cell::new(0),
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    let mut render = |source: &mut Source<Components>| {
        source
            .render_frame(&mut scene, &mut text, (500, 300), 1.)
            .unwrap();
    };
    source.set_semantics_enabled(true);
    render(&mut source);
    let semantic = source.semantic_snapshot().unwrap();
    let [l, t, r, b] = semantic
        .node_by_role(SemanticRole::Link, "Second", None)
        .unwrap()
        .bounds;
    let anchor = Point {
        x: f64::from(l + r) * 0.5,
        y: f64::from(t + b) * 0.5,
    };
    let dispatch = |source: &mut Source<Components>, phase, button| {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: anchor,
            button,
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    };
    dispatch(&mut source, PointerPhase::Move, None);
    render(&mut source);
    clock.advance(Duration::from_millis(599)).unwrap();
    render(&mut source);
    assert_eq!(source.view().builds.get(), 0);
    clock.advance(Duration::from_millis(1)).unwrap();
    render(&mut source);
    assert!(
        source.has_anim(),
        "a preview request must schedule a declaration"
    );
    render(&mut source);
    assert_eq!(source.view().builds.get(), 1);
    let visible = tip(source.placed_nodes(), "Component preview").unwrap();
    assert_eq!(visible.world_opacity, 1.);
    assert!(source.visual_bounds(visible.node_id).unwrap()[1] > b);
    assert!(
        source
            .semantic_snapshot()
            .unwrap()
            .nodes
            .iter()
            .all(|node| { node.label.as_deref() != Some("Component preview") })
    );
    render(&mut source);
    assert_eq!(source.view().builds.get(), 1);
    assert!(!source.has_anim());

    dispatch(
        &mut source,
        PointerPhase::Down,
        Some(PointerButton::Primary),
    );
    dispatch(&mut source, PointerPhase::Up, Some(PointerButton::Primary));
    assert!(matches!(
        source.take_effect().unwrap().payload,
        EffectPayload::OpenUrl { url } if url == SECOND_URL
    ));
    render(&mut source);
    assert!(
        tip(source.placed_nodes(), "Component preview").is_none_or(|node| node.world_opacity == 0.)
    );
    render(&mut source);
    assert!(tip(source.placed_nodes(), "Component preview").is_none());
}

#[test]
fn declining_a_component_preview_preserves_the_keyboard_text_tip() {
    struct Fallback(Stream);
    impl HostView for Fallback {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            self.0.show_with_links(
                cx,
                LinkHandlers {
                    preview_content: Some(&|_| None),
                    ..LinkHandlers::default()
                },
            );
        }
    }
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    stream.finish();
    let mut source = Source::new(Fallback(stream));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 500, 300);
    source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::empty(),
    )));
    source.build_frame(&mut text, 500, 300);
    assert!(tip(&source.build_frame(&mut text, 500, 300), FIRST_TITLE).is_some());
    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "Escape",
                Modifiers::empty()
            )))
            .handled
    );
    assert!(tip(&source.build_frame(&mut text, 500, 300), FIRST_TITLE).is_none());
}
