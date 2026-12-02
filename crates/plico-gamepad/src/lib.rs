//! Poll a standard Xbox/W3C-layout gamepad snapshot once per frame.
//! Adapted from MyGO plugins/game/gamepad at 2b2ff53d (MIT, licenses/MyGo-MIT.txt).
use std::sync::{Arc, RwLock};

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
#[path = "desktop.rs"]
mod backend;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[path = "browser.rs"]
mod backend;
#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    all(target_arch = "wasm32", target_os = "unknown")
)))]
#[path = "stub.rs"]
mod backend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Button {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Back,
    Start,
    LeftStickButton,
    RightStickButton,
    Up,
    Down,
    Left,
    Right,
    Guide,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

pub const DEADZONE: f32 = 0.15;
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct State {
    pub buttons: [f32; 17],
    /// Raw coordinates prior to radial deadzone. Right and down are positive.
    pub axes: [f32; 4],
}
impl State {
    pub fn value(self, button: Button) -> f32 {
        self.buttons[button as usize]
    }
    pub fn pressed(self, button: Button) -> bool {
        self.value(button) >= 0.25
    }
    pub fn just_pressed(self, last: Self, button: Button) -> bool {
        self.pressed(button) && !last.pressed(button)
    }
    pub fn just_released(self, last: Self, button: Button) -> bool {
        !self.pressed(button) && last.pressed(button)
    }
    pub fn axis(self, axis: Axis) -> f32 {
        self.axes[axis as usize]
    }
    pub fn left_stick(self) -> [f32; 2] {
        stick(self.axes[0], self.axes[1])
    }
    pub fn right_stick(self) -> [f32; 2] {
        stick(self.axes[2], self.axes[3])
    }
}
fn stick(x: f32, y: f32) -> [f32; 2] {
    let m = x.hypot(y);
    if m < DEADZONE {
        return [0., 0.];
    }
    let gain = ((m - DEADZONE) / (1. - DEADZONE)).min(1.) / m;
    [x * gain, y * gain]
}

/// A handle stays disconnected once this connection ends, even if the same device reconnects.
#[derive(Clone, Debug)]
pub struct Pad(Arc<Device>);
#[derive(Debug)]
struct Device {
    #[cfg(any(
        test,
        target_os = "linux",
        target_os = "macos",
        target_os = "windows",
        all(target_arch = "wasm32", target_os = "unknown")
    ))]
    id: usize,
    name: String,
    state: RwLock<Option<State>>,
}
impl Pad {
    pub fn name(&self) -> &str {
        &self.0.name
    }
    pub fn connected(&self) -> bool {
        self.0.state.read().unwrap().is_some()
    }
    pub fn state(&self) -> State {
        self.0.state.read().unwrap().unwrap_or_default()
    }
    pub fn same_connection(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Default)]
struct Devices(Vec<Pad>);
#[cfg(any(
    test,
    target_os = "linux",
    target_os = "macos",
    target_os = "windows",
    all(target_arch = "wasm32", target_os = "unknown")
))]
impl Devices {
    fn disconnect(&mut self, id: usize) {
        self.0.retain(|p| {
            if p.0.id == id {
                *p.0.state.write().unwrap() = None;
                false
            } else {
                true
            }
        });
    }
    fn update(&mut self, id: usize, name: &str, state: State) {
        if let Some(existing) = self.0.iter().find(|p| p.0.id == id) {
            if existing.name() == name {
                *existing.0.state.write().unwrap() = Some(state);
                return;
            }
            self.disconnect(id);
        }
        self.0.push(Pad(Arc::new(Device {
            id,
            name: name.into(),
            state: RwLock::new(Some(state)),
        })));
    }
}
impl Drop for Devices {
    fn drop(&mut self) {
        for p in &self.0 {
            *p.0.state.write().unwrap() = None;
        }
    }
}

#[derive(Debug, snafu::Snafu)]
#[snafu(display("gamepad initialization failed: {message}"))]
pub struct Error {
    message: String,
}

/// Application-owned polling session. Cloned pad handles are safe to inspect between polls.
pub struct Gamepads {
    backend: backend::Backend,
    devices: Devices,
}
impl Gamepads {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            backend: backend::Backend::new()?,
            devices: Devices::default(),
        })
    }
    /// Refresh all connected controllers, preserving their connection order.
    pub fn poll(&mut self) -> &[Pad] {
        self.backend.poll(&mut self.devices);
        &self.devices.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_include_quarter_threshold_and_raw_coordinates_remain_unfiltered() {
        let mut s = State::default();
        let idle = s;
        s.buttons[Button::LeftTrigger as usize] = 0.249;
        assert!(!s.pressed(Button::LeftTrigger));
        s.buttons[Button::LeftTrigger as usize] = 0.25;
        assert!(s.just_pressed(idle, Button::LeftTrigger));
        assert!(!s.just_pressed(s, Button::LeftTrigger));
        assert!(idle.just_released(s, Button::LeftTrigger));
        s.axes = [0.1, 0., 1., 1.];
        assert_eq!(s.axis(Axis::LeftX), 0.1);
        assert_eq!(s.left_stick(), [0., 0.]);
        assert!((s.right_stick()[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        s.axes = [DEADZONE + 0.425, 0., 0., -1.];
        assert!((s.left_stick()[0] - 0.5).abs() < 1e-6);
        assert_eq!(s.right_stick(), [0., -1.]);
    }
    #[test]
    fn disappearing_replaced_and_dropped_devices_leave_neutral_handles() {
        let mut pads = Devices::default();
        let mut pressed = State::default();
        pressed.buttons[0] = 1.;
        pads.update(8, "A", pressed);
        pads.update(1, "B", pressed);
        let a = pads.0[0].clone();
        pads.update(8, "A", State::default());
        assert!(a.same_connection(&pads.0[0]));
        assert!(!a.state().pressed(Button::South));
        pads.update(8, "New", pressed);
        assert!(!a.connected());
        assert_eq!(pads.0[0].name(), "B");
        let new = pads.0[1].clone();
        drop(pads);
        assert!(!new.connected());
        assert_eq!(new.state(), State::default());
    }
}
