use super::*;
use crate::text::{byte_at, document};
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send,
    runtime::{AnyObject, Sel},
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSNotFound, NSNotification,
    NSObjectProtocol, NSRange, NSRect, NSString,
};
use plico_renderer::{
    ClipboardRequest, GestureEvent, GesturePhase, ImeEvent, ImeState, KeyEvent, KeyPhase,
    Modifiers, Point, PointerButton, PointerEvent, PointerPhase, PointerProperties, PointerType,
    WheelDeltaMode, WheelEvent, style::CursorStyle,
};
use plico_window::{InputStamp, WindowEvent};
use std::cell::{Cell, RefCell};

#[derive(Default)]
pub(super) struct Inbox {
    pub events: RefCell<WindowEvents>,
    pub close: Cell<bool>,
    inside: Cell<bool>,
    ime: RefCell<Option<ImeState>>,
    marked: RefCell<String>,
    selection: Cell<(usize, usize)>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PlicoAppKitView"]
    #[ivars = Inbox]
    pub(super) struct View;
    unsafe impl NSObjectProtocol for View {}
    unsafe impl NSWindowDelegate for View {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _: &NSWindow) -> bool {
            self.ivars().close.set(true);
            false
        }
        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _: &NSNotification) {
            self.send(UiEvent::Focus(true));
        }
        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _: &NSNotification) {
            self.send(UiEvent::Focus(false));
        }
    }
    impl View {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts(&self) -> bool {
            true
        }
        #[unsafe(method(flagsChanged:))]
        fn flags(&self, e: &NSEvent) {
            self.send(UiEvent::ModifiersChanged(modifiers(e)));
        }
        #[unsafe(method(keyDown:))]
        fn down(&self, e: &NSEvent) {
            self.key(e, KeyPhase::Down);
        }
        #[unsafe(method(keyUp:))]
        fn up(&self, e: &NSEvent) {
            self.key(e, KeyPhase::Up);
        }
        #[unsafe(method(performKeyEquivalent:))]
        fn equivalent(&self, e: &NSEvent) -> bool {
            if !e.modifierFlags().contains(NSEventModifierFlags::Command) {
                false
            } else {
                match e.keyCode() {
                    12 | 13 => self.ivars().close.set(true),
                    46 => {
                        if let Some(w) = self.window() {
                            w.miniaturize(None);
                        }
                    }
                    _ => self.key(e, KeyPhase::Down),
                }
                true
            }
        }
        #[unsafe(method(mouseDown:))]
        fn on_mousedown(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Down);
        }
        #[unsafe(method(rightMouseDown:))]
        fn on_rightmousedown(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Down);
        }
        #[unsafe(method(otherMouseDown:))]
        fn on_othermousedown(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Down);
        }
        #[unsafe(method(mouseUp:))]
        fn on_mouseup(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Up);
        }
        #[unsafe(method(rightMouseUp:))]
        fn on_rightmouseup(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Up);
        }
        #[unsafe(method(otherMouseUp:))]
        fn on_othermouseup(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Up);
        }
        #[unsafe(method(mouseDragged:))]
        fn on_mousedragged(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Move);
        }
        #[unsafe(method(rightMouseDragged:))]
        fn on_rightmousedragged(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Move);
        }
        #[unsafe(method(otherMouseDragged:))]
        fn on_othermousedragged(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Move);
        }
        #[unsafe(method(mouseMoved:))]
        fn on_mousemoved(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Move);
        }
        #[unsafe(method(mouseEntered:))]
        fn on_mouseentered(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Enter);
        }
        #[unsafe(method(mouseExited:))]
        fn on_mouseexited(&self, e: &NSEvent) {
            self.pointer(e, PointerPhase::Leave);
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll(&self, e: &NSEvent) {
            let precise = e.hasPreciseScrollingDeltas();
            let factor = if precise { 1. } else { plico_renderer::WHEEL_LINE_DELTA };
            self.send(UiEvent::Wheel(WheelEvent {
                position: self.position(e),
                delta_x: -e.scrollingDeltaX() * factor,
                delta_y: -e.scrollingDeltaY() * factor,
                delta_mode: if precise {
                    WheelDeltaMode::Pixel
                } else {
                    WheelDeltaMode::Line
                },
                phase: phase(e),
                modifiers: modifiers(e),
            }));
        }
        #[unsafe(method(magnifyWithEvent:))]
        fn magnify(&self, e: &NSEvent) {
            self.send(UiEvent::Gesture(GestureEvent::Pinch {
                position: Some(self.position(e)),
                delta: e.magnification(),
                phase: phase(e),
            }));
        }
        #[unsafe(method(rotateWithEvent:))]
        fn rotate(&self, e: &NSEvent) {
            self.send(UiEvent::Gesture(GestureEvent::Rotation {
                position: Some(self.position(e)),
                delta: e.rotation().into(),
                phase: phase(e),
            }));
        }
    }
    unsafe impl NSTextInputClient for View {
        #[unsafe(method(insertText:replacementRange:))]
        unsafe fn insert_text_replacement_range(&self, string: &AnyObject, _range: NSRange) {
            self.ivars().marked.borrow_mut().clear();
            self.edit(ImeEvent::Commit(plain(string)));
        }
        #[unsafe(method(doCommandBySelector:))]
        unsafe fn do_command_by_selector(&self, _selector: Sel) {}
        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        unsafe fn set_marked_text_selected_range_replacement_range(
            &self,
            string: &AnyObject,
            selected: NSRange,
            _range: NSRange,
        ) {
            let text = plain(string);
            self.ivars()
                .selection
                .set((selected.location, selected.length));
            self.ivars().marked.replace(text.clone());
            let cursor = (selected.location != NSNotFound as usize).then(|| {
                (
                    byte_at(&text, selected.location),
                    byte_at(&text, selected.location.saturating_add(selected.length)),
                )
            });
            self.edit(ImeEvent::Preedit { text, cursor });
        }
        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            let text = self.ivars().marked.take();
            if !text.is_empty() {
                self.edit(ImeEvent::Commit(text));
            }
        }
        #[unsafe(method(selectedRange))]
        fn selected_range(&self) -> NSRange {
            let state = self.ivars().ime.borrow();
            let Some(s) = state.as_ref() else {
                return missing();
            };
            let range = &s.selection_utf16;
            if NSTextInputClient::hasMarkedText(self) {
                let (location, length) = self.ivars().selection.get();
                return NSRange::new(range.start.saturating_add(location), length);
            }
            NSRange::new(range.start, range.len())
        }
        #[unsafe(method(markedRange))]
        fn marked_range(&self) -> NSRange {
            if !NSTextInputClient::hasMarkedText(self) {
                return missing();
            }
            let state = self.ivars().ime.borrow();
            let Some(s) = state.as_ref() else {
                return missing();
            };
            NSRange::new(
                s.selection_utf16.start,
                self.ivars().marked.borrow().encode_utf16().count(),
            )
        }
        #[unsafe(method(hasMarkedText))]
        fn has_marked_text(&self) -> bool {
            !self.ivars().marked.borrow().is_empty()
        }
        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        unsafe fn attributed_substring_for_proposed_range_actual_range(
            &self,
            range: NSRange,
            actual: *mut NSRange,
        ) -> Option<Retained<NSAttributedString>> {
            unsafe { self.substring(range, actual) }
        }
        #[unsafe(method_id(validAttributesForMarkedText))]
        fn valid_attributes_for_marked_text(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            NSArray::new()
        }
        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        unsafe fn first_rect_for_character_range_actual_range(
            &self,
            _range: NSRange,
            actual: *mut NSRange,
        ) -> NSRect {
            let Some(w) = self.window() else {
                return NSRect::default();
            };
            let Some([x, y, right, bottom]) = self.ivars().ime.borrow().as_ref().map(|s| s.cursor_area)
            else {
                return NSRect::default();
            };
            // SAFETY: AppKit supplies an optional writable out parameter.
            if !actual.is_null() {
                unsafe {
                    *actual = NSTextInputClient::selectedRange(self);
                }
            }
            let rect = NSRect::new(
                NSPoint::new(x, y),
                NSSize::new((right - x).max(1.), (bottom - y).max(1.)),
            );
            w.convertRectToScreen(self.convertRect_toView(rect, None))
        }
        #[unsafe(method(characterIndexForPoint:))]
        fn character_index_for_point(&self, _point: NSPoint) -> usize {
            NSNotFound as usize
        }
    }
);

fn missing() -> NSRange {
    NSRange::new(NSNotFound as usize, 0)
}
fn plain(value: &AnyObject) -> String {
    if let Some(s) = value.downcast_ref::<NSString>() {
        return s.to_string();
    }
    value
        .downcast_ref::<NSAttributedString>()
        .map(|s| s.string().to_string())
        .unwrap_or_default()
}
fn phase(e: &NSEvent) -> GesturePhase {
    let p = e.phase();
    if p.contains(NSEventPhase::Began) {
        GesturePhase::Started
    } else if p.contains(NSEventPhase::Ended) {
        GesturePhase::Ended
    } else if p.contains(NSEventPhase::Cancelled) {
        GesturePhase::Cancelled
    } else {
        GesturePhase::Changed
    }
}
fn modifiers(e: &NSEvent) -> Modifiers {
    let flags = e.modifierFlags();
    let mut m = Modifiers::empty();
    m.set(
        Modifiers::META,
        flags.contains(NSEventModifierFlags::Command),
    );
    m.set(
        Modifiers::CONTROL,
        flags.contains(NSEventModifierFlags::Control),
    );
    m.set(
        Modifiers::SHIFT,
        flags.contains(NSEventModifierFlags::Shift),
    );
    m.set(Modifiers::ALT, flags.contains(NSEventModifierFlags::Option));
    m
}
impl View {
    unsafe fn substring(
        &self,
        range: NSRange,
        actual: *mut NSRange,
    ) -> Option<Retained<NSAttributedString>> {
        let state = self.ivars().ime.borrow();
        let s = state.as_ref()?;
        let doc = document(
            &s.surrounding_text,
            s.surrounding_anchor,
            s.surrounding_cursor,
            &self.ivars().marked.borrow(),
        );
        let start = byte_at(&doc, range.location);
        if start >= doc.len() {
            return None;
        }
        let end = byte_at(&doc, range.location.checked_add(range.length)?);
        let text = &doc[start..end];
        // SAFETY: AppKit supplies an optional writable out parameter.
        if !actual.is_null() {
            unsafe {
                *actual = NSRange::new(
                    doc[..start].encode_utf16().count(),
                    text.encode_utf16().count(),
                );
            }
        }
        Some(NSAttributedString::from_nsstring(&NSString::from_str(text)))
    }
    pub fn create(mtm: MainThreadMarker, rect: NSRect) -> Retained<Self> {
        let obj = Self::alloc(mtm).set_ivars(Inbox::default());
        // SAFETY: initialize the NSView superclass after installing all ivars.
        let view: Retained<View> = unsafe { msg_send![super(obj), initWithFrame: rect] };
        view.setWantsLayer(true);
        let opts = NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::InVisibleRect
            | NSTrackingAreaOptions::ActiveInKeyWindow;
        // SAFETY: owner implements the tracking callbacks and owns the tracking area.
        let tracker = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                rect,
                opts,
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&tracker);
        view
    }
    fn send(&self, event: UiEvent) {
        self.ivars().events.borrow_mut().push(event);
    }
    fn edit(&self, event: ImeEvent) {
        if let Some(state) = self.ivars().ime.borrow().as_ref() {
            self.ivars().events.borrow_mut().0.push(WindowEvent {
                seat: 0,
                stamp: InputStamp::ImeClient(state.client_id),
                event: UiEvent::Ime(event),
            });
        }
    }
    fn position(&self, e: &NSEvent) -> Point {
        let p = self.convertPoint_fromView(e.locationInWindow(), None);
        Point { x: p.x, y: p.y }
    }
    fn pointer(&self, e: &NSEvent, phase: PointerPhase) {
        self.ivars().inside.set(phase != PointerPhase::Leave);
        let button = matches!(phase, PointerPhase::Down | PointerPhase::Up).then(|| {
            match e.buttonNumber() {
                0 => PointerButton::Primary,
                1 => PointerButton::Secondary,
                2 => PointerButton::Auxiliary,
                n => PointerButton::Other(n as u16),
            }
        });
        let bits = NSEvent::pressedMouseButtons() as u32;
        let buttons = (bits & !6) | ((bits & 2) << 1) | ((bits & 4) >> 1);
        self.send(UiEvent::Pointer(PointerEvent {
            phase,
            position: self.position(e),
            button,
            buttons,
            modifiers: modifiers(e),
            properties: PointerProperties {
                pointer_type: PointerType::Mouse,
                primary: true,
                ..Default::default()
            },
        }));
    }
    fn key(&self, e: &NSEvent, phase: KeyPhase) {
        let mods = modifiers(e);
        let logical = match e.keyCode() {
            36 | 76 => "Enter",
            48 => "Tab",
            49 => "Space",
            51 => "Backspace",
            53 => "Escape",
            115 => "Home",
            116 => "PageUp",
            117 => "Delete",
            119 => "End",
            121 => "PageDown",
            123 => "ArrowLeft",
            124 => "ArrowRight",
            125 => "ArrowDown",
            126 => "ArrowUp",
            _ => "",
        };
        let name = if logical.is_empty() {
            e.charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default()
        } else {
            logical.into()
        };
        let mut key = KeyEvent::logical(phase, name, mods);
        key.repeat = phase == KeyPhase::Down && e.isARepeat();
        let compose = self.ivars().ime.borrow().is_some()
            && !mods.intersects(Modifiers::META | Modifiers::CONTROL);
        let marked = NSTextInputClient::hasMarkedText(self);
        if phase == KeyPhase::Down && compose {
            let before = self.ivars().events.borrow().0.len();
            self.interpretKeyEvents(&NSArray::from_slice(&[e]));
            if marked
                || NSTextInputClient::hasMarkedText(self)
                || self.ivars().events.borrow().0.len() != before
            {
                return;
            }
        }
        self.send(UiEvent::Key(key));
        if !compose
            && phase == KeyPhase::Down
            && !mods.intersects(Modifiers::META | Modifiers::CONTROL)
            && let Some(s) = e.characters()
        {
            let text = s.to_string();
            if !text.is_empty()
                && !text
                    .chars()
                    .any(|c| c.is_control() || ('\u{f700}'..='\u{f8ff}').contains(&c))
            {
                self.send(UiEvent::TextInput(text));
            }
        }
    }
    pub fn sync(&self, host: &mut dyn Host) {
        let next = host.native_ime_state();
        let old = self.ivars().ime.replace(next);
        let changed = old.as_ref().map(|s| s.client_id)
            != self.ivars().ime.borrow().as_ref().map(|s| s.client_id);
        if changed {
            self.ivars().marked.borrow_mut().clear();
            if let Some(context) = self.inputContext() {
                context.discardMarkedText();
            }
        }
        if self.ivars().ime.borrow().is_some()
            && let Some(context) = self.inputContext()
        {
            context.invalidateCharacterCoordinates();
        }
        if self.ivars().inside.get() {
            match host.native_pointer_cursor() {
                CursorStyle::Text => NSCursor::IBeamCursor(),
                CursorStyle::Pointer => NSCursor::pointingHandCursor(),
                CursorStyle::Crosshair => NSCursor::crosshairCursor(),
                CursorStyle::Grab => NSCursor::openHandCursor(),
                CursorStyle::Grabbing => NSCursor::closedHandCursor(),
                CursorStyle::NotAllowed => NSCursor::operationNotAllowedCursor(),
                _ => NSCursor::arrowCursor(),
            }
            .set();
        }
    }
}
pub(super) fn clipboard(host: &mut dyn Host, request: ClipboardRequest) {
    let clipboard = NSPasteboard::generalPasteboard();
    // SAFETY: AppKit's plain string type is a process-lifetime constant.
    let ty = unsafe { NSPasteboardTypeString };
    let text = match request {
        ClipboardRequest::Write(text) => Some(text),
        ClipboardRequest::WriteContent(c) => c.text,
        ClipboardRequest::Read | ClipboardRequest::ReadIncludingEmpty => {
            let value = clipboard.stringForType(ty);
            if value.is_some() || request == ClipboardRequest::ReadIncludingEmpty {
                host.dispatch(UiEvent::Paste(
                    value.map(|v| v.to_string()).unwrap_or_default(),
                ));
            }
            None
        }
    };
    if let Some(text) = text {
        clipboard.clearContents();
        clipboard.setString_forType(&NSString::from_str(&text), ty);
    }
}
