//! Statically linked Tree applications with typed host services.

use plico_dev::services::{HostService, Services};
use plico_renderer::{KeyEvent, TabletPadEvent, WakeCallback};

/// UI with a typed host projection/message protocol for `plico-tree`.
pub trait TreeServiceApp {
    /// Read-only host projection used while declaring one frame.
    type Snapshot;
    /// Commands emitted to the resident host service.
    type Command;

    fn show(
        &mut self,
        ui: &mut plico_tree::Ui<'_>,
        services: &mut Services<Self::Snapshot, Self::Command>,
    );

    fn theme(&self) -> plico_tree::Theme {
        plico_tree::Theme::light()
    }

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

    /// Constrain the pointer while the window has focus on supported hosts.
    fn pointer_constraint(&self) -> plico::PointerConstraint {
        plico::PointerConstraint::Free
    }

    /// Request display idle inhibition for the visible application window.
    fn inhibit_display_idle(&self) -> bool {
        false
    }

    /// Handle relative movement while locked. Return true to send queued commands and rebuild.
    fn on_relative_motion(
        &mut self,
        _motion: plico::RelativeMotion,
        _services: &mut Services<Self::Snapshot, Self::Command>,
    ) -> bool {
        false
    }

    /// Handle tablet pad input. Return true to send queued commands and rebuild.
    fn on_tablet_pad(
        &mut self,
        _event: TabletPadEvent,
        _services: &mut Services<Self::Snapshot, Self::Command>,
    ) -> bool {
        false
    }

    fn on_key_event(
        &mut self,
        _key: &KeyEvent,
        _services: &mut Services<Self::Snapshot, Self::Command>,
    ) -> bool {
        false
    }
}

/// Resident service ownership for a typed [`TreeServiceApp`].
pub struct TreeServiceView<
    A: TreeServiceApp,
    S: HostService<Snapshot = A::Snapshot, Command = A::Command>,
> {
    pub app: A,
    pub services: S,
    context: Services<A::Snapshot, A::Command>,
    snapshot_revision: Option<u64>,
}

impl<A: TreeServiceApp, S: HostService<Snapshot = A::Snapshot, Command = A::Command>>
    TreeServiceView<A, S>
{
    pub fn new(app: A, mut services: S) -> Self {
        services.poll();
        let context = Services::new(services.snapshot());
        let snapshot_revision = services.snapshot_revision();
        Self {
            app,
            services,
            context,
            snapshot_revision,
        }
    }

    fn finish_input(&mut self, handled: bool) -> bool {
        let commands = self.context.take_commands();
        if handled {
            for command in commands {
                self.services.send(command);
            }
        }
        handled
    }

    fn refresh_snapshot(&mut self) {
        let revision = self.services.snapshot_revision();
        if revision.is_none() || revision != self.snapshot_revision {
            self.context.replace_snapshot(self.services.snapshot());
            self.snapshot_revision = revision;
        }
    }
}

impl<A: TreeServiceApp, S: HostService<Snapshot = A::Snapshot, Command = A::Command>>
    plico_tree::TreeView for TreeServiceView<A, S>
{
    fn theme(&self) -> plico_tree::Theme {
        self.app.theme()
    }

    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        self.refresh_snapshot();
        self.app.show(ui, &mut self.context);
    }

    fn on_app_lifecycle(&mut self, event: plico::AppLifecycleEvent) -> bool {
        self.services.on_app_lifecycle(event) | self.app.on_app_lifecycle(event)
    }

    fn on_reopen(&mut self, visible: bool) -> bool {
        self.services.on_reopen(visible) | self.app.on_reopen(visible)
    }
    fn on_open_urls(&mut self, urls: &[String]) -> bool {
        self.services.on_open_urls(urls) | self.app.on_open_urls(urls)
    }
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.services.set_wake_callback(wake.clone());
        wake();
    }

    fn poll_updates(&mut self) -> bool {
        self.services.poll()
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent, _now: std::time::Duration) -> bool {
        self.refresh_snapshot();
        let handled = self.app.on_key_event(key, &mut self.context);
        self.finish_input(handled)
    }

    fn pointer_constraint(&self) -> plico::PointerConstraint {
        self.app.pointer_constraint()
    }

    fn inhibit_display_idle(&self) -> bool {
        self.app.inhibit_display_idle()
    }

    fn on_relative_motion(&mut self, motion: plico::RelativeMotion) -> bool {
        self.refresh_snapshot();
        let handled = self.app.on_relative_motion(motion, &mut self.context);
        self.finish_input(handled)
    }

    fn on_tablet_pad(&mut self, event: TabletPadEvent) -> bool {
        self.refresh_snapshot();
        let handled = self.app.on_tablet_pad(event, &mut self.context);
        self.finish_input(handled)
    }

    fn discard_declaration(&mut self) {
        self.context.take_commands();
    }

    fn commit_declaration(&mut self) -> bool {
        let commands = self.context.take_commands();
        let sent = !commands.is_empty();
        for command in commands {
            self.services.send(command);
        }
        sent && self
            .services
            .snapshot_revision()
            .is_none_or(|revision| Some(revision) != self.snapshot_revision)
    }
}

/// Task protocol types remain owned by `plico-dev`; hosts may import them
/// through this bridge when they already use [`TreeServiceView`].
pub mod tasks {
    pub use plico_dev::tasks::*;
}
