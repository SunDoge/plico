//! Only wakeups and owned window commands cross threads. The C callbacks,
//! GPU, layout, clipboard and IME state always stay on the UI thread.
use super::{INPUT, Input};
use crate::{
    abi::utf8,
    error::{Error, Result, argument, boundary},
};
use plico_renderer::{
    WakeCallback, WindowCommand,
    platform::{EffectPayload, EffectQueue},
};
use std::sync::Mutex;

struct Mailbox {
    id: u64,
    wake: Option<WakeCallback>,
    commands: Vec<WindowCommand>,
    redraw: bool,
}

static ACTIVE: Mutex<Option<Mailbox>> = Mutex::new(None);

fn access<R>(f: impl FnOnce(&mut Option<Mailbox>) -> R) -> R {
    f(&mut ACTIVE.lock().unwrap_or_else(|e| e.into_inner()))
}

pub(super) struct Session(pub u64);

impl Session {
    pub fn begin() -> Result<Self> {
        access(|active| {
            if active.is_some() {
                return Err(Error::Busy);
            }
            let id = INPUT.with(|handles| handles.insert(Input::default()))?;
            *active = Some(Mailbox {
                id,
                wake: None,
                commands: Vec::new(),
                redraw: false,
            });
            Ok(Self(id))
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        drop(access(Option::take));
        let _ = INPUT.with(|handles| handles.remove(self.0));
    }
}

pub(super) fn install(wake: WakeCallback) {
    access(|active| {
        if let Some(mailbox) = active {
            mailbox.wake = Some(wake);
        }
    })
}

pub(super) fn poll(effects: &mut EffectQueue) -> bool {
    access(|active| {
        let Some(mailbox) = active else { return false };
        for command in mailbox.commands.drain(..) {
            effects.push(EffectPayload::window(command));
        }
        std::mem::take(&mut mailbox.redraw)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_window_command_v1(
    window: u64,
    op: u32,
    text: *const u8,
    len: usize,
) -> i32 {
    boundary(|| {
        let command = match op {
            0 => None,
            1 => Some(WindowCommand::Close),
            2 => Some(WindowCommand::Minimize),
            3 => Some(WindowCommand::ToggleMaximized),
            4 => Some(WindowCommand::ToggleFullscreen),
            5 => {
                let title = unsafe { utf8(text, len)? };
                if title.contains('\0') {
                    return Err(argument("embedded NUL in window title"));
                }
                Some(WindowCommand::SetTitle(title.to_owned()))
            }
            6 => Some(WindowCommand::StartDragging),
            7 => Some(WindowCommand::RequestAttention),
            8 => Some(WindowCommand::Show),
            _ => return Err(argument("unknown window command")),
        };
        let wake = access(|active| -> Result<_> {
            let mailbox = active
                .as_mut()
                .filter(|m| m.id == window)
                .ok_or(Error::Closed)?;
            let notify = mailbox.commands.is_empty() && !mailbox.redraw;
            if let Some(command) = command {
                mailbox.commands.push(command);
            } else {
                mailbox.redraw = true;
            }
            Ok(mailbox.wake.clone().filter(|_| notify))
        })?;
        if let Some(wake) = wake {
            wake();
        }
        Ok(())
    })
}
