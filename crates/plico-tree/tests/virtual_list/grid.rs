use plico_tree::testing::prelude::*;
use std::collections::BTreeMap;

struct Files {
    selected: Option<usize>,
    count: usize,
    width: f32,
    reversed: bool,
    declarations: usize,
    mounts: usize,
    cells: BTreeMap<usize, usize>,
}

impl TreeView for Files {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        self.cells.clear();
        let file = |i: usize| if self.reversed { self.count - 1 - i } else { i };
        row().size_full().show(ui, |ui| {
            virtual_grid_view(0..self.count, file, |i| format!("File {}", file(i))).width(self.width).height(648.)
                .cell_size(120., 132.).select(&mut self.selected).show(ui, |ui, index| {
                    let id = file(index);
                    ui.local(
                        || {
                            self.mounts += 1;
                            (id, self.mounts)
                        },
                        |slot, ui| {
                            assert_eq!(slot.0, id, "an old cell's state leaked into a new file");
                            self.cells.insert(id, slot.1);
                            text(format!("Tile {id}")).semantic_hidden().show(ui);
                        },
                    );
                });
        });
    }
}

fn files(count: usize) -> TreeTester<Files> {
    TreeTester::with_viewport(
        Files {
            selected: None,
            count,
            width: 1017.,
            reversed: false,
            declarations: 0,
            mounts: 0,
            cells: BTreeMap::new(),
        },
        (1400., 648.),
    )
}

fn scroll(t: &mut TreeTester<Files>, dy: f64) {
    super::wheel(t, dy);
    t.frame();
}

#[test]
fn selected_is_not_a_permanent_reveal() {
    let mut t = files(10_000);
    t.click("File 0");
    assert_eq!(t.view().selected, Some(0));
    scroll(&mut t, 560.);
    assert!(!t.view().cells.contains_key(&0));
    assert_eq!(t.expect("File 32").bounds[1], 0.);
    scroll(&mut t, 560.);
    assert_eq!(t.expect("File 64").bounds[1], 0.);
    assert_eq!(t.view().selected, Some(0));
    t.update(|v| v.selected = Some(9999));
    assert!(t.view().cells.contains_key(&9999));
    t.update(|v| v.selected = Some(0));
    assert_eq!(t.expect("File 0").bounds[1], 0.);
}

#[test]
fn resizing_keeps_overlapping_files_and_resolves_parent_width() {
    let mut t = files(100_000);
    assert_eq!(t.view().cells.len(), 72);
    assert_eq!(t.expect("File 8").bounds[1], 140.);
    let cells = t.view().cells.clone();
    let mounts = t.view().mounts;
    let declarations = t.view().declarations;
    t.update(|v| v.width = 1015.);
    assert_eq!(
        t.view().declarations,
        declarations + 1,
        "explicit width is available before layout"
    );
    assert_eq!(t.expect("File 7").bounds[1], 140.);
    assert_eq!(t.view().cells.len(), 63);
    assert_eq!(t.view().mounts, mounts);
    assert_eq!(t.source.tree.last_created_nodes(), 0);
    for (id, slot) in &t.view().cells {
        assert_eq!(Some(slot), cells.get(id));
    }
    t.update(|v| v.width = 1017.);
    assert_eq!(t.expect("File 7").bounds[1], 0.);
    assert_eq!(t.expect("File 8").bounds[1], 140.);
    scroll(&mut t, 1680.);
    assert_eq!(t.expect("File 96").bounds[1], 0.);
    let slot = t.view().cells[&96];
    for _ in 0..3 {
        t.update(|v| v.width = 1015.);
        assert_eq!(t.view().cells[&96], slot);
        assert_eq!(t.expect("File 91").bounds[1], 0.);
        t.update(|v| v.width = 1017.);
        assert_eq!(t.view().cells[&96], slot);
        assert_eq!(t.expect("File 96").bounds[1], 0.);
    }
}

#[test]
fn empty_shrink_and_reorder() {
    let mut t = files(0);
    assert!(t.view().cells.is_empty());
    t.update(|v| v.count = 19);
    let before = t.view().cells.clone();
    assert_eq!(before.len(), 19);
    t.update(|v| v.reversed = true);
    assert_eq!(t.view().cells, before);
    assert_eq!(t.expect("File 18").bounds[1], 0.);
    t.update(|v| v.count = 1000);
    scroll(&mut t, 560.);
    t.update(|v| v.count = 3);
    assert_eq!(t.view().cells.len(), 3);
    t.update(|v| v.count = 0);
    assert!(t.view().cells.is_empty());
}

#[test]
fn wheel_reuses_overscan_and_preserves_a_fractional_anchor() {
    let mut t = files(100_000);
    let before = t.view().declarations;
    scroll(&mut t, 190.25);
    assert_eq!(t.view().declarations, before);
    assert_eq!(t.source.tree.last_layout_runs(), 0);
    assert_eq!(t.expect("File 8").bounds[1], -50.25);
    let id = t.expect("File 8").id;
    t.update(|v| v.width = 1015.);
    assert_eq!(t.expect("File 8").id, id);
    assert_eq!(t.expect("File 8").bounds[1], -50.25);
    t.update(|v| v.width = 1017.);
    assert_eq!(t.expect("File 8").bounds[1], -50.25);
    let before = t.view().mounts;
    scroll(&mut t, 1400.);
    assert!(t.view().mounts - before <= 72);
    assert!(t.view().cells.len() <= 72);
    t.click("File 96");
    assert_eq!(t.view().selected, Some(96));
}

#[test]
fn an_explicit_selection_is_revealed_in_the_allocated_columns() {
    let mut t = TreeTester::render_with(
        (1400., 720.),
        (1017., Some(9999)),
        |(width, selection), ui| {
            row().size_full().show(ui, |ui| {
                column().width(*width).show(ui, |ui| {
                    virtual_grid_view(0..10_000, |i| i, |i| format!("File {i}"))
                        .cell_size(120., 132.)
                        .height(648.)
                        .select(selection)
                        .show(ui, |_, _| {});
                });
            });
        },
    );
    let bounds = t.expect("File 9999").bounds;
    assert!(bounds[1] >= 0. && bounds[3] <= 648., "{bounds:?}");
    t.update(|v| v.model.1 = Some(0));
    t.click("File 7");
    t.update(|v| v.model.0 = 1015.);
    assert_eq!(t.expect("File 0").bounds[1], 0.);
    assert_eq!(t.expect("File 7").bounds[1], 140.);
}

#[test]
fn active_rename_and_focus_follow_the_key_across_rows() {
    let mut t = TreeTester::render_with(
        (820., 300.),
        (String::from("Notes.txt"), false),
        |(name, reversed), ui| {
            let file = |i| if *reversed { 11 - i } else { i };
            virtual_grid_view(0..12, file, |i| format!("File {}", file(i)))
                .cell_size(195., 50.)
                .height(260.)
                .show(ui, |ui, i| {
                    if file(i) == 7 {
                        editable_text(name).show(ui);
                    }
                });
        },
    );
    t.focus(t.expect("Notes.txt").id);
    t.press_key("F2");
    let editor = t.node_id(SemanticRole::TextInput, "Edit text");
    t.type_text("Report");
    t.resize(615, 300);
    t.assert_focused(editor);
    assert_eq!(t.expect("File 7").bounds[1], 116.);
    t.update(|v| v.model.1 = true);
    t.assert_focused(editor);
    assert_eq!(t.expect("File 7").bounds[1], 58.);
    assert_eq!(t.view().model.0, "Notes.txt");
    t.press_key("Enter");
    assert_eq!(t.view().model.0, "Report.txt");
}

#[test]
fn physical_column_edges_follow_density_without_rounding_scroll() {
    let mut t = files(100);
    let size = t.viewport_size();
    for scale in [1., 1.25, 1.5, 2., 1.] {
        draw_frame(&mut t.source, &mut t.scene, &mut t.text, size, scale);
        for i in 0..8 {
            let [left, _, right, _] = t.expect(&format!("File {i}")).bounds;
            for x in [left, right] {
                let pixels = f64::from(x) * scale;
                assert!((pixels.round() - pixels).abs() < 0.001, "{x} at {scale}x");
            }
        }
    }
}

#[test]
fn right_to_left_grid_mirrors_position_and_horizontal_navigation() {
    let mut t = TreeTester::render_with((320., 240.), Some(0), |selected, ui| {
        ui.provide(Direction::Rtl, |ui| {
            virtual_grid_view(0..8, |i| i, |i| format!("File {i}"))
                .cell_size(96., 48.)
                .select(selected)
                .show(ui, |_, _| {});
        });
    });
    assert_eq!(t.expect("File 0").bounds[2], 320.);
    assert!(t.expect("File 0").bounds[0] > t.expect("File 1").bounds[0]);
    t.focus(t.node_id(SemanticRole::List, "Grid"));
    t.press_key("ArrowLeft");
    assert_eq!(t.view().model, Some(1));
    t.press_key("ArrowDown");
    assert_eq!(t.view().model, Some(4));
    t.press_key("ArrowRight");
    assert_eq!(t.view().model, Some(3));
}

#[test]
fn captured_drag_survives_reflow_and_uses_the_new_drop_bounds() {
    let mut t = TreeTester::render_with((820., 300.), None, |result, ui| {
        drag_drop_scope::<usize, _>(ui, |ui| {
            virtual_grid_view(0..12, |i| i, |i| format!("File {i}"))
                .cell_size(195., 50.)
                .height(260.)
                .show(ui, |ui, i| {
                    let (target, _) = column().size_full().show_id(ui, |ui| {
                        drag_source(i).size_full().show(ui, |_| {});
                    });
                    if let Some(source) = drop_target_for::<usize>(ui, target).dropped {
                        *result = Some((source, i));
                    }
                });
        });
    });
    let from = Point::center_of(t.expect("File 7").bounds);
    t.drag_phase(PointerPhase::Down, from);
    t.resize(615, 300);
    let to = Point::center_of(t.expect("File 4").bounds);
    t.drag_phase(PointerPhase::Move, to);
    t.drag_phase(PointerPhase::Up, to);
    assert_eq!(t.view().model, Some((7, 4)));
}

#[test]
fn resizing_tiles_preserves_the_fraction_of_the_leading_row() {
    let mut t = TreeTester::render_with((1017., 648.), 132., |height, ui| {
        virtual_grid_view(0..10_000, |i| i, |i| format!("File {i}"))
            .cell_size(120., *height)
            .height(648.)
            .show(ui, |_, _| {});
    });
    super::wheel(&mut t, 385.);
    t.frame();
    let file = t.expect("File 16");
    assert_eq!(file.bounds[1], -105.);
    t.update(|v| v.model = 64.);
    assert_eq!(t.expect("File 16").id, file.id);
    assert_eq!(t.expect("File 16").bounds[1], -54.);
    t.update(|v| v.model = 132.);
    assert_eq!(t.expect("File 16").bounds[1], -105.);
}
