use super::*;

#[derive(Debug)]
pub(super) enum CursorDemo {
    Controls { clicks: u32 },
    ScrollArea,
}

impl CursorDemo {
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        match self {
            Self::Controls { clicks } => {
                column().size(180., 150.).cursor(CursorStyle::Crosshair).show(ui, |ui| {
                    button("Save").size(90., 40.).on_click(|| *clicks += 1).show(ui);
                    box_().absolute(5., 5.).square(20.).cursor(CursorStyle::Wait).show(ui);
                });
            }
            Self::ScrollArea => {
                scroll().size(200., 160.).child(
                    column().size(FULL, 320.).shrink(0.).cursor(CursorStyle::Move).child(text("Start of content")),
                ).show(ui);
            }
        }
    }
}

#[tyle::export]
pub fn mount_cursor_controls() {
    mount(
        Fixture::Cursor(CursorDemo::Controls { clicks: 0 }),
        Size::new(320., 220.),
    )
}

#[tyle::export]
pub fn mount_scroll_cursor() {
    mount(
        Fixture::Cursor(CursorDemo::ScrollArea),
        Size::new(320., 240.),
    )
}

#[tyle::export]
pub fn cursor_control_clicks() -> u32 {
    with_ui(|ui| match ui.view() {
        Fixture::Cursor(CursorDemo::Controls { clicks }) => *clicks,
        _ => panic!("mount cursor controls first"),
    })
}
