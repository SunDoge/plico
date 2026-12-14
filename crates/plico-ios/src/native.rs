//! UIKit objects live on the event-loop thread. UIKit can call delegates while
//! we update the view, so callbacks enqueue work rather than borrowing the tree.
use crate::accessibility::Elements;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::ProtocolObject, sel,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSString,
};
use objc2_ui_kit::*;
use plico_renderer::{
    BackGesture, ImeEvent, ImeState, SemanticAction, WakeCallback, WidgetImePurpose,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use winit::window::Window;

pub(super) enum Action {
    Edit(u64, ImeEvent),
    Key(u64, &'static str),
    Access(SemanticAction),
    Back(BackGesture),
    RefreshMetrics,
    CommitBack,
}

#[derive(Clone)]
pub(super) struct Inbox {
    actions: Rc<RefCell<Vec<Action>>>,
    wake: WakeCallback,
}
impl Inbox {
    pub fn send(&self, action: Action) {
        self.actions.borrow_mut().push(action);
        (self.wake)();
    }
}

struct State {
    inbox: Inbox,
    client: Cell<Option<u64>>,
    multiline: Cell<bool>,
    updating: Cell<bool>,
}

// Maintain a single non-document character so UIKit reports a backspace even
// when there is no marked text. The actual document stays in the Plico editor.
const PREFIX: &str = "\u{200b}";

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PlicoInputDelegate"]
    #[ivars = State]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl UIScrollViewDelegate for Delegate {}
    unsafe impl UITextViewDelegate for Delegate {
        #[unsafe(method(textViewDidChange:))]
        fn changed(&self, editor: &UITextView) {
            self.handle_changed(editor);
        }
    }
    impl Delegate {
        #[unsafe(method(metricsChanged:))]
        fn metrics_changed(&self, _notification: &NSNotification) {
            self.ivars().inbox.send(Action::RefreshMetrics);
        }

        #[unsafe(method(edge:))]
        fn edge(&self, edge: &UIScreenEdgePanGestureRecognizer) {
            self.handle_edge(edge);
        }
    }
);

impl Delegate {
    fn handle_changed(&self, editor: &UITextView) {
        let state = self.ivars();
        let Some(client) = state.client.get() else {
            return;
        };
        if state.updating.get() {
            return;
        }
        let raw = editor.text().to_string();
        let text = raw.strip_prefix(PREFIX).unwrap_or(&raw);
        if editor.markedTextRange().is_some() {
            let selection = editor.selectedTextRange();
            let offset = |n: usize| {
                let units = n.saturating_sub(usize::from(raw.starts_with(PREFIX)));
                let mut consumed = 0;
                text.chars()
                    .take_while(|ch| {
                        consumed += ch.len_utf16();
                        consumed <= units
                    })
                    .map(char::len_utf8)
                    .sum()
            };
            let cursor = selection.map(|range| {
                let start = editor.beginningOfDocument();
                let pos =
                    |p| offset(editor.offsetFromPosition_toPosition(&start, p).max(0) as usize);
                (pos(&range.start()), pos(&range.end()))
            });
            state.inbox.send(Action::Edit(
                client,
                ImeEvent::Preedit {
                    text: text.to_owned(),
                    cursor,
                },
            ));
            return;
        }
        let action = match text {
            "" if raw.is_empty() => Action::Key(client, "Backspace"),
            "" => Action::Edit(
                client,
                ImeEvent::Preedit {
                    text: String::new(),
                    cursor: None,
                },
            ),
            "\n" if !state.multiline.get() => Action::Key(client, "Enter"),
            _ => Action::Edit(client, ImeEvent::Commit(text.to_owned())),
        };
        state.inbox.send(action);
        self.reset(editor);
    }
    fn handle_edge(&self, edge: &UIScreenEdgePanGestureRecognizer) {
        let Some(view) = edge.view() else { return };
        let dx = edge.translationInView(Some(&view)).x;
        let progress = (dx / view.bounds().size.width.max(1.)).clamp(0., 1.) as f32;
        let action = match edge.state() {
            UIGestureRecognizerState::Began => Action::Back(BackGesture::Started),
            UIGestureRecognizerState::Changed => Action::Back(BackGesture::Progress(progress)),
            UIGestureRecognizerState::Ended
                if progress >= 0.4 || edge.velocityInView(Some(&view)).x > 600. =>
            {
                Action::CommitBack
            }
            UIGestureRecognizerState::Ended | UIGestureRecognizerState::Cancelled => {
                Action::Back(BackGesture::Cancelled)
            }
            _ => return,
        };
        self.ivars().inbox.send(action);
    }
    fn reset(&self, editor: &UITextView) {
        self.ivars().updating.set(true);
        editor.setText(Some(&NSString::from_str(PREFIX)));
        let end = editor.endOfDocument();
        editor.setSelectedTextRange(
            editor
                .textRangeFromPosition_toPosition(&end, &end)
                .as_deref(),
        );
        self.ivars().updating.set(false);
    }
}

pub(super) struct Native {
    pub view: Retained<UIView>,
    pub elements: Elements,
    delegate: Retained<Delegate>,
    editor: Retained<UITextView>,
    edge: Retained<UIScreenEdgePanGestureRecognizer>,
}

// UITextView dynamically forwards UITextInputTraits selectors, which
// objc2 cannot validate via class_getInstanceMethod in debug builds.
macro_rules! set_trait {
    ($editor:expr, $selector:ident, $ty:ty, $value:expr $(,)?) => {{
        // SAFETY: these UIKit setters take one scalar or object argument with the
        // indicated ABI and return void. Use normal ObjC forwarding here.
        unsafe {
            let send: unsafe extern "C-unwind" fn(&UITextView, objc2::runtime::Sel, $ty) =
                std::mem::transmute(objc2::ffi::objc_msgSend as *const ());
            send($editor, sel!($selector:), $value);
        }
    }};
}

impl Native {
    pub fn new(window: &dyn Window, wake: WakeCallback) -> Self {
        let mtm = MainThreadMarker::new().expect("UIKit main thread");
        let RawWindowHandle::UiKit(handle) = window.window_handle().expect("UIKit handle").as_raw()
        else {
            unreachable!()
        };
        // SAFETY: winit supplies a live UIView on the main thread. Retain it
        // until the delegate and attached native objects have been detached.
        let view = unsafe { Retained::retain(handle.ui_view.cast::<UIView>().as_ptr()) }.unwrap();
        let inbox = Inbox {
            actions: Default::default(),
            wake,
        };
        let obj = Delegate::alloc(mtm).set_ivars(State {
            inbox: inbox.clone(),
            client: Cell::new(None),
            multiline: Cell::new(false),
            updating: Cell::new(false),
        });
        // SAFETY: Delegate has NSObject's designated initializer.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(obj), init] };
        // SAFETY: UIKit delivers these notifications on the main thread.
        // The observer lives until unregistered in Drop.
        unsafe {
            let center = NSNotificationCenter::defaultCenter();
            for name in [
                UIKeyboardDidChangeFrameNotification,
                UIKeyboardDidShowNotification,
                UIKeyboardDidHideNotification,
                UIAccessibilityReduceMotionStatusDidChangeNotification,
                UIAccessibilityReduceTransparencyStatusDidChangeNotification,
                UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
            ] {
                center.addObserver_selector_name_object(
                    &delegate,
                    sel!(metricsChanged:),
                    Some(name),
                    None,
                );
            }
        }
        let editor = UITextView::new(mtm);
        editor.setAlpha(0.);
        editor.setAccessibilityElementsHidden(true, mtm);
        set_trait!(
            &editor,
            setAutocapitalizationType,
            isize,
            UITextAutocapitalizationType::None.0,
        );
        // SAFETY: delegate is retained through teardown and implements the protocol.
        unsafe { editor.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        view.addSubview(&editor);
        let edge = UIScreenEdgePanGestureRecognizer::new(mtm);
        edge.setEdges(UIRectEdge::Left);
        // SAFETY: edge: takes this recognizer and the delegate outlives registration.
        unsafe { edge.addTarget_action(&delegate, sel!(edge:)) };
        view.addGestureRecognizer(&edge);
        Self {
            view,
            delegate,
            editor,
            edge,
            elements: Elements::new(inbox),
        }
    }

    pub fn keyboard_inset(&self) -> f32 {
        let frame = self.view.keyboardLayoutGuide().layoutFrame();
        frame.size.height as f32
    }

    pub fn drain(&self) -> Vec<Action> {
        self.delegate.ivars().inbox.actions.take()
    }

    pub fn sync(&self, state: Option<ImeState>) {
        let ivars = self.delegate.ivars();
        let client = state.as_ref().map(|s| s.client_id);
        let changed = ivars.client.get() != client;
        if changed {
            ivars.client.set(None);
            self.editor.resignFirstResponder();
        }
        let Some(state) = state else {
            // UIKit may transfer first responder to WinitUIView, which itself
            // implements UIKeyInput and would keep the keyboard on screen.
            if self.view.isFirstResponder() {
                self.view.resignFirstResponder();
            }
            return;
        };
        let [x, y, _, bottom] = state.cursor_area;
        self.editor.setFrame(CGRect::new(
            CGPoint::new(x, y),
            CGSize::new(2., (bottom - y).max(1.)),
        ));
        if !changed {
            return;
        }
        use WidgetImePurpose::*;
        // UITextContentType is an NSString pointer. Clear the hint when this
        // shared native editor switches back to a regular input.
        set_trait!(
            &self.editor,
            setTextContentType,
            *const UITextContentType,
            if matches!(state.purpose, OneTimeCode { .. }) {
                UITextContentTypeOneTimeCode
            } else {
                std::ptr::null()
            },
        );
        set_trait!(
            &self.editor,
            setSecureTextEntry,
            objc2::runtime::Bool,
            matches!(state.purpose, Password | Pin).into(),
        );
        set_trait!(
            &self.editor,
            setKeyboardType,
            isize,
            (match state.purpose {
                Number => UIKeyboardType::NumbersAndPunctuation,
                Pin | OneTimeCode { numeric: true } => UIKeyboardType::NumberPad,
                Phone => UIKeyboardType::PhonePad,
                Email => UIKeyboardType::EmailAddress,
                Url => UIKeyboardType::URL,
                _ => UIKeyboardType::Default,
            })
            .0,
        );
        set_trait!(
            &self.editor,
            setAutocorrectionType,
            isize,
            (if state.completion {
                UITextAutocorrectionType::Default
            } else {
                UITextAutocorrectionType::No
            })
            .0,
        );
        set_trait!(
            &self.editor,
            setSpellCheckingType,
            isize,
            (if state.spellcheck {
                UITextSpellCheckingType::Default
            } else {
                UITextSpellCheckingType::No
            })
            .0,
        );
        ivars.multiline.set(state.multiline);
        self.delegate.reset(&self.editor);
        ivars.client.set(client);
        self.editor.becomeFirstResponder();
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        self.delegate.ivars().client.set(None);
        // SAFETY: unregister the same delegate used during initialization.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(&self.delegate) };
        // SAFETY: clear the weak delegate before releasing its owner.
        unsafe { self.editor.setDelegate(None) };
        self.editor.resignFirstResponder();
        self.editor.removeFromSuperview();
        self.view.removeGestureRecognizer(&self.edge);
        self.elements.clear(&self.view);
    }
}
