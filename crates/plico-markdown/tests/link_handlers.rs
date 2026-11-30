use plico::{Router, prelude::*};
use plico_markdown::{LinkHandlers, Stream};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, SemanticAction, SemanticRole, TextContext, UiEvent,
    platform::EffectPayload,
};
use plico_runtime::{HostView, Source};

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

impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let mut route = |destination: &str| {
            self.routed.push(destination.to_owned());
            if destination == RELATIVE {
                self.router.go(Page::Guide);
            }
        };
        let mut intercept = |destination: &str| self.intercepted.push(destination.to_owned());
        self.stream.show_with_links(
            cx,
            LinkHandlers {
                on_route: self.route.then_some(&mut route),
                on_link: self.intercept.then_some(&mut intercept),
                ..LinkHandlers::default()
            },
        );
    }
}

fn preview(route: bool, intercept: bool) -> (Source<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    stream.finish();
    let mut source = Source::new(Preview {
        stream,
        router: Router::new(Page::Home),
        route,
        intercept,
        routed: Vec::new(),
        intercepted: Vec::new(),
    });
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.build_frame(&mut text, 480, 320);
    (source, text)
}

fn link(source: &Source<Preview>, label: &str) -> Option<u64> {
    source
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::Link, label, None)
        .map(|node| node.id)
}

fn click(source: &mut Source<Preview>, label: &str) {
    let target = link(source, label).unwrap_or_else(|| panic!("missing link {label}"));
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
}

#[test]
fn default_policy_opens_mail_and_only_exposes_supported_links() {
    let (mut source, _) = preview(false, false);
    for name in ["Guide", "Query", "File", "Remote"] {
        assert!(link(&source, name).is_none(), "{name}");
    }
    assert!(link(&source, "Section").is_some());
    click(&mut source, "Mail");
    let request = source
        .take_effect()
        .expect("mail link should reach the host");
    assert_eq!(request.payload, EffectPayload::OpenUrl { url: MAIL.into() });
}

#[test]
fn routes_relative_destinations_including_table_links_without_host_effects() {
    let (mut source, mut text) = preview(true, false);
    assert!(link(&source, "File").is_none());
    assert!(link(&source, "Remote").is_none());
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
    source.build_frame(&mut text, 480, 320);
    assert_eq!(source.view().router.current(), Page::Guide);
    click(&mut source, "Query");
    source.build_frame(&mut text, 480, 320);
    assert_eq!(source.view().routed, [RELATIVE, "?filter=recent"]);
    assert!(source.take_effect().is_none());

    click(&mut source, "Web");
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
    source.build_frame(&mut text, 480, 320);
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
    assert_eq!(source.view().router.current(), Page::Home);
    assert!(source.take_effect().is_none());

    click(&mut source, "File");
    source.update(|view| view.intercept = false);
    source.build_frame(&mut text, 480, 320);
    assert!(source.view().routed.is_empty());
    assert!(source.take_effect().is_none());
}

#[test]
fn routed_preview_switches_pages_on_the_retained_host_path() {
    struct RoutedPreview {
        stream: Stream,
        router: Router<Page>,
    }
    impl HostView for RoutedPreview {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            let view = self.router.view();
            view.show(cx, |cx, page| match page {
                Page::Home => self.stream.show_with_links(
                    cx,
                    LinkHandlers {
                        on_route: Some(&mut |path| {
                            if path == RELATIVE {
                                self.router.go(Page::Guide);
                            }
                        }),
                        ..LinkHandlers::default()
                    },
                ),
                Page::Guide => {
                    text(cx, "Guide page");
                }
            });
        }
    }

    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    stream.finish();
    let mut router = Router::new(Page::Home);
    router.transition = plico::RouterTransition::None;
    let mut source = Source::new(RoutedPreview { stream, router });
    let mut text = TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    source.set_semantics_enabled(true);
    source
        .render_frame(&mut scene, &mut text, (480, 320), 1.)
        .unwrap();
    let target = source
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::Link, "Guide", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    for _ in 0..2 {
        source
            .render_frame(&mut scene, &mut text, (480, 320), 1.)
            .unwrap();
    }
    assert!(
        source
            .placed_nodes()
            .iter()
            .any(|node| node.paint.text.as_deref() == Some("Guide page"))
    );
    assert!(source.take_effect().is_none());
}
