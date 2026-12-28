//! Bridge the toplevel's text-input session into WebKit's offscreen view.
use super::*;
use gtk::glib::{
    self, gobject_ffi as gobject,
    translate::{FromGlib, FromGlibPtrBorrow, IntoGlib},
};
use plico_renderer::preedit::{PreeditSpan, PreeditStyle};
use plico_renderer::{ImeEvent, ImeState, WidgetImePurpose};
use std::{cell::RefCell, ffi::c_char, sync::OnceLock};
use webkit2gtk::{InputMethodContext, InputMethodContextExt, InputPurpose, ffi};

type Context = *mut ffi::WebKitInputMethodContext;
const STATE: &str = "plico-input-method";

#[derive(Default, Clone)]
pub(super) struct Snapshots(Arc<Mutex<HashMap<EmbeddedViewKey, ImeState>>>);
impl Snapshots {
    pub(super) fn get(&self, key: EmbeddedViewKey) -> Option<ImeState> {
        self.0.lock().unwrap().get(&key).cloned()
    }
}

struct State {
    browser: glib::WeakRef<webkit2gtk::WebView>,
    key: EmbeddedViewKey,
    snapshots: Snapshots,
    wake: WakeCallback,
    edit: RefCell<Edit>,
}

#[derive(Default)]
struct Edit {
    client: Option<u64>,
    cursor: [i32; 4],
    text: String,
    caret: usize,
    anchor: usize,
    preedit_disabled: bool,
    preedit: Preedit,
}

#[derive(Default, PartialEq, Eq)]
struct Preedit {
    text: String,
    cursor: u32,
    underlines: Vec<Underline>,
}

#[derive(Debug, PartialEq, Eq)]
struct Underline {
    start: u32,
    end: u32,
    style: PreeditStyle,
}

impl Preedit {
    fn new(text: String, cursor: Option<(usize, usize)>, spans: Vec<PreeditSpan>) -> Self {
        let utf16 = |prefix: &str| prefix.encode_utf16().count() as u32;
        let cursor = utf16(cursor.and_then(|(_, end)| text.get(..end)).unwrap_or(&text));
        let mut underlines: Vec<_> = spans
            .into_iter()
            .filter(|span| span.valid_for(&text))
            .map(|span| Underline {
                start: utf16(&text[..span.range.start]),
                end: utf16(&text[..span.range.end]),
                style: span.style,
            })
            .collect();
        underlines.sort_by_key(|span| span.start);
        Self {
            text: text.replace('\0', "�"),
            cursor,
            underlines,
        }
    }
}

pub(super) struct Ime(InputMethodContext);
impl Ime {
    pub(super) fn attach(
        browser: &webkit2gtk::WebView,
        key: EmbeddedViewKey,
        snapshots: Snapshots,
        wake: WakeCallback,
    ) -> Self {
        let ctx = glib::Object::with_type(context_type())
            .downcast::<InputMethodContext>()
            .expect("PlicoInputMethodContext derives from the WebKit input context");
        // SAFETY: this key is private to the subclass and always stores State.
        unsafe {
            ctx.set_data(
                STATE,
                State {
                    browser: browser.downgrade(),
                    key,
                    snapshots,
                    wake,
                    edit: Default::default(),
                },
            );
        }
        ctx.connect_notify_local(Some("input-purpose"), |ctx, _| {
            with_state(ctx, |state| publish(ctx, state))
        });
        ctx.connect_notify_local(Some("input-hints"), |ctx, _| {
            with_state(ctx, |state| publish(ctx, state))
        });
        browser.set_input_method_context(Some(&ctx));
        Self(ctx)
    }

    pub(super) fn input(&self, event: ImeEvent, client: Option<u64>) {
        let ctx = &self.0;
        with_state(ctx, |state| {
            // Focus can change on the GTK thread while an edit is in transit.
            if client.is_some_and(|id| state.edit.borrow().client != Some(id)) {
                return;
            }
            match event {
                ImeEvent::Enabled => {}
                ImeEvent::Disabled => preedit(ctx, state, Preedit::default()),
                ImeEvent::Preedit { text, cursor } => {
                    preedit(ctx, state, Preedit::new(text, cursor, Vec::new()));
                }
                ImeEvent::StyledPreedit {
                    text,
                    cursor,
                    spans,
                } => {
                    preedit(ctx, state, Preedit::new(text, cursor, spans));
                }
                ImeEvent::Commit(text) => {
                    if !text.contains('\0') {
                        ctx.emit_by_name::<()>("committed", &[&text]);
                    }
                    preedit(ctx, state, Preedit::default());
                }
                ImeEvent::CommitWithSelection { text, .. } => {
                    if !text.is_empty() && !text.contains('\0') {
                        ctx.emit_by_name::<()>("committed", &[&text]);
                    }
                    preedit(ctx, state, Preedit::default());
                }
                ImeEvent::DeleteSurrounding {
                    before_bytes,
                    after_bytes,
                } => {
                    if let (Ok(before), Some(length)) = (
                        isize::try_from(before_bytes),
                        before_bytes.checked_add(after_bytes),
                    ) {
                        delete(ctx, state, -before, length);
                    }
                }
                // Wayland text-input never produces absolute AppKit selections.
                ImeEvent::SelectRange(_) => {}
                ImeEvent::DeleteRange { offset, length } => delete(ctx, state, offset, length),
            }
        });
    }

    pub(super) fn blur(&self) {
        with_state(&self.0, |state| clear(&self.0, state));
    }
}

fn delete(ctx: &InputMethodContext, state: &State, offset: isize, length: usize) {
    let range = {
        let edit = state.edit.borrow();
        // WebKit's delete-surrounding uses UTF-16 relative to the start of
        // the selection (WebKit bug 327412). Wayland uses UTF-8 at the caret.
        let origin = edit.caret.min(edit.anchor);
        edit.caret.checked_add_signed(offset).and_then(|start| {
            let end = start.checked_add(length)?;
            let count = u32::try_from(edit.text.get(start..end)?.encode_utf16().count()).ok()?;
            let from = start.min(origin);
            let to = start.max(origin);
            let distance = i32::try_from(edit.text.get(from..to)?.encode_utf16().count()).ok()?;
            let offset = if start < origin { -distance } else { distance };
            Some((offset, count))
        })
    };
    if let Some((offset, count)) = range {
        ctx.emit_by_name::<()>("delete-surrounding", &[&offset, &count]);
    }
}

fn context_type() -> glib::Type {
    static TYPE: OnceLock<glib::Type> = OnceLock::new();
    *TYPE.get_or_init(|| {
        // SAFETY: the subclass has the parent's instance/class layout and
        // overrides only vfuncs with WebKit's declared signatures.
        unsafe {
            let parent = InputMethodContext::static_type().into_glib();
            let mut query = std::mem::zeroed();
            gobject::g_type_query(parent, &mut query);
            glib::Type::from_glib(gobject::g_type_register_static_simple(
                parent,
                c"PlicoInputMethodContext".as_ptr(),
                query.class_size,
                Some(class_init),
                query.instance_size,
                None,
                0,
            ))
        }
    })
}

unsafe extern "C" fn class_init(class: glib::ffi::gpointer, _: glib::ffi::gpointer) {
    // SAFETY: GObject passes a valid instance of the registered class.
    let class = unsafe { &mut *class.cast::<ffi::WebKitInputMethodContextClass>() };
    class.notify_focus_in = Some(focus_in);
    class.notify_focus_out = Some(focus_out);
    class.notify_cursor_area = Some(cursor);
    class.notify_surrounding = Some(surrounding);
    class.get_preedit = Some(get_preedit);
    class.reset = Some(reset);
    class.set_enable_preedit = Some(enable_preedit);
    class.filter_key_event = Some(filter_key);
}

fn with_state(ctx: &InputMethodContext, f: impl FnOnce(&State)) {
    // SAFETY: State is installed once during construction and lives with ctx.
    if let Some(state) = unsafe { ctx.data::<State>(STATE) } {
        f(unsafe { state.as_ref() });
    }
}

fn callback(ctx: Context, f: impl FnOnce(&InputMethodContext, &State)) {
    // SAFETY: WebKit supplies a live context for the duration of each vfunc.
    let ctx = unsafe { InputMethodContext::from_glib_borrow(ctx) };
    with_state(&ctx, |state| f(&ctx, state));
}

unsafe extern "C" fn focus_in(ctx: Context) {
    callback(ctx, |ctx, state| {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1 << 63);
        state.edit.borrow_mut().client = Some(NEXT.fetch_add(1, Ordering::Relaxed));
        publish(ctx, state);
    });
}
unsafe extern "C" fn focus_out(ctx: Context) {
    callback(ctx, clear);
}
fn clear(ctx: &InputMethodContext, state: &State) {
    state.edit.borrow_mut().client = None;
    state.edit.borrow_mut().text.clear();
    publish(ctx, state);
    preedit(ctx, state, Preedit::default());
}
unsafe extern "C" fn cursor(ctx: Context, x: i32, y: i32, w: i32, h: i32) {
    callback(ctx, |ctx, state| {
        state.edit.borrow_mut().cursor = [x, y, w, h];
        publish(ctx, state);
    });
}
unsafe extern "C" fn surrounding(
    ctx: Context,
    text: *const c_char,
    len: u32,
    caret: u32,
    anchor: u32,
) {
    callback(ctx, |ctx, state| {
        {
            let mut edit = state.edit.borrow_mut();
            edit.text.clear();
            if !text.is_null() && ctx.input_purpose() != InputPurpose::Password {
                // SAFETY: WebKit passes len readable UTF-8 bytes for this call.
                let bytes = unsafe { std::slice::from_raw_parts(text.cast(), len as usize) };
                if let Ok(text) = std::str::from_utf8(bytes) {
                    edit.text.push_str(text);
                }
            }
            edit.caret = (caret as usize).min(edit.text.len());
            edit.anchor = (anchor as usize).min(edit.text.len());
        }
        publish(ctx, state);
    });
}
unsafe extern "C" fn get_preedit(
    ctx: Context,
    text: *mut *mut c_char,
    underlines: *mut *mut glib::ffi::GList,
    cursor: *mut u32,
) {
    callback(ctx, |_, state| {
        let edit = state.edit.borrow();
        // SAFETY: optional arguments point to out parameters owned by WebKit.
        unsafe {
            let preedit = &edit.preedit;
            if !text.is_null() {
                *text = glib::ffi::g_strndup(preedit.text.as_ptr().cast(), preedit.text.len());
            }
            if !underlines.is_null() {
                let mut list = std::ptr::null_mut();
                for span in preedit.underlines.iter().rev() {
                    let end = if span.style == PreeditStyle::None {
                        span.start
                    } else {
                        span.end
                    };
                    let underline = ffi::webkit_input_method_underline_new(span.start, end);
                    // A null list asks WebKit to underline the entire composition.
                    // An empty range explicitly opts out for an unstyled span.
                    if span.style == PreeditStyle::Incorrect {
                        let rgba = gdk::ffi::GdkRGBA {
                            red: 0.86,
                            green: 0.29,
                            blue: 0.29,
                            alpha: 1.,
                        };
                        ffi::webkit_input_method_underline_set_color(underline, &rgba);
                    }
                    list = glib::ffi::g_list_prepend(list, underline.cast());
                }
                *underlines = list;
            }
            if !cursor.is_null() {
                *cursor = preedit.cursor;
            }
        }
    });
}
unsafe extern "C" fn reset(ctx: Context) {
    callback(ctx, |ctx, state| preedit(ctx, state, Preedit::default()));
}
unsafe extern "C" fn enable_preedit(ctx: Context, enabled: glib::ffi::gboolean) {
    callback(ctx, |ctx, state| {
        state.edit.borrow_mut().preedit_disabled = enabled == 0;
        if enabled == 0 {
            preedit(ctx, state, Preedit::default());
        }
    });
}
unsafe extern "C" fn filter_key(_: Context, _: *mut gdk::ffi::GdkEventKey) -> glib::ffi::gboolean {
    0
}

fn preedit(ctx: &InputMethodContext, state: &State, value: Preedit) {
    let active = !value.text.is_empty();
    let (was_active, same_text) = {
        let mut edit = state.edit.borrow_mut();
        let was_active = !edit.preedit.text.is_empty();
        if (active && edit.preedit_disabled) || edit.preedit == value {
            return;
        }
        let same_text = edit.preedit.text == value.text;
        edit.preedit = value;
        (was_active, same_text)
    };
    // WebKitGTK through 2.54 deduplicates preedit changes by text alone.
    // Reset its filter cache without sending preedit-finished or committing.
    // SAFETY: These functions only read the linked WebKitGTK version.
    let reset_filter = active
        && same_text
        && unsafe { ffi::webkit_get_major_version() == 2 && ffi::webkit_get_minor_version() <= 54 };
    if active && (!was_active || reset_filter) {
        ctx.emit_by_name::<()>("preedit-started", &[]);
    }
    if active || was_active {
        ctx.emit_by_name::<()>("preedit-changed", &[]);
    }
    if !active && was_active {
        ctx.emit_by_name::<()>("preedit-finished", &[]);
    }
    publish(ctx, state);
}

fn publish(ctx: &InputMethodContext, state: &State) {
    let mut edit = state.edit.borrow_mut();
    let purpose = match ctx.input_purpose() {
        InputPurpose::Password => {
            edit.text.clear();
            edit.caret = 0;
            edit.anchor = 0;
            WidgetImePurpose::Password
        }
        InputPurpose::Digits | InputPurpose::Number => WidgetImePurpose::Number,
        InputPurpose::Phone => WidgetImePurpose::Phone,
        InputPurpose::Email => WidgetImePurpose::Email,
        InputPurpose::Url => WidgetImePurpose::Url,
        _ => WidgetImePurpose::Normal,
    };
    let snapshot = edit
        .client
        .zip(state.browser.upgrade())
        .map(|(client_id, browser)| {
            let [x, y, w, h] = edit.cursor.map(f64::from);
            let width = f64::from(browser.allocated_width().max(1));
            let height = f64::from(browser.allocated_height().max(1));
            let utf16 = |n| {
                edit.text
                    .get(..n)
                    .map_or(0, |part| part.encode_utf16().count())
            };
            let caret = utf16(edit.caret);
            let anchor = utf16(edit.anchor);
            let start = caret.min(anchor);
            let marked_range_utf16 = (!edit.preedit.text.is_empty())
                .then(|| start..start + edit.preedit.text.encode_utf16().count());
            ImeState {
                client_id,
                cursor_area: [x / width, y / height, (x + w) / width, (y + h) / height],
                input: plico_renderer::TextInputSnapshot {
                    surrounding_text: edit.text.clone(),
                    surrounding_cursor: edit.caret,
                    surrounding_anchor: edit.anchor,
                    selection_utf16: caret.min(anchor)..caret.max(anchor),
                    selection_reversed: caret < anchor,
                    marked_range_utf16,
                    purpose,
                    spellcheck: ctx
                        .input_hints()
                        .contains(webkit2gtk::InputHints::SPELLCHECK),
                    ..Default::default()
                },
            }
        });
    let mut snapshots = state.snapshots.0.lock().unwrap();
    if snapshots.get(&state.key) == snapshot.as_ref() {
        return;
    }
    if let Some(snapshot) = snapshot {
        snapshots.insert(state.key, snapshot);
    } else {
        snapshots.remove(&state.key);
    }
    drop(snapshots);
    (state.wake)();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_context() -> InputMethodContext {
        let ctx = glib::Object::with_type(context_type())
            .downcast::<InputMethodContext>()
            .unwrap();
        // SAFETY: install the same state as Ime::attach, without a browser.
        unsafe {
            ctx.set_data(
                STATE,
                State {
                    browser: glib::WeakRef::new(),
                    key: EmbeddedViewKey::from_parts(1, 1).unwrap(),
                    snapshots: Snapshots::default(),
                    wake: Arc::new(|| {}),
                    edit: Default::default(),
                },
            );
        }
        ctx
    }

    #[test]
    fn queued_ime_events_do_not_reach_a_replacement_webkit_client() {
        let ctx = input_context();
        let committed = Rc::new(RefCell::new(Vec::new()));
        let log = committed.clone();
        ctx.connect_committed(move |_, text| log.borrow_mut().push(text.to_owned()));
        let ime = Ime(ctx.clone());
        let client = || {
            let mut id = None;
            with_state(&ctx, |state| id = state.edit.borrow().client);
            id
        };
        ctx.notify_focus_in();
        let first = client().unwrap();
        ctx.notify_focus_out();
        ime.input(ImeEvent::Commit("blurred".into()), Some(first));

        ctx.notify_focus_in();
        let second = client().unwrap();
        assert_ne!(first, second);
        ime.input(
            ImeEvent::Preedit {
                text: "new".into(),
                cursor: None,
            },
            Some(second),
        );
        ime.input(
            ImeEvent::Preedit {
                text: "stale preedit".into(),
                cursor: None,
            },
            Some(first),
        );
        ime.input(ImeEvent::Commit("stale".into()), Some(first));
        ime.input(ImeEvent::Disabled, Some(first));
        with_state(&ctx, |state| {
            assert_eq!(state.edit.borrow().preedit.text, "new")
        });
        ime.input(ImeEvent::Disabled, Some(second));
        with_state(&ctx, |state| {
            assert!(state.edit.borrow().preedit.text.is_empty())
        });
        ime.input(ImeEvent::Commit("current".into()), Some(second));
        assert_eq!(*committed.borrow(), ["current"]);
    }

    #[test]
    fn webkit_can_disable_composition_feedback_without_losing_commits() {
        use glib::translate::{ToGlibPtr, from_glib_full};

        let ctx = input_context();
        ctx.notify_focus_in();
        let finished = Rc::new(std::cell::Cell::new(0));
        let count = finished.clone();
        ctx.connect_preedit_finished(move |_| count.set(count.get() + 1));
        let committed = Rc::new(RefCell::new(Vec::new()));
        let received = committed.clone();
        ctx.connect_committed(move |_, text| received.borrow_mut().push(text.to_owned()));
        let ime = Ime(ctx.clone());
        let composition = || -> glib::GString {
            let mut text = std::ptr::null_mut();
            // SAFETY: pass a live context and take ownership of the returned string.
            unsafe {
                ffi::webkit_input_method_context_get_preedit(
                    ctx.to_glib_none().0,
                    &mut text,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                from_glib_full(text)
            }
        };
        let compose = || {
            ime.input(
                ImeEvent::Preedit {
                    text: "ni".into(),
                    cursor: Some((2, 2)),
                },
                None,
            );
        };
        compose();
        assert_eq!(composition().as_str(), "ni");
        ctx.set_enable_preedit(false);
        compose();
        assert!(composition().is_empty());
        assert_eq!(finished.get(), 1);
        ime.input(ImeEvent::Commit("你".into()), None);
        assert_eq!(*committed.borrow(), ["你"]);
        ctx.set_enable_preedit(true);
        compose();
        assert_eq!(composition().as_str(), "ni");
    }

    #[test]
    fn webkit_deletes_utf16_units_from_the_start_of_the_selection() {
        let ctx = input_context();
        ctx.notify_focus_in();
        let requested = Rc::new(RefCell::new(Vec::new()));
        let received = requested.clone();
        ctx.connect_delete_surrounding(move |_, offset, count| {
            received.borrow_mut().push((offset, count));
        });
        let ime = Ime(ctx.clone());

        ctx.notify_surrounding("a😀éz", 5, 5);
        ime.input(
            ImeEvent::DeleteSurrounding {
                before_bytes: 4,
                after_bytes: 0,
            },
            None,
        );
        // Reject a request whose byte range splits the emoji.
        ime.input(
            ImeEvent::DeleteRange {
                offset: -1,
                length: 1,
            },
            None,
        );
        ctx.notify_surrounding("a😀éz", 7, 1);
        ime.input(
            ImeEvent::DeleteRange {
                offset: -6,
                length: 4,
            },
            None,
        );
        ctx.notify_surrounding("a😀éz", 1, 7);
        ime.input(
            ImeEvent::DeleteRange {
                offset: 4,
                length: 2,
            },
            None,
        );
        assert_eq!(*requested.borrow(), [(-2, 2), (0, 2), (2, 1)]);
    }

    #[test]
    #[ignore = "requires an isolated GTK Wayland display and WebKit web process"]
    fn webkit_deletes_emoji_in_a_live_webview() {
        use std::time::{Duration, Instant};

        gtk::init().unwrap();
        let browser = webkit2gtk::WebView::new();
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.add(&browser);
        let key = EmbeddedViewKey::from_parts(1, 1).unwrap();
        let snapshots = Snapshots::default();
        let ime = Ime::attach(&browser, key, snapshots.clone(), Arc::new(|| {}));
        window.show_all();
        browser.grab_focus();
        let load = |text, start, end| {
            browser.load_html(
                &format!(
                    r#"<meta charset="utf-8"><input id="field" value="{text}">
                    <script>const field = document.getElementById("field");
                    field.focus(); field.setSelectionRange({start}, {end})</script>"#
                ),
                None,
            );
        };
        let context = glib::MainContext::default();
        let wait_for = |text: &str, start, end| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                context.iteration(false);
                if let Some(state) = snapshots.get(key)
                    && state.input.surrounding_text == text
                    && state
                        .input
                        .surrounding_cursor
                        .min(state.input.surrounding_anchor)
                        == start
                    && state
                        .input
                        .surrounding_cursor
                        .max(state.input.surrounding_anchor)
                        == end
                {
                    return state;
                }
                assert!(
                    Instant::now() < deadline,
                    "missing {text} at {start}..{end}, last snapshot: {:?}",
                    snapshots.get(key)
                );
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        load("a😀z", 3, 3);
        let client = wait_for("a😀z", 5, 5).client_id;
        ime.input(
            ImeEvent::DeleteSurrounding {
                before_bytes: 4,
                after_bytes: 0,
            },
            Some(client),
        );
        assert_eq!(wait_for("az", 1, 1).client_id, client);

        load("a😀éz", 1, 4);
        let selection = wait_for("a😀éz", 1, 7);
        ime.input(
            ImeEvent::DeleteRange {
                offset: 1 - selection.input.surrounding_cursor as isize,
                length: 4,
            },
            Some(selection.client_id),
        );
        assert_eq!(wait_for("aéz", 1, 1).client_id, selection.client_id);
    }

    #[test]
    fn webkit_preedit_uses_utf16_for_the_caret_and_underline_endpoints() {
        let span = PreeditSpan {
            range: 3..7,
            style: PreeditStyle::Incorrect,
        };
        let input = Preedit::new(
            "漢😀\0z".to_owned(),
            Some((7, 7)),
            vec![
                span,
                PreeditSpan {
                    range: 4..7,
                    style: PreeditStyle::Underline,
                },
            ],
        );
        assert_eq!(input.text, "漢😀�z");
        assert_eq!(input.cursor, 3);
        assert_eq!(
            input.underlines,
            [Underline {
                start: 1,
                end: 3,
                style: PreeditStyle::Incorrect
            }]
        );
    }
}
