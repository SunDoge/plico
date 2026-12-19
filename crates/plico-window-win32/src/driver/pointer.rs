//! WM_POINTER contact routing. See MyGO internal/windows/pointer.go at 492277acc.
//! Consume handled contacts before DefWindowProc promotes them to mouse input.
use super::*;
use plico_renderer::{
    Point, PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType,
    TabletToolKind,
};
use std::cell::RefCell;
use windows_sys::Win32::UI::Input::Pointer::*;

#[derive(Default)]
pub(super) struct Contacts(RefCell<HashMap<u32, PointerEvent>>);

impl Contacts {
    fn cancel(&self, inbox: &Inbox, id: u32) -> bool {
        let Some(last) = self.0.borrow_mut().remove(&id) else {
            return false;
        };
        inbox.push(UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Cancel,
            button: None,
            buttons: 0,
            ..last
        }));
        true
    }
    pub fn clear(&self, inbox: &Inbox) {
        for (_, last) in self.0.borrow_mut().drain() {
            inbox.push(UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                button: None,
                buttons: 0,
                ..last
            }));
        }
    }
    pub fn message(&self, hwnd: HWND, inbox: &Inbox, msg: u32, id: u32) -> bool {
        if msg == WM_POINTERCAPTURECHANGED {
            return self.cancel(inbox, id);
        }
        let mut info = POINTER_INFO::default();
        // SAFETY: the message still belongs to this thread, and all structures
        // are writable for the duration of the corresponding user32 call.
        unsafe {
            if GetPointerInfo(id, &mut info) == 0 {
                return self.cancel(inbox, id);
            }
            if !matches!(info.pointerType, PT_TOUCH | PT_PEN) {
                return false;
            }
            if info.pointerFlags & POINTER_FLAG_CANCELED != 0 {
                return self.cancel(inbox, id);
            }
            let mut pt = info.ptPixelLocation;
            if ScreenToClient(hwnd, &mut pt) == 0 {
                return self.cancel(inbox, id);
            }
            let scale = GetDpiForWindow(hwnd).max(1) as f64 / 96.;
            let mut properties = PointerProperties {
                id: PointerId {
                    lo: id,
                    hi: info.pointerType as u32,
                },
                primary: info.pointerFlags & POINTER_FLAG_PRIMARY != 0,
                pointer_type: PointerType::Touch,
                ..Default::default()
            };
            let mut button = PointerButton::Primary;
            let pressure = |p: u32| f64::from(p.min(1024)) / 1024.;
            if info.pointerType == PT_TOUCH {
                let mut touch = POINTER_TOUCH_INFO::default();
                if GetPointerTouchInfo(id, &mut touch) != 0 {
                    if touch.touchMask & TOUCH_MASK_PRESSURE != 0 {
                        properties.pressure = Some(pressure(touch.pressure));
                    }
                    if touch.touchMask & TOUCH_MASK_CONTACTAREA != 0 {
                        let r = touch.rcContact;
                        let w = (r.right - r.left) as f32 / scale as f32;
                        let h = (r.bottom - r.top) as f32 / scale as f32;
                        properties.touch_geometry.diameters = Some([w.max(h), w.min(h)]);
                    }
                    if touch.touchMask & TOUCH_MASK_ORIENTATION != 0 {
                        properties.touch_geometry.orientation = Some(touch.orientation as f32);
                    }
                }
            } else {
                properties.pointer_type = PointerType::Pen;
                let mut pen = POINTER_PEN_INFO::default();
                if GetPointerPenInfo(id, &mut pen) != 0 {
                    properties.tablet_tool = Some(if pen.penFlags & PEN_FLAG_ERASER != 0 {
                        TabletToolKind::Eraser
                    } else {
                        TabletToolKind::Pen
                    });
                    if pen.penFlags & PEN_FLAG_BARREL != 0 {
                        button = PointerButton::Secondary;
                    }
                    if pen.penMask & PEN_MASK_PRESSURE != 0 {
                        properties.pressure = Some(pressure(pen.pressure));
                    }
                    if pen.penMask & PEN_MASK_TILT_X != 0 {
                        properties.tilt_x = Some(pen.tiltX as f64);
                    }
                    if pen.penMask & PEN_MASK_TILT_Y != 0 {
                        properties.tilt_y = Some(pen.tiltY as f64);
                    }
                    if pen.penMask & PEN_MASK_ROTATION != 0 {
                        properties.twist = Some(pen.rotation as f64);
                    }
                }
            }
            let phase = match msg {
                WM_POINTERDOWN => PointerPhase::Down,
                WM_POINTERUP => PointerPhase::Up,
                WM_POINTERLEAVE => PointerPhase::Leave,
                _ => PointerPhase::Move,
            };
            let mut contacts = self.0.borrow_mut();
            let active = contacts.get(&id);
            if let Some(prev) = active {
                button = prev.button.unwrap_or(button);
            }
            let down = phase == PointerPhase::Down;
            let up = phase == PointerPhase::Up;
            let event = PointerEvent {
                position: Point {
                    x: pt.x as f64 / scale,
                    y: pt.y as f64 / scale,
                },
                properties,
                phase,
                button: (down || up).then_some(button),
                buttons: if !up && (down || active.is_some()) {
                    button.mask()
                } else {
                    0
                },
                modifiers: input::modifiers(),
            };
            if up {
                contacts.remove(&id);
            } else if down || active.is_some() {
                contacts.insert(
                    id,
                    PointerEvent {
                        button: Some(button),
                        ..event
                    },
                );
            }
            inbox.push(UiEvent::Pointer(event));
            true
        }
    }
}
