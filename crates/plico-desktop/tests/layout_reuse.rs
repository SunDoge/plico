use plico::widgets::{column, text};
use plico::{Theme, UiContext};
use plico_desktop::{HostView, Source};
use plico_renderer::{FrameSource, TextContext};

struct Panel {
    theme: Theme,
    width: f32,
}
impl HostView for Panel {
    fn theme(&self) -> Theme {
        self.theme
    }
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(self.width)
            .height(40.)
            .background(plico::Color::Panel)
            .children(|cx| {
                text(cx, "Stable");
            });
    }
}
#[test]
fn color_theme_reuses_layout_but_size_and_viewport_still_update() {
    let mut source = Source::new(Panel {
        theme: Theme::default(),
        width: 100.,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    assert!(source.frame_diagnostics().backend.layout_style_builds > 0);
    source.update(|view| view.theme.panel ^= 0x222222);
    source.build_frame(&mut text, 400, 300);
    assert!(source.frame_diagnostics().backend.sync_visits > 0);
    assert_eq!(source.frame_diagnostics().backend.layout_style_builds, 0);
    assert_eq!(source.frame_diagnostics().backend.style_writes, 0);
    assert_eq!(source.frame_diagnostics().backend.layout_runs, 0);
    source.update(|view| view.width = 180.);
    source.build_frame(&mut text, 400, 300);
    assert_eq!(source.frame_diagnostics().backend.layout_style_builds, 1);
    assert_eq!(source.frame_diagnostics().backend.style_writes, 1);
    source.build_frame(&mut text, 600, 500);
    assert!(source.frame_diagnostics().backend.layout_style_builds >= 1);
    assert!(source.frame_diagnostics().backend.style_writes >= 1);
    assert_eq!(source.frame_diagnostics().backend.layout_runs, 1);
}

#[test]
fn rich_text_color_animation_repaints_without_remeasurement() {
    use plico::{Color, TextSpan};
    use plico_renderer::Scene;
    struct RichText {
        color: Color,
        weight: u16,
    }
    impl HostView for RichText {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            text(cx, "Animated highlight").spans(&[TextSpan {
                range: 0..8,
                weight: self.weight,
                italic: false,
                font_size_percent: None,
                strikethrough: false,
                color: Some(self.color),
            }]);
        }
    }
    let mut source = Source::new(RichText {
        color: Color::Literal(0xff0000),
        weight: 400,
    });
    let mut text = TextContext::new();
    let nodes = source.build_frame(&mut text, 400, 300);
    let rects: Vec<_> = nodes.iter().map(|n| n.rect).collect();
    let mut before = Scene::new();
    source.paint_scene(&mut before, &nodes, &mut text, (400, 300), 1.);
    source.update(|view| view.color = Color::Literal(0x0000ff));
    let nodes = source.build_frame(&mut text, 400, 300);
    assert_eq!(
        source
            .frame_diagnostics()
            .backend
            .text_measure_invalidations,
        0
    );
    assert_eq!(source.frame_diagnostics().backend.layout_runs, 0);
    assert_eq!(nodes.iter().map(|n| n.rect).collect::<Vec<_>>(), rects);
    let mut after = Scene::new();
    source.paint_scene(&mut after, &nodes, &mut text, (400, 300), 1.);
    assert_ne!(before, after, "color must still reach drawing commands");
    source.update(|view| view.weight = 700);
    source.build_frame(&mut text, 400, 300);
    assert!(
        source
            .frame_diagnostics()
            .backend
            .text_measure_invalidations
            > 0
    );
    assert_eq!(source.frame_diagnostics().backend.layout_runs, 1);
}
