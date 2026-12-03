use super::{decode, view::Node};
use plico_core::UiContext;
use plico_desktop::WindowOptions;
use plico_renderer::WakeCallback;
use plico_runtime::{HostView, Source};
use std::panic::catch_unwind;

mod updates;
use updates::WindowUpdates;

type ActionCallback = unsafe extern "C" fn(usize, usize);

struct WindowView {
    root: Node,
    action: u32,
    callback: ActionCallback,
    updates: WindowUpdates,
}

impl HostView for WindowView {
    fn show(&mut self, ui: &mut UiContext<'_>) {
        self.root.show(ui, &mut self.action);
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.updates.set_wake(wake);
    }

    fn poll_updates(&mut self) -> bool {
        let Some(view) = self.updates.take() else {
            return false;
        };
        self.root = view;
        true
    }

    fn commit_declaration(&mut self) -> bool {
        let action = std::mem::take(&mut self.action);
        if action == 0 {
            return false;
        }
        // Foreign code can synchronously publish a replacement view.
        unsafe { (self.callback)(self.updates.id(), action as usize) };
        self.poll_updates()
    }

    fn discard_declaration(&mut self) {
        self.action = 0;
    }
}

/// Run a visible window until it closes. The callback receives the live
/// window ID and an action ID. Action zero announces the registered window.
///
/// # Safety
/// Input must be readable for `len` bytes. Run on the platform's UI thread.
/// The supplied function pointer must stay valid until the window closes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_run(
    data: *const u8,
    len: usize,
    callback: Option<ActionCallback>,
) -> isize {
    catch_unwind(|| {
        let (Some(root), Some(callback)) = (
            unsafe { decode::<Node>(data, len) }.filter(Node::valid),
            callback,
        ) else {
            return -1;
        };
        let Some(updates) = WindowUpdates::register() else {
            return -2;
        };
        unsafe { callback(updates.id(), 0) };
        let view = WindowView {
            root,
            action: 0,
            callback,
            updates,
        };
        plico_desktop::run_source(
            Source::new(view),
            WindowOptions::new()
                .title("Plico")
                .initial_inner_size(400, 240),
        )
        .map_or(-2, |()| 0)
    })
    .unwrap_or(-3)
}

/// Submit a replacement view from any thread. The newest pending view
/// replaces older pending views. Unknown or closed windows return -2.
///
/// # Safety
/// The buffer must be readable for `len` bytes during this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_update_view(window: usize, data: *const u8, len: usize) -> isize {
    catch_unwind(|| {
        let Some(view) = unsafe { decode::<Node>(data, len) }.filter(Node::valid) else {
            return -1;
        };
        if WindowUpdates::submit(window, view) {
            0
        } else {
            -2
        }
    })
    .unwrap_or(-3)
}
