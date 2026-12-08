use std::time::Duration;

use plico::DisplayPreferences;
use plico_renderer::{FrameSource, PaintCommand, UiEvent, WindowMetrics};
use plico_tree::{TreeTester, prelude::*};

const FALLBACK: u32 = 0x754abc;
const SHADER: plico::ShaderAsset = plico::ShaderAsset::new(
    "fn plico_effect(uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(uv, 0., 1.); }",
);

#[derive(Default)]
struct Demo {
    preferences: DisplayPreferences,
    insets: Edges<f32>,
    applied_theme: Option<Theme>,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.preferences = ui.display_preferences();
        self.insets = ui.safe_area();
        self.applied_theme = Some(*ui.theme());

        row().size_full().show(ui, |ui| {
            box_()
                .width(40.)
                .height(28.)
                .material(LiquidGlass {
                    fallback: Color::Literal(FALLBACK),
                    ..LiquidGlass::default()
                })
                .show(ui);
            shader(&SHADER)
                .width(40.)
                .height(28.)
                .animated(true)
                .show(ui)
                .unwrap();
            spinner(ui, 24.);
        });
    }
}

fn is_opaque_fallback(tester: &TreeTester<Demo>) -> bool {
    let fallback =
        plico_tree::style::resolve_color(tester.source.tree.theme(), Color::Literal(FALLBACK));
    tester.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { brush: peniko::Brush::Solid(color), .. } if *color == fallback)
    })
}

fn shader_seconds(tester: &TreeTester<Demo>) -> f32 {
    tester
        .scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Shader { effect, .. } if !effect.reads_backdrop() => {
                Some(effect.uniform_words()[2])
            }
            _ => None,
        })
        .expect("shader should paint")
}

fn has_backdrop_material(tester: &TreeTester<Demo>) -> bool {
    tester.scene.flattened().commands.iter().any(
        |command| matches!(command, PaintCommand::Shader { effect, .. } if effect.reads_backdrop()),
    )
}

#[test]
fn window_metrics_reach_the_retained_view_and_update_cached_materials() {
    let mut tester = TreeTester::new(Demo::default());
    let theme = tester.view().applied_theme.unwrap();
    assert!(tester.frame_pending());
    assert!(!is_opaque_fallback(&tester));
    assert!(has_backdrop_material(&tester));
    tester.advance(Duration::from_secs(1));
    assert_eq!(shader_seconds(&tester), 1.);

    let insets = Edges::new(10., 20., 30., 40.);
    let metrics = WindowMetrics {
        reduced_motion: true,
        reduced_transparency: true,
        high_contrast: true,
        safe_area: insets,
        ..WindowMetrics::default()
    };
    let result = tester.source.handle_event(UiEvent::WindowMetrics(metrics));
    assert!(result.handled && result.request_redraw);

    tester.frame();
    assert_eq!(tester.view().preferences, metrics.display_preferences());
    assert_eq!(tester.view().insets, insets);
    assert_eq!(
        tester.view().applied_theme.unwrap(),
        theme.follow_preferences(metrics.display_preferences())
    );
    assert!(is_opaque_fallback(&tester));
    assert!(!has_backdrop_material(&tester));
    assert!(!tester.frame_pending());

    tester.advance(Duration::from_secs(3));
    assert_eq!(shader_seconds(&tester), 1.);
    let result = tester.source.handle_event(UiEvent::WindowMetrics(metrics));
    assert!(!result.request_redraw);

    let result = tester
        .source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics::default()));
    assert!(result.request_redraw);
    tester.frame();
    assert_eq!(tester.view().applied_theme, Some(theme));
    assert_eq!(tester.view().insets, Edges::all(0.));
    assert!(!is_opaque_fallback(&tester));
    assert!(has_backdrop_material(&tester));
    assert!(tester.frame_pending());
    tester.advance(Duration::from_secs(1));
    assert_eq!(shader_seconds(&tester), 2.);
}
