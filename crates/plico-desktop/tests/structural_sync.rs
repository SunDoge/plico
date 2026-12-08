use plico_renderer::TextContext;
use plico_tree::{NodeId, Size, Tree, TreeFrameStats, prelude::*, widgets::TextWidget};

#[derive(Default)]
struct Demo {
    extra: bool,
    reversed: bool,
}

impl Demo {
    fn declare(&self, tree: &mut Tree, tcx: &mut TextContext) -> (TreeFrameStats, [NodeId; 2]) {
        let mut buttons = None;
        let stats = tree.declare(|ui| {
            column().show(ui, |ui| {
                ui.memo((), |ui| {
                    column().show(ui, |ui| {
                        for i in 0..1000 {
                            text("Stable").key(i as u64).show(ui);
                        }
                    });
                });
                column().show(ui, |ui| {
                    let add_button =
                        |ui: &mut Ui<'_>, label| button(label).key(label).show_id(ui).0;
                    let ids = if self.reversed {
                        let b = add_button(ui, "B");
                        [add_button(ui, "A"), b]
                    } else {
                        let a = add_button(ui, "A");
                        [a, add_button(ui, "B")]
                    };
                    buttons = Some(ids);
                    if self.extra {
                        column().show(ui, |ui| {
                            text("New child").show(ui);
                        });
                    }
                });
            });
        });
        tree.layout(tcx, Size::new(800., 600.));
        (stats, buttons.unwrap())
    }
}

#[test]
fn insert_remove_and_reorder_keep_static_siblings_memoized() {
    let mut tree = Tree::new();
    let mut text = TextContext::new();
    let mut demo = Demo::default();
    let (initial, buttons) = demo.declare(&mut tree, &mut text);
    assert!(initial.visited > 1000);
    let stable = tree
        .find_widget::<TextWidget>(|widget| widget.content == "Stable")
        .unwrap();

    demo.extra = true;
    let (insert, current) = demo.declare(&mut tree, &mut text);
    assert_eq!(insert.created, 2);
    assert!(insert.visited < 16);
    assert_eq!(current, buttons);

    demo.reversed = true;
    let (reorder, current) = demo.declare(&mut tree, &mut text);
    assert_eq!((reorder.created, reorder.removed), (0, 0));
    assert!(reorder.visited < 16);
    assert_eq!(current, buttons);
    assert!(tree.rect_of(buttons[1]).unwrap().y0 < tree.rect_of(buttons[0]).unwrap().y0);

    demo.extra = false;
    let (remove, current) = demo.declare(&mut tree, &mut text);
    assert_eq!(remove.removed, 2);
    assert!(remove.visited < 16);
    assert_eq!(current, buttons);
    assert_eq!(
        tree.find_widget::<TextWidget>(|widget| widget.content == "Stable"),
        Some(stable)
    );

    let (clean, _) = demo.declare(&mut tree, &mut text);
    assert_eq!((clean.created, clean.removed), (0, 0));
    assert_eq!(tree.last_layout_runs(), 0);
}
