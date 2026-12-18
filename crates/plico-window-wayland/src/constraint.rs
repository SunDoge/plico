//! Adapted from winit-wayland/src/seat/pointer/{mod,relative_pointer}.rs,
//! revision d597ced770f3263f66ab901cc27bf7984e314465, Apache-2.0.
//! See licenses/Winit-Apache-2.0.txt. SCTK dispatches the protocol events.
//! Only the focused surface may own the seat's constraint.
use super::*;
use plico::PointerConstraint as Mode;
use sctk::seat::{
    pointer_constraints::{PointerConstraintsHandler, PointerConstraintsState},
    relative_pointer::{RelativeMotionEvent, RelativePointerHandler, RelativePointerState},
};
use wayland_client::{QueueHandle, globals::GlobalList, protocol::wl_pointer::WlPointer};
use wayland_protocols::wp::{
    pointer_constraints::zv1::client::{
        zwp_confined_pointer_v1::ZwpConfinedPointerV1 as Confined,
        zwp_locked_pointer_v1::ZwpLockedPointerV1 as Locked, zwp_pointer_constraints_v1::Lifetime,
    },
    relative_pointer::zv1::client::zwp_relative_pointer_v1::ZwpRelativePointerV1 as Relative,
};

enum Binding {
    Confined(Confined),
    Locked {
        lock: Locked,
        relative: Relative,
        active: bool,
    },
}
impl Drop for Binding {
    fn drop(&mut self) {
        match self {
            Self::Confined(pointer) => pointer.destroy(),
            Self::Locked { lock, relative, .. } => {
                lock.destroy();
                relative.destroy();
            }
        }
    }
}

pub(super) struct Constraints {
    manager: PointerConstraintsState,
    relative: RelativePointerState,
    requested: Option<(Key, Mode)>,
    binding: Option<Binding>,
}
impl Constraints {
    pub fn new(globals: &GlobalList, qh: &QueueHandle<State>) -> Self {
        Self {
            manager: PointerConstraintsState::bind(globals, qh),
            relative: RelativePointerState::bind(globals, qh),
            requested: None,
            binding: None,
        }
    }
    pub fn reset(&mut self) {
        self.binding = None;
        self.requested = None;
    }
    pub fn release(&mut self, key: Key) {
        if self.requested.is_some_and(|r| r.0 == key) {
            self.reset();
        }
    }
    pub fn sync(
        &mut self,
        key: Key,
        mode: Mode,
        surface: &WlSurface,
        pointer: &WlPointer,
        qh: &QueueHandle<State>,
    ) -> bool {
        if self.requested != Some((key, mode)) {
            // Destroy before requesting another mode. Two simultaneous
            // constraints for one pointer are a fatal protocol error.
            self.reset();
            self.requested = Some((key, mode));
            self.binding = match mode {
                Mode::Free => None,
                Mode::Confined => self
                    .manager
                    .confine_pointer(surface, pointer, None, Lifetime::Persistent, qh)
                    .ok()
                    .map(Binding::Confined),
                Mode::Locked => {
                    let Ok(relative) = self.relative.get_relative_pointer(pointer, qh) else {
                        return false;
                    };
                    let Ok(lock) =
                        self.manager
                            .lock_pointer(surface, pointer, None, Lifetime::Persistent, qh)
                    else {
                        relative.destroy();
                        return false;
                    };
                    Some(Binding::Locked {
                        lock,
                        relative,
                        active: false,
                    })
                }
            };
        }
        matches!(self.binding, Some(Binding::Locked { active: true, .. }))
    }
    fn set_active(&mut self, source: &Locked, enabled: bool) {
        if let Some(Binding::Locked { lock, active, .. }) = &mut self.binding
            && lock == source
        {
            *active = enabled;
        }
    }
}
impl PointerConstraintsHandler for State {
    fn confined(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Confined,
        _: &WlSurface,
        _: &WlPointer,
    ) {
    }
    fn unconfined(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Confined,
        _: &WlSurface,
        _: &WlPointer,
    ) {
    }
    fn locked(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &Locked,
        _: &WlSurface,
        _: &WlPointer,
    ) {
        for d in &mut self.devices {
            d.constraint.set_active(source, true);
        }
    }
    fn unlocked(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &Locked,
        _: &WlSurface,
        _: &WlPointer,
    ) {
        for d in &mut self.devices {
            d.constraint.set_active(source, false);
        }
    }
}
impl RelativePointerHandler for State {
    fn relative_pointer_motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &Relative,
        _: &WlPointer,
        event: RelativeMotionEvent,
    ) {
        let Some(d)=self.devices.iter().find(|d|matches!(&d.constraint.binding,Some(Binding::Locked{relative,active:true,..}) if relative==source)) else {return;};
        if let Some((key, Mode::Locked)) = d.constraint.requested
            && d.pointer_target == Some(key)
            && d.keyboard_target == Some(key)
            && let Some(window) = self.windows.get_mut(&key)
        {
            window
                .input_from(d.id)
                .push(UiEvent::RelativeMotion(plico::RelativeMotion {
                    delta: event.delta,
                    unaccelerated: event.delta_unaccel,
                    timestamp_us: event.utime,
                }));
        }
    }
}
