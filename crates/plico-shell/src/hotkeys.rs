//! Optional system-wide hotkey integration with the existing native event loop.
use crate::{ExtensionContext, ShellExtension};
use plico_native::hotkeys::PortalParent;
pub use plico_native::hotkeys::{
    BackendKind, Error, GlobalShortcuts, HotkeyEvent, RegistrationStatus,
};
use plico_renderer::WakeCallback;
/// One host-resident binding. Actions are never serialized into application state.
pub struct GlobalHotkeyBinding<A> {
    /// Stable application action ID; used by the Wayland desktop to remember preferences.
    pub id: String,
    /// Accelerator such as `CmdOrCtrl+Shift+K`.
    pub accelerator: String,
    /// User-visible explanation shown in desktop authorization dialogs.
    pub description: String,
    /// Ordinary host action value.
    pub action: A,
}
/// Shell-owned registration, wake delivery and shutdown. The handler runs on the
/// event-loop thread, even when no application window is focused. Inspect the
/// event: Registered/Released/Failed must not be treated as activation.
pub struct GlobalHotkeyExtension<A, F> {
    bindings: Vec<GlobalHotkeyBinding<A>>,
    manager: Option<GlobalShortcuts<A>>,
    handler: F,
}
impl<A, F> GlobalHotkeyExtension<A, F> {
    /// Retain configuration without registering keys before the native loop exists.
    pub fn new(bindings: Vec<GlobalHotkeyBinding<A>>, handler: F) -> Self {
        Self {
            bindings,
            manager: None,
            handler,
        }
    }

    fn initialize_bindings(
        &mut self,
        wake: WakeCallback,
        parent: impl Fn() -> Option<PortalParent>,
    ) -> Result<(), String> {
        let mut manager = GlobalShortcuts::new(wake).map_err(|e| e.to_string())?;
        for binding in self.bindings.drain(..) {
            manager
                .register_with_wayland_parent(
                    &binding.id,
                    &binding.accelerator,
                    &binding.description,
                    binding.action,
                    parent(),
                )
                .map_err(|e| e.to_string())?;
        }
        self.manager = Some(manager);
        Ok(())
    }
}
impl<A, F> ShellExtension for GlobalHotkeyExtension<A, F>
where
    F: FnMut(&HotkeyEvent, &A, &mut ExtensionContext<'_>),
{
    fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
        self.initialize_bindings(wake, || None)
    }

    #[cfg(all(target_os = "linux", feature = "wgpu"))]
    fn initialize_with_context(
        &mut self,
        wake: WakeCallback,
        context: &mut ExtensionContext<'_>,
    ) -> Result<(), String> {
        let parent = context.wayland_dialog_parent();
        self.initialize_bindings(wake, || {
            parent.clone().map(|parent| {
                let handle: PortalParent = Box::pin(async move { parent.handle().await });
                handle
            })
        })
    }

    fn poll(&mut self, context: &mut ExtensionContext<'_>) {
        let Some(manager) = self.manager.as_mut() else {
            return;
        };
        while let Some(event) = manager.try_next() {
            if let Some(action) = manager.action(event.id()) {
                (self.handler)(&event, action, context);
            }
        }
    }
    fn shutdown(&mut self, _: &mut ExtensionContext<'_>) {
        self.manager.take();
    }
}
