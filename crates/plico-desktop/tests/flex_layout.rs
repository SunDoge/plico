use plico_tree::{NodeId, Size, TreeTester, prelude::*};

struct Flex {
    align: Align,
    children: Option<[NodeId; 3]>,
}

impl TreeView for Flex {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let out = column().show(ui, |ui| {
            row()
                .width_full()
                .height(160.)
                .gap(10.)
                .align(self.align)
                .justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    let fixed = column().size(80., 30.).shrink(0.).show_id(ui, |_| {}).0;
                    let grow = column().size(0., 50.).grow(1.).show_id(ui, |_| {}).0;
                    let ratio = column()
                        .width_percent(25.)
                        .height(70.)
                        .shrink(0.)
                        .show_id(ui, |_| {})
                        .0;
                    [fixed, grow, ratio]
                })
                .inner
        });
        self.children = Some(out.inner);
    }
}

fn flex() -> TreeTester<Flex> {
    TreeTester::with_viewport(
        Flex {
            align: Align::Start,
            children: None,
        },
        Size::new(400., 200.),
    )
}

#[test]
fn fixed_grow_and_percentage_share_space_and_resize() {
    let mut test = flex();
    let children = test.view().children.unwrap();
    for width in [400, 800] {
        test.resize(width, 200);
        let [fixed, grow, ratio] = children.map(|id| test.source.tree.rect_of(id).unwrap());
        assert_eq!(fixed.width(), 80.);
        assert_eq!(ratio.width(), f64::from(width) / 4.);
        assert_eq!(grow.width(), f64::from(width) * 0.75 - 100.);
        assert_eq!(ratio.x1, f64::from(width));
    }
}

#[test]
fn cross_axis_changes_invalidate_geometry_and_settle() {
    let mut test = flex();
    let [fixed, ..] = test.view().children.unwrap();
    assert_eq!(test.source.tree.rect_of(fixed).unwrap().y0, 0.);
    test.source.update(|view| view.align = Align::End);
    test.frame();
    assert!(test.source.tree.last_layout_runs() > 0);
    assert_eq!(test.source.tree.rect_of(fixed).unwrap().y0, 130.);
    test.frame();
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert_eq!(test.source.tree.last_paint_runs(), 0);
}

struct Wrap(bool);

impl TreeView for Wrap {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            row().width(180.).gap(10.).wrap(self.0).show(ui, |ui| {
                for i in 0..3usize {
                    column().key(i).size(80., 30.).show(ui, |ui| {
                        text(format!("item-{i}")).show(ui);
                    });
                }
            });
        });
    }
}

#[test]
fn wrap_reflows_real_children_instead_of_manually_positioning_them() {
    let mut test = TreeTester::with_viewport(Wrap(false), Size::new(300., 200.));
    assert_eq!(
        test.text_bounds("item-0").unwrap().y0,
        test.text_bounds("item-2").unwrap().y0
    );
    test.source.update(|view| view.0 = true);
    test.frame();
    assert!(test.text_bounds("item-2").unwrap().y0 > test.text_bounds("item-0").unwrap().y0);
}
