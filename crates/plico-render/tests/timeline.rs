use plico::{Color, Easing, SpringOptions, Theme};
use plico_render::{Extrapolate, Frame, Interpolation, interpolate, interpolate_color};
use plico_tree::{
    TreeTester, TreeView, Ui,
    widgets::{TextWidget, text},
};
use std::time::Duration;

#[test]
fn shift_keeps_negative_preroll_and_sequence_layers_keep_identity() {
    let frame = Frame::new(9, 10, 24.);
    let (shifted, visible) = frame.shift(-4, 0);
    assert!(visible);
    assert_eq!((shifted.index, shifted.count), (13, 14));
    let (before, visible) = frame.shift(12, 4);
    assert!(!visible);
    assert_eq!(before.seconds(), -0.125);
    assert_eq!(before.looped(4).index, 1);

    struct Sequence(i64);
    impl TreeView for Sequence {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let frame = Frame::new(self.0, 4, 30.);
            frame.sequence(ui, 1, 2, |ui, _| text("first").show(ui));
            frame.sequence(ui, 2, 0, |ui, _| text("second").show(ui));
            text("after").show(ui);
        }
    }

    let mut ui = TreeTester::new(Sequence(0));
    let after = ui
        .source
        .tree
        .find_widget::<TextWidget>(|w| w.content == "after");
    assert!(after.is_some());
    for index in 0..4 {
        ui.source.update(|sequence| sequence.0 = index);
        ui.frame();
        assert_eq!(
            ui.source
                .tree
                .find_widget::<TextWidget>(|w| w.content == "after"),
            after
        );
        assert_eq!(ui.has_text("first"), index == 1 || index == 2);
        assert_eq!(ui.has_text("second"), index >= 2);
        assert_eq!(
            ui.source.tree.last_created_nodes(),
            usize::from(index == 1 || index == 2)
        );
    }
}

#[test]
fn interpolation_accepts_custom_curves_and_resolves_srgb_and_alpha() {
    let power = 2.;
    let custom = Interpolation::default().with_easing(|t: f64| t.powf(power));
    assert_eq!(
        interpolate(15., &[0., 10., 20.], &[0., 100., 0.], custom),
        75.
    );
    let options = Interpolation {
        left: Extrapolate::Identity,
        right: Extrapolate::Extend,
        easing: Easing::EaseIn,
    };
    let theme = Theme::light();
    let colors = [Color::rgba(255, 0, 0, 24), Color::rgba(0, 0, 255, 224)];
    assert_eq!(
        interpolate_color(theme, -1., &[0., 2.], &colors, options),
        colors[0]
    );
    assert_eq!(
        interpolate_color(theme, 8., &[0., 2.], &colors, options),
        colors[1]
    );
    let midpoint = Frame::new(1, 3, 30.).interpolate_color(theme, &[0., 2.], &colors);
    assert_eq!(midpoint, Color::rgba(128, 0, 128, 124));
    assert_eq!(
        interpolate_color(
            theme,
            1.,
            &[0., 1.],
            &[Color::Accent, Color::Foreground],
            options
        ),
        theme.blend(Color::Foreground, Color::Foreground, 1.)
    );
    assert_eq!(
        Frame::new(30, 90, 60.).spring(SpringOptions::BOUNCY),
        SpringOptions::BOUNCY.progress(Duration::from_millis(500))
    );
    assert!((Frame::new(30, 90, 60.).spring_in(SpringOptions::BOUNCY, 30) - 1.).abs() < 0.002);
}
