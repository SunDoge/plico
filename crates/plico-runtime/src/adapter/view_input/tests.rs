use crate::{HostView, testing::Tester};
use plico::{Modifiers, UiContext, ViewInput, ViewInputHandler, widgets::column};
use plico_renderer::{
    GesturePhase, Point, PointerButton, PointerEvent, PointerPhase, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use std::{cell::RefCell, rc::Rc};

struct Surface {
    handler: ViewInputHandler,
}
impl HostView for Surface {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(80.)
            .height(60.)
            .focusable()
            .children(|cx| cx.handle_view_input(self.handler.clone(), true));
    }
}
#[test]
fn routes_local_pointer_wheel_capture_and_one_blur_per_focus_loss() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let record = Rc::clone(&log);
    let mut host = Tester::new(
        Surface {
            handler: Rc::new(move |event| {
                record.borrow_mut().push(event);
                true
            }),
        },
        180,
        120,
    )
    .unwrap();
    let pointer = |phase, pos, button| {
        UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x: pos, y: 20. },
            button: Some(button),
            buttons: 0,
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        })
    };
    for (button, b) in [
        (PointerButton::Primary, 0),
        (PointerButton::Secondary, 1),
        (PointerButton::Auxiliary, 2),
    ] {
        assert!(
            host.dispatch_event(pointer(PointerPhase::Down, 10., button))
                .unwrap()
                .handled
        );
        assert!(
            host.dispatch_event(pointer(PointerPhase::Up, 150., button))
                .unwrap()
                .handled
        );
        assert!(log.borrow().iter().any(|event|matches!(event,ViewInput::PointerButton{point,button:Some(index),down:true} if *point==[10.,20.] && *index==b)));
        assert!(log.borrow().iter().any(|event|matches!(event,ViewInput::PointerButton{point,button:Some(index),down:false} if *point==[150.,20.] && *index==b)));
    }
    assert!(
        host.dispatch_event(UiEvent::Wheel(WheelEvent {
            position: Point { x: 20., y: 20. },
            delta_x: 5.,
            delta_y: -12.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty()
        }))
        .unwrap()
        .handled
    );
    assert!(
        log.borrow()
            .iter()
            .any(|event| matches!(event,ViewInput::Wheel(d) if *d==[5.,-12.]))
    );
    host.dispatch_event(UiEvent::Focus(false)).unwrap();
    assert_eq!(
        log.borrow()
            .iter()
            .filter(|e| matches!(e, ViewInput::Blur))
            .count(),
        1
    );
}
