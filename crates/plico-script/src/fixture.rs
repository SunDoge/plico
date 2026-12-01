use plico::{FrameTime, Theme, UiContext};
use plico_renderer::{EffectCompletion, EffectRequest, KeyEvent, WakeCallback};
use plico_runtime::HostView;

/// A registered fixture creates a fresh view for every mount.
#[doc(hidden)]
pub struct Fixture {
    pub(crate) name: &'static str,
    pub(crate) create: fn() -> Box<dyn HostView>,
}

impl Fixture {
    #[doc(hidden)]
    pub const fn new(name: &'static str, create: fn() -> Box<dyn HostView>) -> Self {
        Self { name, create }
    }
}

inventory::collect!(Fixture);

pub(crate) struct FixtureView(pub Box<dyn HostView>);

impl HostView for FixtureView {
    fn on_user_activity(&mut self) {
        self.0.on_user_activity();
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent) -> bool {
        self.0.on_unhandled_key(key)
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.0.take_effect()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) -> bool {
        self.0.complete_effect(completion)
    }

    fn set_frame_time(&mut self, time: FrameTime) {
        self.0.set_frame_time(time);
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.0.set_wake_callback(wake);
    }

    fn poll_updates(&mut self) -> bool {
        self.0.poll_updates()
    }

    fn snapshot_changed(&self) -> bool {
        self.0.snapshot_changed()
    }

    fn commit_declaration(&mut self) -> bool {
        self.0.commit_declaration()
    }

    fn discard_declaration(&mut self) {
        self.0.discard_declaration();
    }

    fn theme(&self) -> Theme {
        self.0.theme()
    }

    fn show(&mut self, ui: &mut UiContext<'_>) {
        self.0.show(ui);
    }
}
