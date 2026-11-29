use plico::prelude::*;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Controls {
    clicks: usize,
}

impl HostView for Controls {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(180.)
            .height(150.)
            .cursor(CursorStyle::Crosshair)
            .children(|cx| {
                if button(cx).text("Save").width(90.).height(40.).clicked() {
                    self.clicks += 1;
                }
                column(cx)
                    .absolute(5., 5.)
                    .width(20.)
                    .height(20.)
                    .cursor(CursorStyle::Wait)
                    .end();
            });
    }
}

#[test]
fn layout_cursors_respect_child_controls_and_do_not_intercept_clicks() {
    let mut ui = Tester::new(Controls::default(), 320, 220).unwrap();
    for (x, y, expected) in [
        (160., 110., CursorStyle::Crosshair),
        (45., 20., CursorStyle::Pointer),
        (10., 10., CursorStyle::Wait),
    ] {
        ui.move_pointer(x, y).unwrap();
        assert_eq!(ui.pointer_cursor(), expected);
    }
    ui.press_at(10., 10.).unwrap();
    ui.release_at(10., 10.).unwrap();
    assert_eq!(ui.view().clicks, 1);
    ui.move_pointer(280., 180.).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Default);
}

#[test]
fn scrollbar_owns_the_cursor_until_the_drag_is_released() {
    struct ScrollArea;
    impl HostView for ScrollArea {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width(200.)
                .height(160.)
                .scroll_y(true)
                .children(|cx| {
                    column(cx)
                        .width_percent(100.)
                        .height(320.)
                        .shrink(0.)
                        .cursor(CursorStyle::Move)
                        .end();
                });
        }
    }
    let mut ui = Tester::new(ScrollArea, 320, 240).unwrap();
    ui.move_pointer(100., 30.).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Move);
    ui.move_pointer(194., 30.).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Default);
    ui.press_at(194., 30.).unwrap();
    ui.move_pointer(100., 65.).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Default);
    ui.release_at(100., 65.).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Move);
}
