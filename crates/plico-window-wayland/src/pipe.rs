//! Bounded asynchronous pipe transfers for both clipboard and drag offers.
use super::{LoopHandle, State, sctk};
use sctk::{
    data_device_manager::{ReadPipe, WritePipe},
    reexports::calloop::{
        PostAction, RegistrationToken,
        timer::{TimeoutAction, Timer},
    },
};
use std::{
    cell::{Cell, RefCell},
    io::{ErrorKind, Read, Write},
    rc::Rc,
    time::Duration,
};
type Handle = LoopHandle<'static, State>;
const LIMIT: usize = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);
type Completion = Box<dyn FnOnce(&mut State, Option<Vec<u8>>)>;

pub(super) struct Receive {
    reader: RegistrationToken,
    deadline: RegistrationToken,
}

impl Receive {
    pub fn cancel(self, handle: &Handle) {
        handle.remove(self.reader);
        handle.remove(self.deadline);
    }
}

/// Register before returning to dispatch. A stalled peer must not prevent
/// a drop from finishing or block a later paste in the same window.
pub(super) fn receive(
    handle: &Handle,
    pipe: ReadPipe,
    used: Rc<Cell<usize>>,
    done: Completion,
) -> Option<Receive> {
    let done = Rc::new(RefCell::new(Some(done)));
    let on_data = done.clone();
    let timer = Rc::new(Cell::new(None));
    let deadline = timer.clone();
    let mut bytes = Vec::new();
    let Ok(token) = handle.insert_source(pipe, move |_, file, state| {
        let mut reader: &std::fs::File = file;
        let mut chunk = [0; 16384];
        let result = match reader.read(&mut chunk) {
            Ok(0) => Some(std::mem::take(&mut bytes)),
            Ok(n) if used.get() + n <= LIMIT => {
                used.set(used.get() + n);
                bytes.extend_from_slice(&chunk[..n]);
                return PostAction::Continue;
            }
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {
                return PostAction::Continue;
            }
            _ => None,
        };
        if let Some(t) = deadline.take() {
            state.handle.remove(t);
        }
        if let Some(callback) = on_data.borrow_mut().take() {
            callback(state, result);
        }
        PostAction::Remove
    }) else {
        return None;
    };
    match handle.insert_source(Timer::from_duration(TIMEOUT), move |_, _, state| {
        if let Some(callback) = done.borrow_mut().take() {
            state.handle.remove(token);
            callback(state, None);
        }
        TimeoutAction::Drop
    }) {
        Ok(t) => {
            timer.set(Some(t));
            Some(Receive {
                reader: token,
                deadline: t,
            })
        }
        Err(_) => {
            handle.remove(token);
            None
        }
    }
}

#[derive(Clone, Copy)]
enum WriteState {
    Registering,
    Pending(RegistrationToken),
    Finished(bool),
}

pub(super) struct Send {
    writer: RegistrationToken,
    state: Rc<Cell<WriteState>>,
}

impl Send {
    pub(super) fn is_active(&self) -> bool {
        matches!(self.state.get(), WriteState::Pending(_))
    }

    pub(super) fn succeeded(&self) -> bool {
        matches!(self.state.get(), WriteState::Finished(true))
    }

    pub(super) fn cancel(self, handle: &Handle) {
        if let WriteState::Pending(deadline) = self.state.get() {
            self.state.set(WriteState::Finished(false));
            handle.remove(self.writer);
            handle.remove(deadline);
        }
    }
}

pub(super) fn send(handle: &Handle, pipe: WritePipe, bytes: Rc<Vec<u8>>) {
    let _ = start_send(handle, pipe, bytes);
}

pub(super) fn start_send(handle: &Handle, pipe: WritePipe, bytes: Rc<Vec<u8>>) -> Option<Send> {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    if fcntl_getfl(&pipe)
        .and_then(|flags| fcntl_setfl(&pipe, flags | OFlags::NONBLOCK))
        .is_err()
    {
        return None;
    }
    let mut offset = 0;
    let write_state = Rc::new(Cell::new(WriteState::Registering));
    let completion = write_state.clone();
    let Ok(token) = handle.insert_source(pipe, move |_, file, state| {
        let mut writer: &std::fs::File = file;
        let complete = match writer.write(&bytes[offset..]) {
            Ok(n) if offset + n == bytes.len() => true,
            Ok(n) if n > 0 => {
                offset += n;
                return PostAction::Continue;
            }
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {
                return PostAction::Continue;
            }
            _ => false,
        };
        if let WriteState::Pending(deadline) = completion.replace(WriteState::Finished(complete)) {
            state.handle.remove(deadline);
        }
        PostAction::Remove
    }) else {
        return None;
    };
    let timed_out = write_state.clone();
    match handle.insert_source(Timer::from_duration(TIMEOUT), move |_, _, state| {
        timed_out.set(WriteState::Finished(false));
        state.handle.remove(token);
        TimeoutAction::Drop
    }) {
        Ok(t) => {
            write_state.set(WriteState::Pending(t));
            Some(Send {
                writer: token,
                state: write_state,
            })
        }
        Err(_) => {
            handle.remove(token);
            None
        }
    }
}
