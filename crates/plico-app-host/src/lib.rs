//! Thin bridge from [`plico_dev`] application/service protocols to
//! [`plico_runtime::HostView`]. The runtime itself does not depend on the
//! development and value-protocol layer.

use plico_dev::services::{HostService, ServiceApp, Services};
use plico_runtime::{HostView, KeyEvent, WakeCallback};

/// A statically linked [`plico_dev::App`] adapted to the native host contract.
pub struct NativeApp<A>(pub A);

/// Shared forwarding for both [`NativeApp`] and application-owned wrappers.
#[doc(hidden)]
#[macro_export]
macro_rules! __plico_app_host_view_methods {
    ($this:ident, $app:expr, $shared:expr) => {
        fn on_app_lifecycle(&mut $this, event: $crate::__ui_core::AppLifecycleEvent) -> bool {
            $crate::__app_protocol::App::on_app_lifecycle($app, event)
        }
        fn set_frame_time(&mut $this, time: $crate::__ui_core::FrameTime) {
            $crate::__app_protocol::App::set_frame_time($app, time);
        }
        fn on_unhandled_key(&mut $this, key: &$crate::__runtime::KeyEvent) -> bool {
            $crate::__app_protocol::App::on_key_event($app, key)
        }
        fn show(&mut $this, ui: &mut $crate::__ui_core::UiContext<'_>) {
            $crate::__app_protocol::App::show($app, ui);
        }
        fn theme(&$this) -> $crate::__ui_core::Theme {
            $crate::__app_protocol::App::theme($shared)
        }
    };
}

/// Implement [`plico_runtime::HostView`] for an application using the same
/// forwarding as [`NativeApp`].
#[macro_export]
macro_rules! impl_host_view_for_app {
    ($app:ty) => {
        impl $crate::__runtime::HostView for $app {
            $crate::__plico_app_host_view_methods!(self, self, self);
        }
    };
}

impl<A: plico_dev::App> HostView for NativeApp<A> {
    crate::__plico_app_host_view_methods!(self, &mut self.0, &self.0);
}

/// Resident service ownership for a typed [`ServiceApp`].
pub struct ServiceView<A: ServiceApp, S: HostService<Snapshot = A::Snapshot, Command = A::Command>>
{
    pub app: A,
    pub services: S,
    context: Services<A::Snapshot, A::Command>,
    snapshot_revision: Option<u64>,
}

impl<A: ServiceApp, S: HostService<Snapshot = A::Snapshot, Command = A::Command>>
    ServiceView<A, S>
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

    fn refresh_snapshot(&mut self) {
        let revision = self.services.snapshot_revision();
        if revision.is_none() || revision != self.snapshot_revision {
            self.context.replace_snapshot(self.services.snapshot());
            self.snapshot_revision = revision;
        }
    }
}

impl<A: ServiceApp, S: HostService<Snapshot = A::Snapshot, Command = A::Command>> HostView
    for ServiceView<A, S>
{
    fn on_app_lifecycle(&mut self, event: plico::AppLifecycleEvent) -> bool {
        let service_changed = self.services.on_app_lifecycle(event);
        self.app.on_app_lifecycle(event) || service_changed
    }

    fn snapshot_changed(&self) -> bool {
        self.services
            .snapshot_revision()
            .is_some_and(|revision| Some(revision) != self.snapshot_revision)
    }

    fn set_frame_time(&mut self, time: plico::FrameTime) {
        self.app.set_frame_time(time);
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.services.set_wake_callback(wake.clone());
        wake();
    }

    fn poll_updates(&mut self) -> bool {
        self.services.poll()
    }

    fn theme(&self) -> plico::Theme {
        self.app.theme()
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent) -> bool {
        self.refresh_snapshot();
        let handled = self.app.on_key_event(key, &mut self.context);
        let commands = self.context.take_commands();
        if handled {
            for command in commands {
                self.services.send(command);
            }
        }
        handled
    }

    fn show(&mut self, ui: &mut plico::UiContext<'_>) {
        self.refresh_snapshot();
        self.app.show(ui, &mut self.context);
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
        let commands = self.context.take_commands();
        if handled {
            for command in commands {
                self.services.send(command);
            }
        }
        handled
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
/// through this bridge when they already use [`ServiceView`].
pub mod tasks {
    pub use plico_dev::tasks::*;
}

#[doc(hidden)]
pub use plico as __ui_core;
#[doc(hidden)]
pub use plico_dev as __app_protocol;
#[doc(hidden)]
pub use plico_runtime as __runtime;

#[cfg(test)]
mod tests {
    use super::*;
    use plico::{AppLifecycleEvent, UiContext, widgets::text};
    use plico_renderer::UiEvent;
    use plico_runtime::testing::Tester;

    #[derive(Default)]
    struct LifecycleProbe {
        events: Vec<AppLifecycleEvent>,
        active: bool,
    }

    impl plico_dev::App for LifecycleProbe {
        fn on_app_lifecycle(&mut self, event: AppLifecycleEvent) -> bool {
            self.events.push(event);
            match event {
                AppLifecycleEvent::Resumed => !std::mem::replace(&mut self.active, true),
                AppLifecycleEvent::Suspended => std::mem::replace(&mut self.active, false),
                AppLifecycleEvent::MemoryWarning => false,
            }
        }
        fn show(&mut self, cx: &mut UiContext<'_>) {
            text(cx, if self.active { "Active" } else { "Inactive" });
        }
    }

    #[test]
    fn deliver_lifecycle_without_redrawing_for_cache_only_changes() {
        use AppLifecycleEvent::*;
        let mut ui = Tester::new(NativeApp(LifecycleProbe::default()), 160, 80).unwrap();
        for (event, redraw, text) in [
            (Resumed, true, "Active"),
            (MemoryWarning, false, "Active"),
            (Suspended, true, "Inactive"),
        ] {
            let response = ui.dispatch_event(UiEvent::AppLifecycle(event)).unwrap();
            assert_eq!(response.request_redraw, redraw);
            assert!(ui.has_text(text));
        }
        assert_eq!(ui.view().0.events, [Resumed, MemoryWarning, Suspended]);
    }
}
