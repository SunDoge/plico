use plico_markdown::{LinkHandlers, LinkPreviewContent, Stream, ViewOptions};
use plico_tree::testing::prelude::*;
use plico_tree::widgets::TextWidget;
use std::cell::Cell;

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
    decline_component: bool,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        let preview = |url: &str| (url == SECOND_URL).then(|| self.preview.clone()).flatten();
        let decline = |_: &str| -> Option<LinkPreviewContent<'_>> { None };
        self.stream.show_with_options(
            ui,
            ViewOptions {
                links: LinkHandlers {
                    preview: Some(&preview),
                    preview_content: self.decline_component.then_some(&decline),
                    ..LinkHandlers::default()
                },
                on_open_url: Some(&mut |_| {}),
                ..ViewOptions::default()
            },
        );
    }
}

fn setup(content: &str, preview: Option<&str>) -> TreeTester<Preview> {
    TreeTester::with_viewport(
        Preview {
            stream: crate::stream(content, true),
            preview: preview.map(str::to_owned),
            shows: 0,
            decline_component: false,
        },
        (500., 300.),
    )
}

fn pointer(phase: PointerPhase, position: Point) -> UiEvent {
    PointerButton::Primary.at(phase, position)
}

fn hover<V: TreeView>(ui: &mut TreeTester<V>, position: Point) {
    assert!(
        ui.handle_event(pointer(PointerPhase::Move, position))
            .request_redraw
    );
    ui.frame();
}

fn link_bounds<V: TreeView>(ui: &TreeTester<V>, name: &str) -> [f32; 4] {
    ui.node_bounds(SemanticRole::Link, name)
}

fn link_center<V: TreeView>(ui: &TreeTester<V>, name: &str) -> Point {
    let [left, top, right, bottom] = link_bounds(ui, name).map(f64::from);
    Point::new((left + right) * 0.5, (top + bottom) * 0.5)
}

fn tip<V: TreeView>(ui: &TreeTester<V>, label: &str) -> Option<[f32; 4]> {
    ui.semantics()
        .nodes
        .iter()
        .find(|node| {
            node.role == SemanticRole::Tooltip
                && node.label.as_deref() == Some(label)
                && node.bounds[2] > node.bounds[0]
        })
        .map(|node| node.bounds)
}

#[test]
fn hover_is_delayed_then_transfers_between_two_links_in_one_paragraph() {
    let mut ui = setup(MARKDOWN, None);
    let first = link_center(&ui, "First");
    hover(&mut ui, first);
    assert!(tip(&ui, FIRST_TITLE).is_none());
    let shows = ui.view().shows;
    assert!(ui.source.animation_deadline().is_some());
    ui.advance(Duration::from_millis(599));
    assert!(tip(&ui, FIRST_TITLE).is_none());
    ui.advance(Duration::from_millis(1));
    assert!(tip(&ui, FIRST_TITLE).is_some());
    assert_eq!(ui.view().shows, shows);

    let second = link_center(&ui, "Second");
    hover(&mut ui, second);
    assert!(tip(&ui, FIRST_TITLE).is_none());
    assert!(tip(&ui, SECOND_URL).is_some());
    assert!(ui.source.animation_deadline().is_none());

    for name in ["Top", "https://automatic.example/"] {
        let center = link_center(&ui, name);
        ui.send_event(pointer(PointerPhase::Move, center));
        assert!(tip(&ui, SECOND_URL).is_none());
        assert!(tip(&ui, "#heading").is_none());
        assert!(ui.source.animation_deadline().is_none());
    }
}

#[test]
fn custom_preview_updates_without_losing_link_focus_or_accessible_description() {
    let mut ui = setup(MARKDOWN, Some("App preview"));
    ui.press_key("Tab");
    assert!(tip(&ui, FIRST_TITLE).is_some());
    ui.press_key("Tab");
    assert!(tip(&ui, "App preview").is_some());
    let snapshot = ui.semantics();
    let second = snapshot.expect_node(SemanticRole::Link, "Second");
    let id = second.id;
    assert_eq!(snapshot.focus, Some(id));
    assert_eq!(
        second.relations.as_ref().unwrap().description.as_deref(),
        Some(SECOND_URL)
    );

    ui.update(|view| view.preview = Some("Updated preview".into()));
    assert!(tip(&ui, "App preview").is_none());
    assert!(tip(&ui, "Updated preview").is_some());
    ui.assert_focused(id);
    ui.press_key("Escape");
    assert!(tip(&ui, "Updated preview").is_none());
}

#[test]
fn wrapped_link_tooltip_uses_the_fragment_under_the_pointer() {
    let label = "A long link label that wraps across several lines in a narrow preview";
    let markdown = format!("[{label}](https://example.org/ \"Wrapped tooltip\")");
    let mut ui = setup(&markdown, None);
    ui.resize(155, 300);
    let fragments = ui.text_fragments(label, 0..label.len()).unwrap();
    assert!(fragments.len() >= 3);
    let point = |index: usize| {
        let center = fragments[index].center();
        Point::new(center.x, center.y)
    };
    hover(&mut ui, point(0));
    ui.advance(Duration::from_millis(600));
    let first = tip(&ui, "Wrapped tooltip").unwrap();
    hover(&mut ui, point(1));
    let next = tip(&ui, "Wrapped tooltip").unwrap();
    assert_ne!(first, next);
}

#[test]
fn component_preview_mounts_lazily_through_memos_and_passes_input_to_the_link() {
    struct Components {
        stream: Stream,
        builds: Cell<usize>,
        opened: Vec<String>,
    }

    impl TreeView for Components {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let content = |destination: &str| -> Option<LinkPreviewContent<'_>> {
                if destination != SECOND_URL {
                    return None;
                }
                let count = &self.builds;
                Some(Box::new(move |ui, destination| {
                    count.set(count.get() + 1);
                    column().gap(4.).padding(12.).background(Color::Panel).show(ui, |ui| {
                        text("Component preview").weight(700).show(ui);
                        text(destination).show(ui);
                    });
                }))
            };
            ui.memo((), |ui| {
                self.stream.show_with_options(
                    ui,
                    ViewOptions {
                        links: LinkHandlers {
                            preview_content: Some(&content),
                            ..LinkHandlers::default()
                        },
                        on_open_url: Some(&mut |url| self.opened.push(url)),
                        ..ViewOptions::default()
                    },
                );
            });
        }
    }

    let mut ui = TreeTester::with_viewport(
        Components {
            stream: crate::stream(MARKDOWN, true),
            builds: Cell::new(0),
            opened: Vec::new(),
        },
        (500., 300.),
    );
    let bottom = f64::from(link_bounds(&ui, "Second")[3]);
    let anchor = link_center(&ui, "Second");
    hover(&mut ui, anchor);
    ui.advance(Duration::from_millis(599));
    assert_eq!(ui.view().builds.get(), 0);
    ui.advance(Duration::from_millis(1));
    assert_eq!(ui.view().builds.get(), 1, "mount on the deadline frame");

    let find_preview = |ui: &TreeTester<Components>| {
        ui.source
            .tree
            .find_widget::<TextWidget>(|text| text.content == "Component preview")
            .and_then(|id| ui.source.tree.rect_of(id))
    };
    assert!(find_preview(&ui).unwrap().y0 > bottom);
    assert!(
        ui.semantics()
            .nodes
            .iter()
            .all(|node| node.label.as_deref() != Some("Component preview"))
    );
    ui.frame();
    assert_eq!(ui.view().builds.get(), 1);
    assert!(!ui.frame_pending());

    ui.handle_event(pointer(PointerPhase::Down, anchor));
    ui.handle_event(pointer(PointerPhase::Up, anchor));
    assert_eq!(ui.view().opened, [SECOND_URL]);
    ui.frame();
    assert!(find_preview(&ui).is_none());
}

#[test]
fn declining_a_component_preview_preserves_the_keyboard_text_tip() {
    let mut ui = setup(MARKDOWN, None);
    ui.update(|view| view.decline_component = true);
    ui.press_key("Tab");
    ui.frame();
    assert!(tip(&ui, FIRST_TITLE).is_some());
    ui.press_key("Escape");
    assert!(tip(&ui, FIRST_TITLE).is_none());
}
