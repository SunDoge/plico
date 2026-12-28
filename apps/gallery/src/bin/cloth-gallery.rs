use gallery::cloth::Deck;
use plico_desktop::{PreviewScenario, WindowOptions};
use plico_tree::prelude::*;
use snafu::{ResultExt, Snafu};
use std::path::PathBuf;

const BLACK: u32 = 0x000000;

#[derive(Default)]
struct ClothGallery {
    deck: Deck,
    customize: bool,
    muted_reflections: bool,
}

impl TreeView for ClothGallery {
    fn theme(&self) -> Theme {
        Theme {
            surface: BLACK,
            panel: 0x17171b,
            control: 0x27272c,
            foreground: 0xf5f5f7,
            muted: 0x9e9ea6,
            ..Theme::dark()
        }
    }

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let [width, height] = ui.viewport_size();
        let width_ratio = if width >= 600. { 0.34 } else { 0.60 };
        let card_width = (width * width_ratio).min((height - 250.) * 0.70 / 1.32).clamp(120., 380.);
        let band = card_width / 0.70 * 1.32;
        let button_size = if width >= 600. { 56. } else { 52. };
        let action_width = (width - 48.).min(if width >= 600. { 372. } else { 312. });
        let material = LiquidGlass {
            tint: Color::Literal(0x2a2932),
            tint_opacity: 0.7,
            rim: if self.muted_reflections { 0.32 } else { 1. },
            fallback: Color::Literal(0x29282e),
            ..LiquidGlass::reflection()
        };
        column().size_full().background(Color::Literal(BLACK)).center().gap(12.).show(ui, |ui| {
            self.deck.show(ui, width, band, card_width, BLACK);
            control_row(12.).size(action_width, button_size).show(ui, |ui| {
                if button_base("Customise").grow(1.).height(button_size).radius(button_size * 0.5)
                    .center().show_children(ui, |ui| {
                        let _ = glass_surface(ui, material, button_size * 0.5, 1.);
                        text("Customise").font_size(17.).weight(550).color(Color::Literal(0xffffff)).show(ui);
                    }).clicked()
                {
                    self.customize = !self.customize;
                }
                if button_base("Add sample photo").square(button_size).center().radius(button_size * 0.5)
                    .disabled(!self.deck.can_add()).show_children(ui, |ui| {
                        let _ = glass_surface(ui, material, button_size * 0.5, 1.);
                        text("+").font_size(25.).weight(450).color(Color::Literal(0xffffff)).show(ui);
                    }).clicked()
                {
                    self.deck.add();
                    ui.request_animation_frame();
                }
            });
            if self.customize {
                column().absolute((width - action_width) / 2., 24.).width(action_width).padding(16.).radius(18.)
                    .background(Color::Panel).border(1., Color::Border)
                    .child(switch("Soft reflections", &mut self.muted_reflections)).show(ui);
            }
        });
    }
}

#[derive(usage_rs::Cli)]
#[usage(bin = "cloth-gallery", about = "A swipeable cloth-photo gallery")]
struct Options {
    /// Read a deterministic preview scenario.
    #[usage(long)]
    scenario: Option<PathBuf>,
    /// Save a standalone gallery screenshot.
    #[usage(long)]
    capture: Option<PathBuf>,
    /// Record a scripted MP4 at the requested frame rate.
    #[usage(long)]
    record: Option<PathBuf>,
    #[usage(long, default = "60")]
    fps: u32,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("--capture and --record are mutually exclusive"))]
    ConflictingOutput,
    #[snafu(display("Could not open Cloth Gallery: {source}"))]
    Window { source: plico_desktop::DesktopError },
    #[snafu(display("Could not render Cloth Gallery: {source}"))]
    Render { source: plico_desktop::PreviewError },
    #[snafu(display("Could not save the screenshot: {source}"))]
    Capture { source: plico_desktop::CaptureError },
}

fn main() -> Result<(), Error> {
    let options = Options::parse();
    if options.capture.is_some() && options.record.is_some() {
        return Err(Error::ConflictingOutput);
    }
    let capture = options.capture.is_some();
    if let Some(output) = options.capture.or(options.record) {
        let scenario = if let Some(path) = options.scenario {
            PreviewScenario::<()>::load(path).context(RenderSnafu)?
        } else {
            PreviewScenario {
                viewport: plico_desktop::PreviewViewport {
                    width: 900,
                    height: 900,
                    scale: 1.,
                },
                ..Default::default()
            }
        };
        if capture {
            return scenario
                .render_tree(|()| ClothGallery::default())
                .context(RenderSnafu)?
                .write_png(output)
                .context(CaptureSnafu);
        }
        return scenario
            .record_tree_mp4(output, options.fps, |()| ClothGallery::default())
            .context(RenderSnafu);
    }
    plico_desktop::run_tree_with_services(
        ClothGallery::default(),
        WindowOptions::titled("Cloth Gallery", 900, 900).min_inner_size(340, 535),
        plico_desktop::DesktopServices::interactive(),
    )
    .context(WindowSnafu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_renderer::{
        FrameSource, PaintCommand, Point, PointerPhase, SemanticRole, UiEvent, WindowMetrics,
    };
    use plico_tree::TreeTester;
    use std::time::Duration;

    fn current_photo(tester: &TreeTester<ClothGallery>) -> Option<String> {
        tester.semantics().exposed().find_map(|node| {
            (node.role == SemanticRole::Button && node.states.selected == Some(true))
                .then(|| node.label.clone())
                .flatten()
        })
    }

    #[test]
    fn drag_changes_the_cloth_and_pages_across_the_wrapped_edge() {
        let mut tester = TreeTester::new(ClothGallery::default());
        let bounds = tester.expect("Swipe or drag the photos").bounds;
        let center = Point::center_of(bounds);
        assert_eq!(current_photo(&tester).as_deref(), Some("Photo 1"));

        let gesture = |phase, offset: f64| {
            UiEvent::mouse_drag(
                phase,
                Point::new(center.x + offset, center.y),
                Default::default(),
            )
        };
        tester.dispatch_without_frame(gesture(PointerPhase::Down, 0.));
        tester.advance(Duration::from_millis(32));
        tester.dispatch_without_frame(gesture(PointerPhase::Move, 170.));
        tester.advance(Duration::from_millis(16));
        assert!(tester.source.has_primary_pointer_capture());
        assert!(
            tester.scene.any_command(|command| {
                matches!(command, PaintCommand::Shader { effect, .. }
                if effect.uniform_words()[11] == 1.
                    && effect.uniform_words()[16..].iter().any(|v| *v != 0.))
            }),
            "the held cloth should deform"
        );
        // Hold before releasing to expire fling velocity and move one page.
        tester.advance(Duration::from_millis(120));
        tester.dispatch_without_frame(gesture(PointerPhase::Up, 170.));
        assert!(!tester.source.has_primary_pointer_capture());
        assert!(tester.settle_for(300, Duration::from_millis(16)));
        assert_eq!(current_photo(&tester).as_deref(), Some("Photo 4"));
    }

    #[test]
    fn controls_keep_their_state_and_reduce_motion_settles_immediately() {
        let mut tester = TreeTester::new(ClothGallery::default());
        tester.send_event(UiEvent::WindowMetrics(
            WindowMetrics::default().with_reduced_motion(true),
        ));
        let snapshot = tester.semantics();
        let button = snapshot
            .node_by_role(SemanticRole::Button, "Customise", None)
            .unwrap();
        let label = snapshot
            .node_by_role(SemanticRole::Label, "Customise", None)
            .unwrap();
        for axis in 0..2 {
            let button_center = (button.bounds[axis] + button.bounds[axis + 2]) * 0.5;
            let label_center = (label.bounds[axis] + label.bounds[axis + 2]) * 0.5;
            assert!((button_center - label_center).abs() <= 1.);
        }
        let glass_rims = |tester: &TreeTester<ClothGallery>| {
            tester.scene.collect_commands(|command| match command {
                PaintCommand::Shader { effect, .. } if effect.backdrop_gaussian().is_some() => {
                    Some(effect.uniform_words()[10])
                }
                _ => None,
            })
        };
        assert_eq!(glass_rims(&tester), [1., 1.]);
        tester.click("Customise");
        tester.click("Soft reflections");
        assert!(tester.view().muted_reflections);
        assert_eq!(glass_rims(&tester), [0.32, 0.32]);
        tester.click("Add sample photo");
        tester.click("Add sample photo");
        assert_eq!(current_photo(&tester).as_deref(), Some("Photo 6"));
        assert!(tester.expect("Add sample photo").disabled);
        assert!(!tester.frame_pending());
    }
}
