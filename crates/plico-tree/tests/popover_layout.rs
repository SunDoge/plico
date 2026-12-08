use plico::{AttachmentPoint, Motion};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

struct Room {
    open: bool,
    rows: usize,
    anchor_offset: f32,
    max_height: f32,
}

impl TreeView for Room {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .padding_x(20.)
            .padding_top(138.)
            .translate(0., self.anchor_offset)
            .show(ui, |ui| {
                anchored_popover("Room", &mut self.open)
                    .attachment(AttachmentPoint::BottomStart, AttachmentPoint::TopStart)
                    .edge_margin(8.)
                    .gap(6.)
                    .material(LiquidGlass {
                        enabled: false,
                        ..Default::default()
                    })
                    .max_height(self.max_height)
                    .motion(Motion::None)
                    .focus_on_open(false)
                    .show(ui, |ui| {
                        for index in 0..self.rows {
                            button(format!("Row {index}"))
                                .key(index)
                                .height(32.)
                                .show(ui);
                        }
                    });
            });
    }
}

#[test]
fn content_fits_available_room_and_can_reveal_its_last_button() {
    for (rows, anchor_offset, max_height) in [
        (2, 0., 256.),
        (30, 0., 256.),
        (3, -220., 256.),
        (30, 0., 108.),
    ] {
        let mut ui = TreeTester::with_viewport(
            Room {
                open: true,
                rows,
                anchor_offset,
                max_height,
            },
            Size::new(400., 330.),
        );
        let trigger = ui.find("Room").unwrap();
        let bounds = ui
            .semantics()
            .node_by_role(SemanticRole::Dialog, "Room", None)
            .unwrap()
            .bounds;
        assert!(
            (bounds[1] - (trigger.bounds[3] + 6.).max(8.)).abs() < 1.,
            "{bounds:?}, {:?}",
            trigger.bounds
        );
        assert!(bounds[3] <= 322.);
        if rows == 30 && max_height == 256. {
            assert!((bounds[3] - 322.).abs() < 1.);
        }
        assert!(bounds[3] - bounds[1] <= max_height);
        let label = format!("Row {}", rows - 1);
        let last = ui.find(&label).unwrap().id;
        assert!(
            ui.source
                .handle_semantic_action(SemanticAction::Focus { target: last })
        );
        ui.frame();
        let last = ui.find(&label).unwrap().bounds;
        assert!(
            last[1] >= bounds[1] && last[3] <= bounds[3] + 0.5,
            "{last:?}, {bounds:?}"
        );
    }
}
