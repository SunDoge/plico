use plico_markdown::{LinkHandlers, Stream, ViewOptions};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, SemanticAction, SemanticRole, TextContext, UiEvent,
    platform::EffectPayload,
};
use plico_tree::{Size, TreeTester, prelude::*};

const RELATIVE: &str = "../guide?mode=read#install";
const MAIL: &str = "mailto:hello@example.org?subject=Markdown";
const MARKDOWN: &str = concat!(
    "[Guide](../guide?mode=read#install) ",
    "[Mail](mailto:hello@example.org?subject=Markdown) ",
    "[Section](#install) [File](file:///tmp/example) ",
    "[Remote](//example.org/path) [Web](https://example.org/)\n\n",
    "| [Query](?filter=recent) |\n| --- |\n\n",
    "# Install\n",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Guide,
}

struct Preview {
    stream: Stream,
    router: Router<Page>,
    route: bool,
    intercept: bool,
    routed: Vec<String>,
    intercepted: Vec<String>,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let mut route = |destination: &str| {
            self.routed.push(destination.to_owned());
            if destination == RELATIVE {
                self.router.history.go(Page::Guide);
            }
        };
        let mut intercept = |destination: &str| self.intercepted.push(destination.to_owned());
        self.stream.show_with_options(
            ui,
            ViewOptions {
                links: LinkHandlers {
                    on_route: self.route.then_some(&mut route),
                    on_link: self.intercept.then_some(&mut intercept),
                    ..LinkHandlers::default()
                },
                ..ViewOptions::default()
            },
        );
    }
}

fn preview(route: bool, intercept: bool) -> (TreeSource<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    stream.finish();
    let mut source = TreeSource::new(Preview {
        stream,
        router: Router::new(Page::Home),
        route,
        intercept,
        routed: Vec::new(),
        intercepted: Vec::new(),
    });
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.prepare_layout(&mut text, 480, 320).unwrap();
    (source, text)
}

fn link(source: &mut TreeSource<Preview>, label: &str) -> Option<u64> {
    source
        .semantics()
        .node_by_role(SemanticRole::Link, label, None)
        .map(|node| node.id)
}

fn click(source: &mut TreeSource<Preview>, label: &str) {
    let target = link(source, label).unwrap_or_else(|| panic!("missing link {label}"));
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
}

#[test]
fn default_policy_opens_mail_and_only_exposes_supported_links() {
    let (mut source, mut text) = preview(false, false);
    for name in ["Guide", "Query", "File", "Remote"] {
        assert!(link(&mut source, name).is_none(), "{name}");
    }
    assert!(link(&mut source, "Section").is_some());
    click(&mut source, "Mail");
    source.prepare_layout(&mut text, 480, 320).unwrap();
    let request = source
        .take_effect()
        .expect("mail link should reach the host");
    assert_eq!(request.payload, EffectPayload::OpenUrl { url: MAIL.into() });
}

#[test]
fn routes_relative_destinations_including_table_links_without_host_effects() {
    let (mut source, mut text) = preview(true, false);
    assert!(link(&mut source, "File").is_none());
    assert!(link(&mut source, "Remote").is_none());
    for key in ["Tab", "Enter"] {
        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    key,
                    Modifiers::empty(),
                )))
                .handled
        );
    }
    source.prepare_layout(&mut text, 480, 320).unwrap();
    assert_eq!(source.view().router.history.current(), Page::Guide);
    click(&mut source, "Query");
    source.prepare_layout(&mut text, 480, 320).unwrap();
    assert_eq!(source.view().routed, [RELATIVE, "?filter=recent"]);
    assert!(source.take_effect().is_none());

    click(&mut source, "Web");
    source.prepare_layout(&mut text, 480, 320).unwrap();
    assert!(matches!(
        source.take_effect().unwrap().payload,
        EffectPayload::OpenUrl { url } if url == "https://example.org/"
    ));
}

#[test]
fn interceptor_receives_every_destination_in_order_and_overrides_defaults() {
    let (mut source, mut text) = preview(true, true);
    for name in ["File", "Remote", "Mail", "Section", "Guide"] {
        click(&mut source, name);
    }
    source.prepare_layout(&mut text, 480, 320).unwrap();
    assert_eq!(
        source.view().intercepted,
        [
            "file:///tmp/example",
            "//example.org/path",
            MAIL,
            "#install",
            RELATIVE
        ],
    );
    assert!(source.view().routed.is_empty());
    assert_eq!(source.view().router.history.current(), Page::Home);
    assert!(source.take_effect().is_none());

    click(&mut source, "File");
    source.update(|view| view.intercept = false);
    source.prepare_layout(&mut text, 480, 320).unwrap();
    assert!(source.view().routed.is_empty());
    assert!(source.take_effect().is_none());
}

#[test]
fn routed_preview_switches_pages_on_the_retained_host_path() {
    struct RoutedPreview {
        stream: Stream,
        router: Router<Page>,
    }
    impl TreeView for RoutedPreview {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let mut navigate = false;
            self.router.show(ui, |ui, page| match page {
                Page::Home => {
                    self.stream.show_with_options(
                        ui,
                        ViewOptions {
                            links: LinkHandlers {
                                on_route: Some(&mut |path| navigate |= path == RELATIVE),
                                ..LinkHandlers::default()
                            },
                            on_open_url: Some(&mut |_| panic!("external link was opened")),
                            ..ViewOptions::default()
                        },
                    );
                }
                Page::Guide => {
                    text("Guide page").show(ui);
                }
            });
            if navigate {
                self.router.history.go(Page::Guide);
            }
        }
    }

    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    stream.finish();
    let mut router = Router::new(Page::Home);
    router.history.transition = plico::RouterTransition::None;
    let mut ui = TreeTester::with_viewport(RoutedPreview { stream, router }, Size::new(480., 320.));
    let target = ui
        .semantics()
        .node_by_role(SemanticRole::Link, "Guide", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    ui.frame();
    assert!(ui.has_text("Guide page"));
    assert!(ui.source.take_effect().is_none());
}
