//! Typed host services and their application-facing snapshots and commands.
use std::sync::Arc;
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Implemented in the executable. `send` should enqueue work, never block for IO.
pub trait HostService {
    /// React to resume, suspension or memory pressure. Return true when the UI needs rebuilding.
    fn on_app_lifecycle(&mut self, _event: plico::AppLifecycleEvent) -> bool {
        false
    }
    /// Dock activation. Return true if the view needs rebuilding.
    fn on_reopen(&mut self, _visible: bool) -> bool {
        false
    }
    /// Open requests include file URLs. Validate schemes and paths before use.
    fn on_open_urls(&mut self, _urls: &[String]) -> bool {
        false
    }
    /// In-process projection type. It need not implement `Default` or Serde;
    /// split hosts add their transport bounds at the rendering entry point.
    type Snapshot;
    /// In-process command type, with the same transport-independent contract.
    type Command;
    /// An explicit presentation projection, never an SDK session or native handle.
    fn snapshot(&self) -> Self::Snapshot;
    /// Optional projection version. Change it whenever snapshot data changes.
    /// None preserves eager snapshot generation.
    fn snapshot_revision(&self) -> Option<u64> {
        None
    }
    fn send(&mut self, command: Self::Command);
    /// Drain the available completion batch after a wake; return whether the
    /// projection changed. Apply every operation, even if only the final
    /// presentation state is exposed. A wake is a hint, not one queued message.
    fn poll(&mut self) -> bool {
        false
    }
    fn set_wake_callback(&mut self, _wake: Wake) {}
}
/// Borrow for one declaration. The snapshot is read-only; commands are an outbox.
/// Neither snapshot nor outbox is part of the application's serialized UI state.
pub struct Services<S, C> {
    snapshot: Arc<S>,
    commands: Vec<C>,
}
impl<S: Default, C> Default for Services<S, C> {
    fn default() -> Self {
        Self {
            snapshot: Arc::new(S::default()),
            commands: Vec::new(),
        }
    }
}
impl<S, C> Services<S, C> {
    pub fn new(snapshot: S) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            commands: Vec::new(),
        }
    }
    pub fn snapshot(&self) -> &S {
        &self.snapshot
    }
    /// Retain a read-only snapshot while emitting commands, without deep-cloning it.
    /// The Arc remains local to this Rust context; only values cross the split-host boundary.
    pub fn snapshot_shared(&self) -> Arc<S> {
        Arc::clone(&self.snapshot)
    }
    pub fn send(&mut self, command: C) {
        self.commands.push(command);
    }
    #[doc(hidden)]
    pub fn replace_snapshot(&mut self, snapshot: S) {
        self.snapshot = Arc::new(snapshot);
    }
    #[doc(hidden)]
    pub fn take_commands(&mut self) -> Vec<C> {
        std::mem::take(&mut self.commands)
    }
}

impl<I, T, E> Services<crate::tasks::TaskStatus<T, E>, crate::tasks::TaskCommand<I>> {
    /// Access a host-owned task's status and send start/cancel/reset commands.
    pub fn task(&mut self) -> crate::tasks::TaskUi<'_, I, T, E> {
        crate::tasks::TaskUi {
            status: &self.snapshot,
            commands: &mut self.commands,
        }
    }
}

#[cfg(test)]
mod shared_snapshot_tests {
    use super::*;
    #[test]
    fn commands_share_snapshot_and_replacement_keeps_previous_reads_valid() {
        struct Data(String); // Deliberately not Clone.
        let mut services = Services::<_, u8>::new(Data("previous".into()));
        let read = services.snapshot_shared();
        services.send(1);
        assert!(Arc::ptr_eq(&read, &services.snapshot_shared()));
        services.replace_snapshot(Data("next".into()));
        assert_eq!(read.0, "previous");
        assert_eq!(services.snapshot().0, "next");
        assert!(!Arc::ptr_eq(&read, &services.snapshot_shared()));
        assert_eq!(services.take_commands(), vec![1]);
    }
}
