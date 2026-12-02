use plico::prelude::*;
use plico_runtime::{HostView, testing::Tester};

struct Controls(Theme);

impl HostView for Controls {
    fn theme(&self) -> Theme {
        self.0
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        button(cx).text("Themed");
        button_base(cx, "Custom")
            .focus_ring_color(Color::rgba(180, 90, 40, 128))
            .focus_ring_offset(-3.5)
            .children(|cx| {
                text(cx, "Custom");
            });
    }
}

#[test]
fn styled_and_bare_controls_resolve_theme_geometry_and_per_control_overrides() {
    for (width, expected) in [(3.5, 3.5), (0., 2.), (-2., 2.)] {
        let mut theme = Theme::default();
        theme.metrics.focus_ring_width = width;
        theme.metrics.focus_ring_offset = 2.5;
        theme.focus = 0x981027;
        let mut ui = Tester::new(Controls(theme), 320, 200).unwrap();
        for (offset, rgba) in [(2.5, [152, 16, 39, 255]), (-3.5, [180, 90, 40, 128])] {
            ui.key("Tab").unwrap();
            ui.settle().unwrap();
            let mut rings = ui
                .placed_nodes()
                .iter()
                .filter(|n| n.paint.outline_width > 0.);
            let ring = &rings.next().expect("focused control has a ring").paint;
            assert_eq!(ring.outline_width, expected);
            assert_eq!(ring.outline_offset, offset);
            let ink = ring.outline_color.unwrap().to_rgba8();
            assert_eq!([ink.r, ink.g, ink.b, ink.a], rgba);
            assert!(rings.next().is_none());
        }
    }
}
