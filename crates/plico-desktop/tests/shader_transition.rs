use plico::ShaderAsset;
use plico_renderer::{FrameSource, PaintCommand, Scene, TextContext};
use plico_tree::{NodeId, prelude::*};
use std::time::Duration;
static EFFECT: ShaderAsset = ShaderAsset::new(
    "fn plico_effect(_uv:vec2f)->vec4f {return vec4f(plico.values[0].x,0.,0.,1.);}",
);
struct Demo {
    target: f32,
    shows: usize,
    duration: u16,
    outset: [f32; 2],
    node: Option<NodeId>,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        self.node = Some(
            column()
                .align(Align::Start)
                .show(ui, |ui| {
                    let (node, _) = column().size(32., 32.).show_id(ui, |ui| {
                        shader(&EFFECT)
                            .size_full()
                            .values(&[self.target])
                            .transition_value(0, self.duration)
                            .paint_outset(self.outset[0], self.outset[1])
                            .show(ui)
                            .unwrap();
                    });
                    node
                })
                .inner,
        );
    }
}

fn sample(source: &mut TreeSource<Demo>, text: &mut TextContext) -> (f32, [f32; 2], [f64; 6]) {
    let mut scene = Scene::new();
    source.render_frame(&mut scene, text, (64, 64), 1.).unwrap();
    scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Shader { effect, transform } => Some((
                effect.values()[0],
                effect.logical_size(),
                transform.as_coeffs(),
            )),
            _ => None,
        })
        .unwrap()
}
fn setup() -> (TreeSource<Demo>, plico::VirtualClock, TextContext) {
    let clock = plico::VirtualClock::default();
    (
        TreeSource::with_clock(
            Demo {
                target: 0.,
                shows: 0,
                duration: 100,
                outset: [0.; 2],
                node: None,
            },
            clock.clone(),
        ),
        clock,
        TextContext::new(),
    )
}
#[test]
fn shader_values_interpolate_and_retarget_without_view_or_layout_work_then_idle() {
    let (mut source, clock, mut text) = setup();
    assert_eq!(sample(&mut source, &mut text).0, 0.);
    assert!(!source.has_anim());
    source.update(|view| view.target = 1.);
    assert_eq!(sample(&mut source, &mut text).0, 0.);
    let shows = source.view().shows;
    assert!(source.has_anim());
    clock.advance(Duration::from_millis(50)).unwrap();
    assert!((sample(&mut source, &mut text).0 - 0.5).abs() < 1e-6);
    assert_eq!(source.view().shows, shows);
    assert_eq!(source.tree.last_layout_runs(), 0);
    source.update(|view| view.target = 0.);
    assert!((sample(&mut source, &mut text).0 - 0.5).abs() < 1e-6);
    let shows = source.view().shows;
    clock.advance(Duration::from_millis(50)).unwrap();
    assert!((sample(&mut source, &mut text).0 - 0.25).abs() < 1e-6);
    clock.advance(Duration::from_millis(50)).unwrap();
    assert_eq!(sample(&mut source, &mut text).0, 0.);
    assert_eq!(source.view().shows, shows);
    assert_eq!(source.tree.last_layout_runs(), 0);
    assert!(!source.has_anim());
}
#[test]
fn reduced_motion_snaps_uniform_targets_and_zero_duration_is_immediate() {
    let (mut source, clock, mut text) = setup();
    sample(&mut source, &mut text);
    source.update(|view| view.target = 1.);
    sample(&mut source, &mut text);
    clock.advance(Duration::from_millis(20)).unwrap();
    sample(&mut source, &mut text);
    source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    assert_eq!(sample(&mut source, &mut text).0, 1.);
    assert!(!source.has_anim());
    source.tree.set_display_preferences(Default::default());
    source.update(|view| {
        view.duration = 0;
        view.target = 0.;
    });
    assert_eq!(sample(&mut source, &mut text).0, 0.);
    assert!(!source.has_anim());
}
#[test]
fn shader_paint_overflow_expands_only_the_canvas_not_the_layout() {
    let (mut source, _, mut text) = setup();
    sample(&mut source, &mut text);
    let node = source.view().node.unwrap();
    let before = source.tree.rect_of(node).unwrap();
    source.update(|view| view.outset = [1.1, 0.45]);
    let (_, size, transform) = sample(&mut source, &mut text);
    assert_eq!(size, [34.2, 32.9]);
    assert!((transform[4] + 1.1).abs() < 1e-6 && (transform[5] + 0.45).abs() < 1e-6);
    assert_eq!(source.tree.rect_of(node), Some(before));
    assert_eq!(source.tree.last_layout_runs(), 0);
}

#[test]
fn visible_shader_overflow_keeps_its_animation_scheduled() {
    struct Overflow;
    impl TreeView for Overflow {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                shader(&EFFECT)
                    .absolute(-12., 0.)
                    .size(8., 8.)
                    .paint_outset(6., 0.)
                    .animated(true)
                    .show(ui)
                    .unwrap();
            });
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(Overflow, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (64, 64), 1.)
        .unwrap();
    assert!(source.has_anim());
    clock.advance(Duration::from_millis(50)).unwrap();
    source
        .render_frame(&mut scene, &mut text, (64, 64), 1.)
        .unwrap();
    let time = scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Shader { effect, .. } => Some(effect.uniform_words()[2]),
            _ => None,
        });
    assert_eq!(time, Some(0.05));
}
