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
                    if button("Save").size(90., 40.).show(ui).clicked() {
                        *clicks += 1;
                    }
                    box_().absolute(5., 5.).size(20., 20.).cursor(CursorStyle::Wait).show(ui);
                });
            }
            Self::ScrollArea => {
                scroll().size(200., 160.).show(ui, |ui| {
                    column().width_full().height(320.).shrink(0.).cursor(CursorStyle::Move).show(ui, |ui| {
                        text("Start of content").show(ui);
                    });
                });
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
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        Fixture::Cursor(CursorDemo::Controls { clicks }) => *clicks,
        _ => panic!("mount cursor controls first"),
    })
}
