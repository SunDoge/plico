use plico_tree::testing::prelude::*;

#[test]
fn absolute_nodes_are_local_and_position_changes_invalidate_layout() {
    let mut tester = TreeTester::new(TestState::new(30., |x: &mut f32, ui| {
        column().width(240.).gap(10.).show(ui, |ui| {
            column()
                .size(240., 120.)
                .child(column().absolute(*x, 20.).square(40.).child(text("Tile")))
                .show(ui);
            text("After").show(ui);
        });
    }));
    let tile = tester.expect("Tile").id;
    let before = tester.text_bounds("Tile").unwrap();
    assert_eq!(before.x0, 30.);
    assert_eq!(before.y0, 20.);
    assert_eq!(tester.text_bounds("After").unwrap().y0, 130.);
    tester.set_model(-10.);
    assert_eq!(tester.expect("Tile").id, tile);
    assert_eq!(tester.text_bounds("Tile").unwrap().x0, -10.);
    assert!(tester.source.tree.last_layout_runs() > 0);
    assert_eq!(tester.source.tree.last_created_nodes(), 0);
}

#[derive(Default)]
struct Flow {
    absolute: bool,
    parent: Option<NodeId>,
}

impl TreeView for Flow {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.parent = Some(
            column().show(ui, |ui| {
                column().width(200.).gap(10.).show_id(ui, |ui| {
                    box_().height(30.).show(ui);
                    let tile = column().height(50.).when(self.absolute, |tile| tile.absolute(0., 0.));
                    tile.show(ui, |_| {});
                }).0
            }).inner,
        );
    }
}

#[test]
fn layout_excludes_absolute_children_and_updates_when_flow_changes() {
    let mut tester = TreeTester::new(Flow::default());
    for (absolute, height) in [(false, 90.), (true, 30.), (false, 90.)] {
        tester.update(|view| view.absolute = absolute);
        let parent = tester.view().parent.unwrap();
        assert_eq!(tester.source.tree.rect_of(parent).unwrap().height(), height);
    }
}
