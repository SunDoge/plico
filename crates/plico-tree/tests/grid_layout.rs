use plico::{Direction, GridFlow, GridTemplate, Track, TrackSize, fr, minmax, px};
use plico_tree::{Size, TreeTester, prelude::*};

struct GridDemo(fn(&mut Ui<'_>, bool), bool);

impl TreeView for GridDemo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .align(Align::Start)
            .show(ui, |ui| (self.0)(ui, self.1));
    }
}

fn fixture(show: fn(&mut Ui<'_>, bool)) -> TreeTester<GridDemo> {
    TreeTester::with_viewport(GridDemo(show, false), Size::new(400., 300.))
}

fn cell(label: &'static str) -> impl Component<Response = ()> {
    component_view(move |ui| {
        column().height(30.).group(label).show(ui, |_| {});
    })
}

#[component]
fn abc_cells(ui: &mut Ui<'_>) {
    cell("A").show(ui);
    cell("B").show(ui);
    cell("C").show(ui);
}

#[component]
fn dense_cells(ui: &mut Ui<'_>) {
    column().column_span(2).group("Wide A").show(ui, |_| {});
    column().column_span(2).group("Wide B").show(ui, |_| {});
    cell("Fill hole").show(ui);
}

fn bounds(ui: &TreeTester<GridDemo>, label: &str) -> [f32; 4] {
    ui.find(label).unwrap().bounds
}

#[test]
fn individual_tracks_keep_the_auto_fallback_for_invalid_track_values() {
    let ui = fixture(|ui, _| {
        grid()
            .width_full()
            .grid_columns([
                Track::FitContent(plico::Length::Auto),
                minmax(TrackSize::Fr(1.), TrackSize::Fr(1.)),
            ])
            .show(ui, |ui| {
                column().width(80.).group("Fit").show(ui, |_| {});
                cell("Remainder").show(ui);
            });
    });
    assert_eq!(bounds(&ui, "Fit"), [0., 0., 80., 30.]);
    assert_eq!(bounds(&ui, "Remainder"), [80., 0., 400., 30.]);
}

#[test]
fn fractional_tracks_resize_without_remounting_spanned_cells() {
    let mut ui = fixture(|ui, expanded| {
        grid()
            .width_full()
            .column_gap(10.)
            .row_gap(8.)
            .grid_columns([Track::Px(if expanded { 120. } else { 80. }), fr(1.), fr(2.)])
            .show(ui, |ui| {
                abc_cells(ui);
                column()
                    .height(24.)
                    .column_span(2)
                    .group("Span")
                    .show(ui, |_| {});
            });
    });
    assert_eq!(bounds(&ui, "A"), [0., 0., 80., 30.]);
    assert_eq!(bounds(&ui, "B"), [90., 0., 190., 30.]);
    assert_eq!(bounds(&ui, "C"), [200., 0., 400., 30.]);
    assert_eq!(bounds(&ui, "Span"), [0., 38., 190., 62.]);
    let ids = ["A", "B", "C", "Span"].map(|label| ui.find(label).unwrap().id);
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.source.update(|view| view.1 = true);
    ui.frame();
    assert_eq!(bounds(&ui, "A")[2], 120.);
    assert_eq!(
        ["A", "B", "C", "Span"].map(|label| ui.find(label).unwrap().id),
        ids
    );
    ui.resize(700, 300);
    assert_eq!(bounds(&ui, "C")[2], 700.);
}

fn named_areas() -> GridTemplate {
    GridTemplate {
        columns: vec![Track::Px(80.), fr(1.)],
        rows: vec![Track::Px(40.), fr(1.)],
        areas: vec!["header header".into(), "side main".into()],
        ..Default::default()
    }
}

#[test]
fn named_areas_map_to_rectangular_regions() {
    let ui = fixture(|ui, _| {
        grid()
            .width(400.)
            .height(200.)
            .gap(10.)
            .grid_template(named_areas())
            .unwrap()
            .show(ui, |ui| {
                column()
                    .grid_area("header")
                    .group("Header")
                    .show(ui, |_| {});
                column().grid_area("side").group("Side").show(ui, |_| {});
                column().grid_area("main").group("Main").show(ui, |_| {});
            });
    });
    assert_eq!(bounds(&ui, "Header"), [0., 0., 400., 40.]);
    assert_eq!(bounds(&ui, "Side"), [0., 50., 80., 200.]);
    assert_eq!(bounds(&ui, "Main"), [90., 50., 400., 200.]);
}

#[test]
fn invalid_named_areas_are_rejected() {
    let template = named_areas();
    for areas in [["a b", "b a"], ["a b", "a"]] {
        assert!(
            grid()
                .grid_template(GridTemplate {
                    areas: areas.map(String::from).into(),
                    ..template.clone()
                })
                .is_none()
        );
    }
}

#[test]
fn column_flow_places_items_down_before_moving_across() {
    let ui = fixture(|ui, _| {
        grid()
            .width(200.)
            .height(100.)
            .grid_columns([fr(1.); 2])
            .grid_rows([Track::Px(40.); 2])
            .grid_flow(GridFlow::Column)
            .show(ui, |ui| {
                abc_cells(ui);
            });
    });
    assert_eq!(bounds(&ui, "B")[..2], [0., 40.]);
    assert_eq!(bounds(&ui, "C")[0], 100.);
}

#[test]
fn dense_flow_backfills_an_earlier_gap() {
    let ui = fixture(|ui, _| {
        grid()
            .width(300.)
            .grid_columns([fr(1.); 3])
            .grid_auto_rows([Track::Px(30.)])
            .row_gap(8.)
            .grid_flow(GridFlow::RowDense)
            .show(ui, dense_cells);
    });
    assert_eq!(bounds(&ui, "Wide B")[1], 38.);
    assert_eq!(bounds(&ui, "Fill hole")[..2], [200., 0.]);
}

#[test]
fn minmax_and_fit_content_respect_rtl_order() {
    let ui = fixture(|ui, _| {
        grid()
            .width(300.)
            .grid_columns([
                minmax(TrackSize::Px(100.), TrackSize::Fr(1.)),
                Track::FitContent(px(80.)),
            ])
            .direction(Direction::Rtl)
            .show(ui, |ui| {
                column().group("Right").show(ui, |ui| {
                    text("Right").show(ui);
                });
                column().group("Left").show(ui, |ui| {
                    text("Left").show(ui);
                });
            });
    });
    let right = bounds(&ui, "Right");
    let left = bounds(&ui, "Left");
    assert!(right[0] > left[0]);
    assert!(right[2] - right[0] >= 100.);
    assert!(left[2] - left[0] <= 80.);
}
