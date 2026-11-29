use plico::{
    Align, Color, UiContext,
    chart::{Axes, Side, Span, Tick, anchor, plot, point, rect, rule_x, rule_y, select},
    drawing::{BezPath, Drawing},
    widgets::{button, text},
};
use plico_renderer::PaintCommand;
use plico_runtime::{HostView, testing::Tester};

fn tick(at: f32, label: &str) -> Tick {
    Tick {
        at,
        value: f64::from(at),
        label: label.to_owned(),
    }
}

struct Chart;

impl HostView for Chart {
    #[plico::component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let left = [
            tick(0.5, "Long y-axis label"),
            tick(1., "High"),
            tick(0., "Low"),
        ];
        let right = [tick(0.5, "Right")];
        let top = [tick(0.5, "Top")];
        let bottom = [tick(0.5, "Bottom"), tick(1.1, "Outside")];
        plot(
            cx,
            Axes {
                left: &left,
                right: &right,
                top: &top,
                bottom: &bottom,
            },
        )
        .height(200.)
        .gap(8.)
        .aria_label("Example chart")
        .configure(|layout| layout.width_percent(100.))
        .area_with_labels(
            |cx, side, tick| {
                if side == Side::Right {
                    text(cx, "Right custom").no_wrap().shrink(0.);
                } else {
                    text(cx, &tick.label).no_wrap().shrink(0.);
                }
            },
            |area| {
                area.aria_label("Plot area").children(|cx| {
                    rect(cx, Span { lo: 0.3, hi: 0.1 }, Span { lo: 0.2, hi: 0.7 })
                        .background(Color::Accent)
                        .aria_label("Bar")
                        .end();
                    point(cx, 0.5, 0.5, 10., 8.).aria_label("Dot").end();
                    rule_x(cx, 0.5, 2.).aria_label("Vertical rule").end();
                    rule_y(cx, 0.5, 2.).aria_label("Horizontal rule").end();
                    anchor(cx, 0.5, 0.5, Align::End, Align::End, |cx| {
                        text(cx, "Attached label").no_wrap().shrink(0.);
                    });
                })
            },
        );
    }
}

fn bounds(ui: &Tester<Chart>, name: &str) -> [f32; 4] {
    ui.find(name)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .bounds
}

fn near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= 1.5,
        "actual {actual}, expected {expected}"
    );
}

#[test]
fn axes_reserve_label_space_and_marks_follow_resized_plot() {
    let mut ui = Tester::new(Chart, 420, 300).unwrap();
    for viewport in [420, 650] {
        ui.resize(viewport, 300).unwrap();
        ui.settle().unwrap();
        let [left, top, right, bottom] = bounds(&ui, "Plot area");
        let width = right - left;
        let height = bottom - top;
        let mid_x = (left + right) * 0.5;
        let mid_y = (top + bottom) * 0.5;
        assert!(left > 100. && top > 10.);
        assert!(width > viewport as f32 - 250.);
        let left_label = bounds(&ui, "Long y-axis label");
        near(left_label[2], left - 8.);
        near((left_label[1] + left_label[3]) * 0.5, mid_y);
        near(bounds(&ui, "Right custom")[0], right + 8.);
        near(bounds(&ui, "Top")[3], top - 8.);
        let bottom_label = bounds(&ui, "Bottom");
        near(bottom_label[1], bottom + 8.);
        near((bottom_label[0] + bottom_label[2]) * 0.5, mid_x);
        assert!(ui.find("Outside").is_err());
        for (label, fraction) in [("Low", 1.), ("High", 0.)] {
            let tick = bounds(&ui, label);
            near((tick[1] + tick[3]) * 0.5, top + fraction * height);
        }

        let bar = bounds(&ui, "Bar");
        near(bar[0], left + 0.1 * width);
        near(bar[2] - bar[0], 0.2 * width);
        near(bar[1], top + 0.3 * height);
        near(bar[3] - bar[1], 0.5 * height);
        let dot = bounds(&ui, "Dot");
        near(dot[0], mid_x - 5.);
        near(dot[1], mid_y - 4.);
        let vertical = bounds(&ui, "Vertical rule");
        near(vertical[0], mid_x - 1.);
        near(vertical[1], top);
        near(vertical[3], bottom);
        let horizontal = bounds(&ui, "Horizontal rule");
        near(horizontal[1], mid_y - 1.);
        near(horizontal[0], left);
        near(horizontal[2], right);
        let attached = bounds(&ui, "Attached label");
        near(attached[2], mid_x);
        near(attached[3], mid_y);
    }
}

#[derive(Default)]
struct SelectableChart {
    index: Option<usize>,
    samples: Vec<f32>,
    changes: usize,
}

impl HostView for SelectableChart {
    #[plico::component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        button(cx).text("Before chart");
        let result = plot(cx, Axes::default())
            .height(100.)
            .configure(|layout| layout.width_percent(100.))
            .area(|area| {
                select(
                    area.aria_label("Selectable plot"),
                    &mut self.index,
                    &self.samples,
                    |i| format!("Sample {}", i + 1),
                    |cx, selected| {
                        if let Some(index) = selected {
                            rule_x(cx, self.samples[index], 1.)
                                .background(Color::Accent)
                                .aria_label("Selected rule")
                                .end();
                        }
                    },
                )
            });
        self.changes += usize::from(result.inner.changed);
        button(cx).text("After chart");
    }
}

#[test]
fn chart_selection_shares_pointer_and_keyboard_state_and_announces_keyboard_moves() {
    let mut ui = Tester::new(
        SelectableChart {
            samples: vec![0.2, 0.5, 0.8],
            ..Default::default()
        },
        400,
        240,
    )
    .unwrap();
    ui.set_accessibility_enabled(true);
    let chart = ui.find("Selectable plot").unwrap();
    let [left, top, right, bottom] = chart.bounds;
    let move_to = |ui: &mut Tester<SelectableChart>, x, y| {
        ui.move_pointer(
            f64::from(left + x * (right - left)),
            f64::from(top + y * (bottom - top)),
        )
        .unwrap();
        ui.settle().unwrap();
    };

    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.find("Before chart").unwrap().id)
    );
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(chart.id));
    move_to(&mut ui, 0.46, 0.5);
    assert_eq!(ui.view().index, Some(1));
    assert_eq!(ui.view().changes, 1);
    assert_eq!(
        ui.find("Selectable plot").unwrap().value.as_deref(),
        Some("Sample 2")
    );
    assert!(ui.take_accessibility_announcements().is_empty());
    assert!(ui.find("Selected rule").is_ok());

    ui.key("ArrowRight").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, Some(2));
    assert_eq!(ui.view().changes, 2);
    assert_eq!(ui.take_accessibility_announcements(), ["Sample 3"]);
    ui.key("End").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().changes, 2);
    assert!(ui.take_accessibility_announcements().is_empty());
    move_to(&mut ui, 0.46, 0.25);
    assert_eq!(ui.view().index, Some(2));
    ui.key("Home").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, Some(0));
    ui.key("ArrowLeft").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, Some(0));
    ui.key("Escape").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, None);
    assert!(ui.find("Selectable plot").unwrap().value.is_none());
    assert!(ui.find("Selected rule").is_err());
    ui.key("ArrowLeft").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, Some(2));

    move_to(&mut ui, 0.19, 0.25);
    assert_eq!(ui.view().index, Some(0));
    move_to(&mut ui, 0.19, 1.1);
    assert_eq!(ui.view().index, None);
    ui.key("ArrowRight").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, Some(0));
    ui.update_view(|view| view.samples.clear()).unwrap();
    ui.key("End").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().index, None);
    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.find("After chart").unwrap().id)
    );
}

struct DrawChart {
    width: Option<f64>,
}

impl HostView for DrawChart {
    #[plico::component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        cx.memo(self.width, |cx| {
            plot(cx, Axes::default())
                .height(100.)
                .configure(|layout| layout.width_percent(100.))
                .area(|area| {
                    area.children(|cx| {
                        if let Some(width) = self.width {
                            let mut path = BezPath::new();
                            path.move_to((0., 20.));
                            path.line_to((40., 30.));
                            path.line_to((60., 10.));
                            path.close_path();
                            let mut drawing = Drawing::default();
                            drawing.fill(path.clone(), Color::Accent);
                            drawing.stroke(path, Color::Border, width);
                            cx.draw(drawing);
                        }
                    })
                });
        });
    }
}

#[test]
fn chart_drawing_reaches_the_retained_scene_and_clears_when_omitted() {
    let mut ui = Tester::new(DrawChart { width: Some(2.) }, 400, 240).unwrap();
    let drawing = |ui: &Tester<DrawChart>| {
        ui.placed_nodes()
            .iter()
            .find_map(|node| node.paint.widget.clone())
    };
    let first = drawing(&ui).unwrap();
    assert!(matches!(
        first.commands.as_slice(),
        [PaintCommand::Fill { .. }, PaintCommand::Stroke { style, .. }] if style.width == 2.
    ));
    ui.frame().unwrap();
    assert!(first.shares_commands_with(&drawing(&ui).unwrap()));
    assert!(!ui.scene_snapshot().unwrap().commands.is_empty());

    ui.update_view(|view| view.width = Some(5.)).unwrap();
    assert!(matches!(
        drawing(&ui).unwrap().commands.as_slice(),
        [PaintCommand::Fill { .. }, PaintCommand::Stroke { style, .. }] if style.width == 5.
    ));
    ui.update_view(|view| view.width = None).unwrap();
    assert!(drawing(&ui).is_none());
}
