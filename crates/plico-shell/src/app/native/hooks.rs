//! Native services whose entry points would otherwise be referenced by every
//! window, even when the application never submits the corresponding request.
use super::*;

// Keep the whole event-loop lifecycle behind the same registration, including
// input forwarding and teardown on a window that never opened a popup.
pub(super) struct Menu {
    pub open: fn(&mut Desktop, WindowResourceKey, crate::EffectId, &crate::ContextMenuRequest),
    #[cfg(not(target_os = "macos"))]
    pub poll: fn(&mut Desktop, Instant) -> Option<std::time::Duration>,
    #[cfg(not(target_os = "macos"))]
    pub input: fn(&mut Desktop),
    #[cfg(not(target_os = "macos"))]
    pub dismiss: fn(&mut Desktop),
    #[cfg(not(target_os = "macos"))]
    pub dismiss_related: fn(&mut Desktop, WindowResourceKey),
}

#[cfg(all(target_os = "linux", feature = "dialogs"))]
pub(super) struct Dialogs {
    pub poll: fn(&mut Desktop),
    pub close: fn(&mut Desktop, WindowResourceKey) -> bool,
    pub cancel: fn(&mut Desktop, WindowResourceKey),
}

type Preview = fn(
    &mut App,
    &mut plico_wgpu::WgpuWindow,
    &NativeDragRequest,
) -> Option<plico_window::DragPixels>;
type AccessFactory = fn(&dyn plico_window::Driver, &App) -> Box<dyn Access>;
#[derive(Clone, Copy, Default)]
pub(in crate::app) struct Hooks {
    #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
    pub(super) preferences:
        Option<fn(&mut crate::linux_preferences::NativePreferences, WakeCallback)>,
    #[cfg(target_os = "macos")]
    pub(super) preferences:
        Option<fn(&mut crate::macos_preferences::NativePreferences, WakeCallback)>,
    pub(super) menu: Option<&'static Menu>,
    pub(super) preview: Option<Preview>,
    pub(super) access: Option<AccessFactory>,
    #[cfg(all(target_os = "linux", feature = "dialogs"))]
    pub(super) dialogs: Option<&'static Dialogs>,
    #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
    pub(super) idle: Option<fn(&mut idle::PortalInhibit, bool)>,
}
#[cfg(all(target_os = "linux", feature = "dialogs"))]
impl Hooks {
    pub(in crate::app) fn enable_dialogs(&mut self) {
        self.dialogs = Some(&Dialogs {
            poll: Desktop::poll_dialogs,
            close: Desktop::close_dialog_window,
            cancel: |desktop, key| desktop.finish_dialog(key, None),
        });
    }
}

impl DesktopServices {
    /// Publish the semantic tree and handle assistive technology actions.
    #[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
    pub fn accessibility(mut self) -> Self {
        self.native.access = Some(|driver, app| {
            Box::new(crate::accessibility::AccessibilityState::attach(
                driver
                    .raw_handle(app.window_key)
                    .expect("mounted native surface"),
                app.window_title
                    .as_deref()
                    .unwrap_or(&app.window_options.title)
                    .to_owned(),
                driver.window_wake(app.window_key),
            ))
        });
        self
    }
    /// Follow native theme, contrast and motion changes. Windows reports
    /// these as part of window metrics without an extra subscription.
    #[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
    pub fn system_preferences(self) -> Self {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let mut services = self;
            services.native.preferences = Some(|prefs, wake| prefs.observe(wake));
            services
        }
        #[cfg(target_os = "windows")]
        self
    }

    /// Install native or compositor-backed popup menus.
    pub fn context_menus(mut self) -> Self {
        self.native.menu = Some(&Menu {
            open: Desktop::open_popup,
            #[cfg(not(target_os = "macos"))]
            poll: Desktop::poll_menu_focus,
            #[cfg(not(target_os = "macos"))]
            input: Desktop::route_menu_input,
            #[cfg(not(target_os = "macos"))]
            dismiss: Desktop::dismiss_popup,
            #[cfg(not(target_os = "macos"))]
            dismiss_related: Desktop::dismiss_related,
        });
        self
    }
    /// Allow outgoing drags to use encoded images or a crop of the current frame.
    pub fn drag_previews(mut self) -> Self {
        self.native.preview = Some(App::drag_preview);
        self
    }
    /// Allow the Linux portal fallback when the compositor has no idle inhibitor.
    #[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
    pub fn display_idle(self) -> Self {
        #[cfg(target_os = "linux")]
        {
            let mut services = self;
            services.native.idle = Some(idle::PortalInhibit::sync);
            services
        }
        #[cfg(not(target_os = "linux"))]
        self
    }
}

// Erase the whole adapter, including its destructor. Keeping an Option of the
// concrete platform adapter still links the platform runtime via drop glue.
pub(super) trait Access {
    fn title(&mut self, title: &str, metrics: WindowMetrics);
    fn focus(&mut self, focused: bool);
    fn prepare(&mut self) -> (bool, Vec<SemanticAction>);
    fn publish(&mut self, source: &mut dyn FrameSource, metrics: WindowMetrics, announce: bool);
}
#[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
impl Access for crate::accessibility::AccessibilityState {
    fn title(&mut self, title: &str, metrics: WindowMetrics) {
        self.set_title(title);
        self.publish_native(metrics);
    }
    fn focus(&mut self, focused: bool) {
        self.set_focus(focused);
    }
    fn prepare(&mut self) -> (bool, Vec<SemanticAction>) {
        (self.prepare_frame(), self.take_actions())
    }
    fn publish(&mut self, source: &mut dyn FrameSource, metrics: WindowMetrics, announce: bool) {
        self.set_snapshot(source.semantic_snapshot());
        if announce {
            self.queue_announcements(source.take_accessibility_announcements());
        }
        self.publish_native(metrics);
    }
}

#[cfg(all(test, target_os = "linux", feature = "dialogs"))]
#[test]
fn dialogs_register_native_lifecycle_hooks() {
    assert!(DesktopServices::full().native.dialogs.is_some());
    assert!(DesktopServices::new().native.dialogs.is_none());
}
