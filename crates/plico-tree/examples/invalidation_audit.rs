//! Count declaration and layout work for isolated changes without a GPU or wall-clock noise.
use plico_tree::{TreeTester, prelude::*};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
enum Case {
    RowColor,
    GridColor,
    RowRadius,
    RowWidth,
    Number,
    NumericText,
    Spinner,
    Arrival,
    ReducedArrival,
    CacheHit,
}

struct Probe {
    case: Case,
    changed: bool,
    declarations: usize,
}

impl TreeView for Probe {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        let color = if self.changed {
            Color::Accent
        } else {
            Color::Border
        };
        let body = |ui: &mut Ui<'_>| {
            text("Stable").show(ui);
        };
        match self.case {
            Case::RowColor => {
                row().size(100., 32.).background(color).show(ui, body);
            }
            Case::GridColor => {
                grid().size(100., 32.).background(color).show(ui, body);
            }
            Case::RowRadius => {
                row()
                    .size(100., 32.)
                    .background(Color::Border)
                    .radius(if self.changed { 8. } else { 4. })
                    .show(ui, body);
            }
            Case::RowWidth => {
                row()
                    .size(if self.changed { 120. } else { 100. }, 32.)
                    .show(ui, body);
            }
            Case::Number => animated_number(if self.changed { 13. } else { 12. }).show(ui),
            Case::NumericText => {
                numeric_text(if self.changed { "13" } else { "12" }, false).show(ui)
            }
            Case::Spinner => spinner(ui, 20.),
            Case::Arrival | Case::ReducedArrival | Case::CacheHit => {
                static IMAGE: plico::ImageAsset = plico::ImageAsset::new(
                    br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#,
                );
                let source = self.changed.then_some(NetImageSource {
                    asset: &IMAGE,
                    arrived_at: (!matches!(self.case, Case::CacheHit)).then_some(Duration::ZERO),
                });
                net_image(source, Default::default())
                    .size(32., 32.)
                    .show(ui);
            }
        }
    }
}

fn work(case: Case) -> (usize, usize) {
    let mut tester = TreeTester::new(Probe {
        case,
        changed: false,
        declarations: 0,
    });
    if matches!(case, Case::ReducedArrival) {
        tester
            .source
            .tree
            .set_display_preferences(plico::DisplayPreferences {
                reduce_motion: true,
                ..Default::default()
            });
        tester.frame();
    }
    tester.source.update(|view| view.changed = true);
    tester.frame();
    let layouts = tester.source.tree.last_layout_runs();
    let start = tester.view().declarations;
    let motion = matches!(case, Case::Number | Case::Arrival);
    if motion {
        assert!(tester.frame_pending(), "{case:?}");
    }
    for i in 0..100 {
        tester.advance(Duration::from_millis(10));
        if motion && i == 4 {
            assert!(tester.source.tree.last_paint_runs() > 0);
            assert_eq!(tester.source.tree.last_layout_runs(), 0);
        }
    }
    if motion {
        assert!(!tester.frame_pending());
    }
    (layouts, tester.view().declarations - start)
}

#[derive(Clone, Copy, Debug)]
enum List {
    Each,
    Table,
    Outline,
    OutlineTable,
}

struct Rows {
    list: List,
    items: Vec<usize>,
    table: plico::widgets::TableState,
    combined: plico::widgets::OutlineTableState<usize>,
    outline: OutlineState<usize>,
    calls: usize,
}

impl TreeView for Rows {
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        let count = self.items.len();
        let mut cell = |ui: &mut Ui, i: usize| {
            self.calls += 1;
            button(format!("Item {i}")).height(24.).show(ui);
        };
        match self.list {
            List::Table => data_table().height(180.).rows(
                ui,
                &mut self.table,
                &[plico::widgets::TableColumnSpec::new("Name")],
                count,
                plico::Key::from,
                |i| format!("Row {i}"),
                |ui, i, _| cell(ui, i),
            ),
            List::Each => {
                each(0..count).item_height(30.).height(180.).show(ui, cell);
            }
            List::OutlineTable => outline_table().height(180.).generation(1).rows(
                ui,
                &mut self.combined,
                &[plico::widgets::TableColumnSpec::new("Name")],
                &self.items,
                |_| None,
                |&i| plico::Key::from(i),
                |_| "Row",
                |ui, &i, _| cell(ui, i),
            ),
            List::Outline => outline().height(180.).generation(1).rows(
                ui,
                &mut self.outline,
                &self.items,
                |_| None,
                |&i| plico::Key::from(i),
                |_| "Row",
                |ui, &i| cell(ui, i),
            ),
        }
    }
}

fn scroll_probe(list: List, count: usize) -> bool {
    use plico_renderer::{FrameSource, Point, UiEvent, WheelDeltaMode};
    use plico_tree::widgets::ScrollAxis::Vertical;
    let view = Rows {
        list,
        items: (0..count).collect(),
        table: Default::default(),
        combined: Default::default(),
        outline: Default::default(),
        calls: 0,
    };
    let height = if matches!(list, List::Table | List::OutlineTable) {
        240.
    } else {
        180.
    };
    let mut tester = TreeTester::with_viewport(view, plico_tree::Size::new(320., height));
    let initial_calls = tester.view().calls;
    assert!(initial_calls < 32, "{list:?}: {initial_calls}");
    let (rect, _, _) = tester.scroll_viewports(Vertical)[0];
    let point = Point {
        x: rect.center().x,
        y: rect.center().y,
    };
    tester.source.prepare_for_event(&mut tester.text).unwrap();
    let event = UiEvent::scroll(point, [0., 100_000.], WheelDeltaMode::Pixel);
    assert!(tester.source.handle_event(event).handled);
    tester.frame();
    let (viewport, offset, limit) = tester.scroll_viewports(Vertical)[0];
    assert_eq!(offset, limit);
    let last = tester
        .find(&format!("Item {}", count - 1))
        .is_some_and(|node| {
            f64::from(node.bounds[1]) < viewport.y1 && f64::from(node.bounds[3]) > viewport.y0
        });
    println!("{list:?},{count},{initial_calls},{offset},{last}");
    last
}

fn main() {
    println!("list,rows,initial_cell_calls,bottom_offset,last_visible");
    for count in [40, 41, 1000] {
        for list in [List::Each, List::Table, List::Outline, List::OutlineTable] {
            scroll_probe(list, count);
        }
    }
    use Case::*;
    println!("case,change_layouts,subsequent_declarations");
    for case in [
        RowColor,
        GridColor,
        RowRadius,
        RowWidth,
        Number,
        NumericText,
        Spinner,
        Arrival,
        ReducedArrival,
        CacheHit,
    ] {
        let (layouts, declarations) = work(case);
        println!("{case:?},{layouts},{declarations}");
    }
}

#[test]
fn scroll_controls_reach_last_row() {
    for count in [40, 41, 1000] {
        for list in [List::Each, List::Table, List::Outline, List::OutlineTable] {
            assert!(scroll_probe(list, count));
        }
    }
}

#[test]
fn paint_only_controls_skip_declaration() {
    for case in [Case::RowColor, Case::GridColor, Case::RowRadius] {
        assert_eq!(work(case), (0, 0));
    }
    assert!(work(Case::RowWidth).0 > 0);
    for case in [
        Case::Spinner,
        Case::NumericText,
        Case::Number,
        Case::Arrival,
        Case::ReducedArrival,
        Case::CacheHit,
    ] {
        assert_eq!(work(case).1, 0, "{case:?}");
    }
}
