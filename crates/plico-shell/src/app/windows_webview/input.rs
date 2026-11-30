//! Route Win32 mouse and touch input through the most recently committed browser placements.

use super::{NativePage, State};
use crate::app::embedded_views::{accepts_pointer, layout_point, view_outline};
use kurbo::Point;
use plico_renderer::{
    Modifiers, PaintShape,
    platform::{EmbeddedViewKey, EmbeddedViewPlacement},
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::{
            KeyboardAndMouse::{GetDoubleClickTime, GetFocus, SetFocus},
            Pointer::{
                POINTER_CHANGE_FIRSTBUTTON_DOWN, POINTER_CHANGE_FIRSTBUTTON_UP,
                POINTER_CHANGE_NONE, POINTER_FLAG_CANCELED, POINTER_FLAG_CONFIDENCE,
                POINTER_FLAG_DOWN, POINTER_FLAG_FIRSTBUTTON, POINTER_FLAG_INCONTACT,
                POINTER_FLAG_INRANGE, POINTER_FLAG_NEW, POINTER_FLAG_PRIMARY, POINTER_FLAG_UP,
                POINTER_FLAG_UPDATE, POINTER_FLAGS,
            },
        },
        WindowsAndMessaging::{
            GetCursorPos, GetMessageExtraInfo, GetMessageTime, GetSystemMetrics, IsChild, PT_TOUCH,
            SM_CXDOUBLECLK, SM_CYDOUBLECLK, SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, TOUCH_MASK_CONTACTAREA,
            TOUCH_MASK_PRESSURE,
        },
    },
};
use winit::{
    cursor::CursorIcon,
    dpi::PhysicalPosition,
    event::{
        ButtonSource, ElementState, FingerId, Force, MouseButton, MouseScrollDelta, PointerKind,
        PointerSource, WindowEvent,
    },
};

struct Hit {
    placement: EmbeddedViewPlacement,
    outline: PaintShape,
}

#[derive(Default)]
pub(super) struct Mouse {
    hits: Vec<Hit>,
    scale: f64,
    hovered: Option<EmbeddedViewKey>,
    position: Option<PhysicalPosition<f64>>,
    captured: Option<EmbeddedViewKey>,
    focused: Option<EmbeddedViewKey>,
    buttons: i32,
    last_click: Option<Click>,
    // Retain ownership through the trailing PointerLeft, including after cancellation.
    touches: HashMap<FingerId, Option<TouchContact>>,
    touch_frame: u32,
    touch_mouse_owned: bool,
}

#[derive(Clone, Copy)]
struct TouchContact {
    key: EmbeddedViewKey,
    point: POINT,
    primary: bool,
}

#[derive(Clone, Copy)]
enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

impl TouchPhase {
    fn native(self) -> (COREWEBVIEW2_POINTER_EVENT_KIND, POINTER_FLAGS, i32) {
        let contact = POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_FIRSTBUTTON;
        match self {
            Self::Down => (
                COREWEBVIEW2_POINTER_EVENT_KIND_DOWN,
                contact | POINTER_FLAG_NEW | POINTER_FLAG_DOWN,
                POINTER_CHANGE_FIRSTBUTTON_DOWN.0,
            ),
            Self::Move => (
                COREWEBVIEW2_POINTER_EVENT_KIND_UPDATE,
                contact | POINTER_FLAG_UPDATE,
                POINTER_CHANGE_NONE.0,
            ),
            Self::Up => (
                COREWEBVIEW2_POINTER_EVENT_KIND_UP,
                POINTER_FLAG_UP,
                POINTER_CHANGE_FIRSTBUTTON_UP.0,
            ),
            Self::Cancel => (
                COREWEBVIEW2_POINTER_EVENT_KIND_UP,
                POINTER_FLAG_UP | POINTER_FLAG_CANCELED,
                POINTER_CHANGE_FIRSTBUTTON_UP.0,
            ),
        }
    }
}

impl Mouse {
    pub(super) fn new() -> Self {
        Self {
            scale: 1.,
            ..Self::default()
        }
    }

    fn hit(&self, physical: PhysicalPosition<f64>) -> Option<EmbeddedViewKey> {
        let point = Point::new(physical.x / self.scale, physical.y / self.scale);
        self.hits
            .iter()
            .rfind(|hit| accepts_pointer(&hit.placement, &hit.outline, point))
            .map(|hit| hit.placement.key)
    }

    fn page_point(&self, key: EmbeddedViewKey, physical: PhysicalPosition<f64>) -> POINT {
        let Some(hit) = self.hits.iter().find(|hit| hit.placement.key == key) else {
            return POINT::default();
        };
        let p = &hit.placement;
        let point = layout_point(
            p,
            Point::new(physical.x / self.scale, physical.y / self.scale),
        );
        // Invert the same rounded physical viewport used by the composition transform.
        let width = (p.layout_size[0] * self.scale).round().max(1.);
        let height = (p.layout_size[1] * self.scale).round().max(1.);
        POINT {
            x: (point.x * width / p.layout_size[0]).round() as i32,
            y: (point.y * height / p.layout_size[1]).round() as i32,
        }
    }

    fn update_touch(
        &mut self,
        id: FingerId,
        phase: TouchPhase,
        position: PhysicalPosition<f64>,
    ) -> Option<Option<TouchContact>> {
        let mut contact = *self.touches.get(&id)?;
        if let Some(contact) = &mut contact {
            contact.point = self.page_point(contact.key, position);
        }
        self.touches
            .insert(id, contact.filter(|_| matches!(phase, TouchPhase::Move)));
        Some(contact)
    }
}

struct Click {
    key: EmbeddedViewKey,
    button: MouseButton,
    position: PhysicalPosition<f64>,
    time: Instant,
}

impl Click {
    fn follows(&self, previous: &Self, interval: Duration, bounds: [f64; 2]) -> bool {
        self.key == previous.key
            && self.button == previous.button
            && self.time.saturating_duration_since(previous.time) <= interval
            && (self.position.x - previous.position.x).abs() <= bounds[0]
            && (self.position.y - previous.position.y).abs() <= bounds[1]
    }
}

fn mouse_button(
    button: MouseButton,
    pressed: bool,
) -> Option<(COREWEBVIEW2_MOUSE_EVENT_KIND, i32, u32)> {
    let (down, up, flag, data) = match button {
        MouseButton::Left => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON,
            0,
        ),
        MouseButton::Right => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON,
            0,
        ),
        MouseButton::Middle => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON,
            0,
        ),
        MouseButton::Back => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_X_BUTTON1,
            1,
        ),
        MouseButton::Forward => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_X_BUTTON2,
            2,
        ),
        _ => return None,
    };
    Some((if pressed { down } else { up }, flag.0, data))
}

fn double_click_kind(kind: COREWEBVIEW2_MOUSE_EVENT_KIND) -> COREWEBVIEW2_MOUSE_EVENT_KIND {
    match kind {
        COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN => {
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK
        }
        COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN => {
            COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOUBLE_CLICK
        }
        COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN => {
            COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOUBLE_CLICK
        }
        COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN => {
            COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOUBLE_CLICK
        }
        _ => kind,
    }
}

fn wheel_ticks(delta: f32, horizontal: bool) -> i32 {
    // Winit applies the Windows scroll setting when it produces LineDelta.
    // WebView2 expects the original signed Win32 wheel delta and applies it itself.
    let setting = if horizontal {
        SPI_GETWHEELSCROLLCHARS
    } else {
        SPI_GETWHEELSCROLLLINES
    };
    let mut speed = 3u32;
    // SAFETY: Each query writes one unsigned integer.
    let _ = unsafe {
        SystemParametersInfoW(
            setting,
            0,
            Some((&mut speed as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if !horizontal && speed == u32::MAX {
        speed = 3;
    }
    let sign = if horizontal { -1. } else { 1. };
    (sign * delta * 120. / speed.max(1) as f32).round() as i32
}

impl State {
    fn send_touch(
        &mut self,
        id: FingerId,
        contact: TouchContact,
        phase: TouchPhase,
        force: Option<Force>,
        modifiers: Modifiers,
    ) -> bool {
        let Some((environment, page)) = self.environment.as_ref().zip(
            self.pages
                .get(&contact.key)
                .and_then(|page| page.native.as_ref()),
        ) else {
            return false;
        };
        let (kind, mut flags, button) = phase.native();
        flags |= POINTER_FLAG_CONFIDENCE;
        if contact.primary {
            flags |= POINTER_FLAG_PRIMARY;
        }
        let point = contact.point;
        // Winit does not expose the Windows contact rectangle.
        let area = RECT {
            left: point.x,
            top: point.y,
            right: point.x.saturating_add(1),
            bottom: point.y.saturating_add(1),
        };
        let pressure = force
            .map(|force| force.normalized(None))
            .filter(|value| value.is_finite());
        let mut touch_mask = TOUCH_MASK_CONTACTAREA;
        if pressure.is_some() {
            touch_mask |= TOUCH_MASK_PRESSURE;
        }
        let mut keys = 0;
        if modifiers.contains(Modifiers::SHIFT) {
            keys |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT.0 as u32;
        }
        if modifiers.contains(Modifiers::CONTROL) {
            keys |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL.0 as u32;
        }
        self.mouse.touch_frame = self.mouse.touch_frame.wrapping_add(1);
        // SAFETY: Both COM objects are used on the window thread where they were created.
        let result = unsafe {
            (|| {
                let info = environment.CreateCoreWebView2PointerInfo()?;
                info.SetPointerKind(PT_TOUCH.0 as u32)?;
                info.SetPointerId(id.into_raw() as u32)?;
                info.SetFrameId(self.mouse.touch_frame)?;
                info.SetPointerFlags(flags.0)?;
                info.SetPixelLocation(point)?;
                info.SetPixelLocationRaw(point)?;
                info.SetTime(GetMessageTime() as u32)?;
                info.SetHistoryCount(1)?;
                info.SetKeyStates(keys)?;
                info.SetButtonChangeKind(button)?;
                info.SetTouchMask(touch_mask)?;
                info.SetTouchContact(area)?;
                info.SetTouchContactRaw(area)?;
                if let Some(pressure) = pressure {
                    info.SetTouchPressure((pressure.clamp(0., 1.) * 1024.).round() as u32)?;
                }
                page.composition.SendPointerInput(kind, &info)
            })()
        };
        if let Err(error) = result {
            tracing::debug!(%error, "WebView2 rejected a touch event");
            return false;
        }
        true
    }

    pub(super) fn touch_event(&mut self, event: &WindowEvent, modifiers: Modifiers) -> bool {
        let (id, phase, position, force) = match *event {
            WindowEvent::PointerButton {
                button: ButtonSource::Touch { finger_id, force },
                state: ElementState::Pressed,
                position,
                primary,
                ..
            } => {
                if let Some(Some(contact)) = self.mouse.touches.remove(&finger_id) {
                    self.send_touch(finger_id, contact, TouchPhase::Cancel, None, modifiers);
                }
                let accepted = self.mouse.hit(position).is_some_and(|key| {
                    let contact = TouchContact {
                        key,
                        point: self.mouse.page_point(key, position),
                        primary,
                    };
                    if !self.send_touch(finger_id, contact, TouchPhase::Down, force, modifiers) {
                        return false;
                    }
                    self.mouse.touches.insert(finger_id, Some(contact));
                    if primary && self.mouse.focused != Some(key) {
                        self.focus_page(key, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                    true
                });
                if primary {
                    self.mouse.touch_mouse_owned = accepted;
                    if !accepted {
                        self.relinquish_focus();
                    }
                }
                return accepted;
            }
            WindowEvent::PointerButton {
                button: ButtonSource::Touch { finger_id, force },
                state: ElementState::Released,
                position,
                ..
            } => (finger_id, TouchPhase::Up, position, force),
            WindowEvent::PointerMoved {
                source: PointerSource::Touch { finger_id, force },
                position,
                ..
            } => (finger_id, TouchPhase::Move, position, force),
            WindowEvent::PointerLeft {
                kind: PointerKind::Touch(id),
                ..
            } => {
                if let Some(Some(contact)) = self.mouse.touches.remove(&id) {
                    self.send_touch(id, contact, TouchPhase::Cancel, None, modifiers);
                }
                // Plico saw PointerEntered and still needs to discard its hover state.
                return false;
            }
            _ => return false,
        };
        let Some(contact) = self.mouse.update_touch(id, phase, position) else {
            return false;
        };
        if let Some(contact) = contact {
            self.send_touch(id, contact, phase, force, modifiers);
        }
        true
    }

    pub(super) fn cancel_touches(&mut self, should_cancel: impl Fn(EmbeddedViewKey) -> bool) {
        let cancelled: Vec<_> = self
            .mouse
            .touches
            .iter_mut()
            .filter_map(|(&id, capture)| {
                capture
                    .filter(|touch| should_cancel(touch.key))
                    .map(|contact| {
                        *capture = None;
                        (id, contact)
                    })
            })
            .collect();
        for (id, contact) in cancelled {
            self.send_touch(id, contact, TouchPhase::Cancel, None, Modifiers::empty());
        }
    }

    fn suppress_touch_mouse(&mut self, event: &WindowEvent) -> bool {
        if !matches!(
            event,
            WindowEvent::PointerMoved {
                source: PointerSource::Mouse,
                ..
            } | WindowEvent::PointerButton {
                button: ButtonSource::Mouse(MouseButton::Left),
                ..
            }
        ) {
            return false;
        }
        // SAFETY: This reads the extra information of the thread's current Win32 message.
        let extra = unsafe { GetMessageExtraInfo() }.0 as u32;
        // The Win32 promoted mouse signature has bit 7 set for touch. Pen and mouse keep
        // their current paths.
        if extra & 0xffff_ff80 != 0xff51_5780 {
            return false;
        }
        let owned = self.mouse.touch_mouse_owned;
        if matches!(
            event,
            WindowEvent::PointerButton {
                state: ElementState::Released,
                ..
            }
        ) {
            self.mouse.touch_mouse_owned = false;
        }
        owned
    }

    fn send_mouse(
        &self,
        target: EmbeddedViewKey,
        kind: COREWEBVIEW2_MOUSE_EVENT_KIND,
        modifiers: Modifiers,
        data: u32,
        point: POINT,
    ) {
        let Some(page) = self
            .pages
            .get(&target)
            .and_then(|page| page.native.as_ref())
        else {
            return;
        };
        let mut keys = if kind == COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE {
            0
        } else {
            self.mouse.buttons
        };
        if modifiers.contains(Modifiers::CONTROL) {
            keys |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL.0;
        }
        if modifiers.contains(Modifiers::SHIFT) {
            keys |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT.0;
        }
        // SAFETY: The controller is live on its creating apartment.
        if let Err(error) = unsafe {
            page.composition.SendMouseInput(
                kind,
                COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(keys),
                data,
                point,
            )
        } {
            tracing::debug!(%error, "WebView2 rejected a mouse event");
        }
    }

    fn set_hovered(&mut self, target: Option<EmbeddedViewKey>) {
        if self.mouse.hovered == target {
            return;
        }
        if let Some(old) = self.mouse.hovered {
            self.send_mouse(
                old,
                COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                Modifiers::empty(),
                0,
                POINT::default(),
            );
        }
        self.mouse.hovered = target;
    }

    fn cancel_mouse_capture(&mut self) {
        let Some(key) = self.mouse.captured.take() else {
            return;
        };
        for button in [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Back,
            MouseButton::Forward,
        ] {
            let Some((kind, flag, data)) = mouse_button(button, false) else {
                continue;
            };
            if self.mouse.buttons & flag != 0 {
                self.mouse.buttons &= !flag;
                // End the drag outside the page so it cannot activate a control.
                self.send_mouse(key, kind, Modifiers::empty(), data, POINT { x: -1, y: -1 });
            }
        }
    }

    pub(super) fn focus_page(
        &mut self,
        key: EmbeddedViewKey,
        reason: COREWEBVIEW2_MOVE_FOCUS_REASON,
    ) {
        if let Some(page) = self.pages.get(&key).and_then(|page| page.native.as_ref()) {
            // SAFETY: Move focus within the browser on its owning UI thread.
            if unsafe { page.controller.MoveFocus(reason) }.is_ok() {
                self.mouse.focused = Some(key);
            }
        }
    }

    pub(super) fn relinquish_focus(&mut self) {
        if self.mouse.focused.take().is_some() {
            // SAFETY: Restore focus only if it is still inside this window.
            unsafe {
                if IsChild(self.hwnd, GetFocus()).as_bool() {
                    let _ = SetFocus(Some(self.hwnd));
                }
            }
        }
    }

    fn mouse_at(
        &self,
        position: PhysicalPosition<f64>,
        ui_buttons: u32,
    ) -> Option<EmbeddedViewKey> {
        self.mouse.captured.or_else(|| {
            if ui_buttons == 0 {
                self.mouse.hit(position)
            } else {
                None
            }
        })
    }

    pub(super) fn mouse_event(
        &mut self,
        event: &WindowEvent,
        modifiers: Modifiers,
        ui_buttons: u32,
    ) -> bool {
        if self.suppress_touch_mouse(event) {
            return true;
        }
        match event {
            WindowEvent::PointerMoved {
                source: PointerSource::Mouse,
                position,
                ..
            } => {
                self.mouse.position = Some(*position);
                let target = self.mouse_at(*position, ui_buttons);
                self.set_hovered(target);
                if let Some(key) = target {
                    let point = self.mouse.page_point(key, *position);
                    self.send_mouse(key, COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, modifiers, 0, point);
                }
                // Plico still tracks hover and the last position over the browser.
                false
            }
            WindowEvent::PointerLeft {
                kind: PointerKind::Mouse,
                ..
            } => {
                self.mouse.position = None;
                self.set_hovered(None);
                false
            }
            WindowEvent::PointerButton {
                button: ButtonSource::Mouse(button),
                state,
                position,
                ..
            } => {
                self.mouse.position = Some(*position);
                let pressed = *state == ElementState::Pressed;
                let target = self.mouse.captured.or_else(|| {
                    if pressed {
                        self.mouse_at(*position, ui_buttons)
                    } else {
                        None
                    }
                });
                let Some(key) = target else {
                    if pressed {
                        self.mouse.last_click = None;
                        self.relinquish_focus();
                    }
                    return false;
                };
                let Some((mut kind, flag, data)) = mouse_button(*button, pressed) else {
                    return false;
                };
                if pressed {
                    let click = Click {
                        key,
                        button: *button,
                        position: *position,
                        time: Instant::now(),
                    };
                    // SAFETY: The queries read desktop-wide Win32 settings.
                    let (interval, bounds) = unsafe {
                        (
                            Duration::from_millis(u64::from(GetDoubleClickTime())),
                            [
                                f64::from(GetSystemMetrics(SM_CXDOUBLECLK)) * 0.5,
                                f64::from(GetSystemMetrics(SM_CYDOUBLECLK)) * 0.5,
                            ],
                        )
                    };
                    if self
                        .mouse
                        .last_click
                        .take()
                        .is_some_and(|previous| click.follows(&previous, interval, bounds))
                    {
                        kind = double_click_kind(kind);
                    } else {
                        self.mouse.last_click = Some(click);
                    }
                    if self.mouse.focused != Some(key) {
                        self.focus_page(key, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                    self.mouse.captured = Some(key);
                    self.mouse.buttons |= flag;
                } else if self.mouse.buttons & flag != 0 {
                    self.mouse.buttons &= !flag;
                } else {
                    return false;
                }
                self.set_hovered(Some(key));
                self.send_mouse(
                    key,
                    kind,
                    modifiers,
                    data,
                    self.mouse.page_point(key, *position),
                );
                if self.mouse.buttons == 0 {
                    self.mouse.captured = None;
                    self.set_hovered(self.mouse.hit(*position));
                }
                true
            }
            WindowEvent::MouseWheel {
                delta: MouseScrollDelta::LineDelta(x, y),
                ..
            } => {
                let mut point = POINT::default();
                // SAFETY: Both Win32 calls read/write a live POINT on the window thread.
                if unsafe {
                    GetCursorPos(&mut point).is_err()
                        || !ScreenToClient(self.hwnd, &mut point).as_bool()
                } {
                    return false;
                }
                let position = PhysicalPosition::new(f64::from(point.x), f64::from(point.y));
                let Some(key) = self.mouse_at(position, ui_buttons) else {
                    return false;
                };
                let point = self.mouse.page_point(key, position);
                for (delta, kind, horizontal) in [
                    (*x, COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL, true),
                    (*y, COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, false),
                ] {
                    if delta != 0. {
                        self.send_mouse(
                            key,
                            kind,
                            modifiers,
                            wheel_ticks(delta, horizontal) as u32,
                            point,
                        );
                    }
                }
                true
            }
            WindowEvent::Focused(false) => {
                // Winit also reports the parent losing focus when focus moves
                // into the browser's child window during a press.
                // SAFETY: This asks for focus on the owning UI thread.
                if self.mouse.focused.is_some()
                    && unsafe { IsChild(self.hwnd, GetFocus()).as_bool() }
                {
                    return false;
                }
                self.set_hovered(None);
                self.cancel_mouse_capture();
                self.cancel_touches(|_| true);
                self.mouse.last_click = None;
                self.mouse.focused = None;
                false
            }
            _ => false,
        }
    }

    pub(super) fn update_mouse_placements(
        &mut self,
        placements: &[EmbeddedViewPlacement],
        scale: f64,
    ) {
        let hits: Vec<_> = placements
            .iter()
            .filter(|placement| {
                placement.interactive
                    && self
                        .pages
                        .get(&placement.key)
                        .is_some_and(|page| page.native.is_some())
            })
            .map(|placement| Hit {
                placement: placement.clone(),
                outline: view_outline(placement),
            })
            .collect();
        let live = |key| hits.iter().any(|hit| hit.placement.key == key);
        if self.mouse.hovered.is_some_and(|key| !live(key)) {
            self.set_hovered(None);
        }
        if self.mouse.captured.is_some_and(|key| !live(key)) {
            self.cancel_mouse_capture();
        }
        self.cancel_touches(|key| !live(key));
        if self.mouse.focused.is_some_and(|key| !live(key)) {
            self.relinquish_focus();
        }
        self.mouse.hits = hits;
        self.mouse.scale = scale;
        if self.mouse.captured.is_none()
            && let Some(hovered) = self.mouse.hovered
            && self
                .mouse
                .position
                .and_then(|position| self.mouse.hit(position))
                != Some(hovered)
        {
            self.set_hovered(None);
        }
    }

    pub(super) fn hover_cursor(&self) -> Option<CursorIcon> {
        let hovered = self.mouse.hovered?;
        self.pages
            .get(&hovered)?
            .native
            .as_ref()
            .map(NativePage::cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_hit_and_page_coordinates_follow_z_order_scale_and_native_covers() {
        let lower = EmbeddedViewKey::from_parts(1, 1).unwrap();
        let upper = EmbeddedViewKey::from_parts(2, 1).unwrap();
        let hit = |key, covers| {
            let placement = EmbeddedViewPlacement {
                key,
                frame: [10., 20., 110., 100.],
                clip: [15., 22., 110., 90.],
                layout_size: [50., 40.],
                radii: [10.; 4],
                corner_smoothing: 1.,
                covers,
                opacity: 1.,
                interactive: true,
            };
            Hit {
                outline: view_outline(&placement),
                placement,
            }
        };
        let mut mouse = Mouse {
            scale: 1.5,
            hits: vec![hit(lower, vec![]), hit(upper, vec![[40., 50., 55., 70.]])],
            ..Mouse::default()
        };
        assert_eq!(mouse.hit(PhysicalPosition::new(105., 90.)), Some(upper));
        assert_eq!(mouse.hit(PhysicalPosition::new(75., 90.)), Some(lower));
        assert_eq!(mouse.hit(PhysicalPosition::new(105., 140.)), None);
        let point = mouse.page_point(upper, PhysicalPosition::new(105., 90.));
        assert_eq!((point.x, point.y), (45, 30));
        let outside = mouse.page_point(upper, PhysicalPosition::new(5., 0.));
        assert_eq!((outside.x, outside.y), (-5, -15));

        let first = FingerId::from_raw(11);
        let second = FingerId::from_raw(12);
        mouse.touches.insert(
            first,
            Some(TouchContact {
                key: upper,
                point,
                primary: true,
            }),
        );
        mouse.touches.insert(
            second,
            Some(TouchContact {
                key: lower,
                point,
                primary: false,
            }),
        );

        let position = PhysicalPosition::new(5., 0.);
        let drag = mouse
            .update_touch(first, TouchPhase::Move, position)
            .flatten()
            .unwrap();
        assert_eq!(drag.key, upper);
        assert_eq!(drag.point, outside);
        assert!(
            mouse
                .update_touch(first, TouchPhase::Up, position)
                .flatten()
                .is_some()
        );
        assert!(matches!(
            mouse.update_touch(first, TouchPhase::Move, position),
            Some(None)
        ));
        let other = mouse
            .update_touch(second, TouchPhase::Move, position)
            .flatten()
            .unwrap();
        assert_eq!(other.key, lower);
        assert!(!other.primary);
        assert!(
            mouse
                .update_touch(FingerId::from_raw(13), TouchPhase::Move, position)
                .is_none()
        );
    }

    #[test]
    fn cancelled_touch_is_sent_as_an_up_with_the_windows_cancel_flag() {
        let (event, flags, change) = TouchPhase::Cancel.native();
        assert_eq!(event, COREWEBVIEW2_POINTER_EVENT_KIND_UP);
        assert!(flags.contains(POINTER_FLAG_CANCELED | POINTER_FLAG_UP));
        assert!(!flags.contains(POINTER_FLAG_INCONTACT));
        assert_eq!(change, POINTER_CHANGE_FIRSTBUTTON_UP.0);
    }

    #[test]
    fn double_clicks_require_the_same_page_and_button_within_system_bounds() {
        let key = EmbeddedViewKey::from_parts(1, 1).unwrap();
        let interval = Duration::from_millis(500);
        let first = Click {
            key,
            button: MouseButton::Left,
            position: PhysicalPosition::new(20., 40.),
            time: Instant::now(),
        };
        let mut second = Click {
            position: PhysicalPosition::new(22., 41.),
            time: first.time + interval,
            ..first
        };
        assert!(second.follows(&first, interval, [2., 2.]));
        second.position.x = 23.;
        assert!(!second.follows(&first, interval, [2., 2.]));
        second.position = first.position;
        second.key = EmbeddedViewKey::from_parts(2, 1).unwrap();
        assert!(!second.follows(&first, interval, [2., 2.]));
        second.key = first.key;
        second.button = MouseButton::Right;
        assert!(!second.follows(&first, interval, [2., 2.]));
        second.button = first.button;
        second.time += Duration::from_millis(1);
        assert!(!second.follows(&first, interval, [2., 2.]));
    }
}
