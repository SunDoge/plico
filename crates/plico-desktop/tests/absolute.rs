use plico_tree::{NodeId, TreeTester, prelude::*};

struct Demo {
    x: f32,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().width(240.).gap(10.).show(ui, |ui| {
            column().width(240.).height(120.).show(ui, |ui| {
                column()
                    .absolute(self.x, 20.)
                    .size(40., 40.)
                    .show(ui, |ui| {
                        text("Tile").show(ui);
                    });
            });
            text("After").show(ui);
        });
    }
}

#[test]
fn absolute_nodes_are_local_and_position_changes_invalidate_layout() {
    let mut tester = TreeTester::new(Demo { x: 30. });
    let tile = tester.find("Tile").unwrap().id;
    let before = tester.text_bounds("Tile").unwrap();
    assert_eq!(before.x0, 30.);
    assert_eq!(before.y0, 20.);
    assert_eq!(tester.text_bounds("After").unwrap().y0, 130.);
    tester.source.update(|view| view.x = -10.);
    tester.frame();
    assert_eq!(tester.find("Tile").unwrap().id, tile);
    assert_eq!(tester.text_bounds("Tile").unwrap().x0, -10.);
    assert!(tester.source.tree.last_layout_runs() > 0);
    assert_eq!(tester.source.tree.last_created_nodes(), 0);
}

struct Flow {
    absolute: bool,
    parent: Option<NodeId>,
}

impl TreeView for Flow {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.parent = Some(
            column()
                .show(ui, |ui| {
                    column()
                        .width(200.)
                        .gap(10.)
                        .show_id(ui, |ui| {
                            column().height(30.).show(ui, |_| {});
                            let tile = column().height(50.);
                            let tile = if self.absolute {
                                tile.absolute(0., 0.)
                            } else {
                                tile
                            };
                            tile.show(ui, |_| {});
                        })
                        .0
                })
                .inner,
        );
    }
}

#[test]
fn layout_excludes_absolute_children_and_updates_when_flow_changes() {
    let mut tester = TreeTester::new(Flow {
        absolute: false,
        parent: None,
    });
    for (absolute, height) in [(false, 90.), (true, 30.), (false, 90.)] {
        tester.source.update(|view| view.absolute = absolute);
        tester.frame();
        let parent = tester.view().parent.unwrap();
        assert_eq!(tester.source.tree.rect_of(parent).unwrap().height(), height);
    }
}
