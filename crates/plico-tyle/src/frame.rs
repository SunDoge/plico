//! A persistent script task driven by the Plico frame clock.
use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    pin::Pin,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll, Waker},
    time::Duration,
};

use plico_tree::prelude::*;
use tyle::{
    Module, Value, Vm,
    vm::{Frame, Slot, Step, Type},
};

use crate::{FUEL, MAX_DEPTH, ScriptError, bindings::Bindings, content::Content};

const FRAME_INSTRUCTIONS: u64 = 40_000;
#[cfg(feature = "compiler")]
const FRAME_PRELUDE: &str = r#"
import fn frame_time() -> f64;
fn raf() -> void { yield true; }
"#;

#[derive(Default)]
struct Mailbox {
    tick: Option<Duration>,
    content: Option<Content>,
}

type FrameRunner = Pin<Box<dyn Future<Output = Result<(), ScriptError>>>>;

/// A persistent Tyle task that commits one complete declaration at `raf()`.
/// Time-slice expiration and ordinary cooperative yields keep the current batch private.
pub struct FrameScript {
    mailbox: Rc<RefCell<Mailbox>>,
    runner: Option<FrameRunner>,
    content: Content,
    last_tick: Option<Duration>,
    committed: u64,
    error: Option<ScriptError>,
}

impl FrameScript {
    #[cfg(feature = "compiler")]
    pub fn compile(source: &str) -> Result<Self, ScriptError> {
        Self::from_module(Self::compile_module(source)?)
    }

    #[cfg(feature = "compiler")]
    pub fn compile_module(source: &str) -> Result<Module, ScriptError> {
        crate::compile_module(source, FRAME_PRELUDE)
    }

    pub fn from_module(module: Module) -> Result<Self, ScriptError> {
        module
            .function::<(), ()>("animate")
            .map_err(ScriptError::entry)?;
        let mailbox = Rc::new(RefCell::new(Mailbox::default()));
        let runner = Box::pin(run_frames(module, mailbox.clone()));
        Ok(Self {
            mailbox,
            runner: Some(runner),
            content: Content::default(),
            last_tick: None,
            committed: 0,
            error: None,
        })
    }

    pub fn committed_frames(&self) -> u64 {
        self.committed
    }
    pub fn error(&self) -> Option<&ScriptError> {
        self.error.as_ref()
    }
    pub fn is_running(&self) -> bool {
        self.runner.is_some()
    }

    /// Advance at most once for a distinct timestamp from the host's clock.
    pub fn advance_to(&mut self, now: Duration) -> bool {
        if self.last_tick.is_some_and(|last| now <= last) {
            return false;
        }
        let Some(runner) = self.runner.as_mut() else {
            return false;
        };
        self.last_tick = Some(now);
        self.mailbox.borrow_mut().tick = Some(now);
        let mut context = Context::from_waker(Waker::noop());
        if let Poll::Ready(result) = runner.as_mut().poll(&mut context) {
            self.error = result.err();
            self.runner = None;
        }
        if let Some(content) = self.mailbox.borrow_mut().content.take() {
            self.content = content;
            self.committed += 1;
            true
        } else {
            false
        }
    }
}

impl TreeView for FrameScript {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.advance_to(ui.now());
        self.content
            .show(ui, &mut crate::NativeComponents::default(), &mut Vec::new());
        if self.is_running() {
            ui.request_animation_frame();
        }
    }
}

async fn run_frames(module: Module, mailbox: Rc<RefCell<Mailbox>>) -> Result<(), ScriptError> {
    let mut slots = vec![
        Slot::default();
        module
            .slots_for_depth(MAX_DEPTH)
            .ok_or_else(|| ScriptError::invalid("workspace size overflow"))?
    ];
    let mut frames = vec![Frame::default(); MAX_DEPTH];
    let mut vm = Vm::new(&module, &mut slots, &mut frames);
    vm.runtime.heap.enable_incremental_gc();
    vm.set_auto_gc(true);
    let timestamp = Arc::new(AtomicU64::new(0));
    let clock = timestamp.clone();
    vm.runtime
        .grant("frame_time", &[], Type::F64, 1, move |_, _| {
            Ok(Value::F64(f64::from_bits(clock.load(Ordering::Relaxed))))
        });
    let bindings = Bindings::new(
        &module,
        &mut vm.runtime,
        &crate::NativeComponents::default(),
    )?;
    let mut task = vm.task("animate", &[], FUEL);
    let mut cache = crate::memo::MemoCache::default();
    let mut building = false;
    loop {
        let now = poll_fn(|_| {
            mailbox
                .borrow_mut()
                .tick
                .take()
                .map_or(Poll::Pending, Poll::Ready)
        })
        .await;
        if !building {
            timestamp.store(now.as_secs_f64().to_bits(), Ordering::Relaxed);
            bindings.begin(&cache)?;
            building = true;
        }
        let step = module
            .with_schema_cache(|| task.resume(FRAME_INSTRUCTIONS))
            .ok_or_else(|| ScriptError::invalid("animation task ended unexpectedly"))?
            .map_err(|failure| bindings.failure(failure))?;
        match step {
            Step::Yielded(Some(Value::Bool(true))) => {
                mailbox.borrow_mut().content = Some(bindings.finish(&mut cache)?);
                task.reset_fuel_at_yield(FUEL).map_err(ScriptError::entry)?;
                building = false;
            }
            Step::Returned(_) => {
                let content = bindings.finish(&mut cache)?;
                if !content.is_empty() {
                    mailbox.borrow_mut().content = Some(content);
                }
                return Ok(());
            }
            Step::TimeSliceExpired | Step::Yielded(_) => {}
            Step::Pending(_) | Step::Waiting => {
                return Err(ScriptError::invalid(
                    "animation task is waiting on an unsupported host request",
                ));
            }
        }
    }
}
