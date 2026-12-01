use super::{Devices, Error, State};
use gilrs::{
    Axis, Button, EventType, Gamepad, Gilrs, GilrsBuilder,
    ev::filter::{Filter, axis_dpad_to_button},
};

pub(super) struct Backend(Gilrs);
impl Backend {
    pub fn new() -> Result<Self, Error> {
        GilrsBuilder::new()
            .with_default_filters(false)
            .with_force_feedback(false)
            .set_update_state(false)
            .build()
            .map(Self)
            .map_err(|error| Error {
                message: error.to_string(),
            })
    }
    pub fn poll(&mut self, pads: &mut Devices) {
        while let Some(event) = self
            .0
            .next_event()
            .filter_ev(&axis_dpad_to_button, &mut self.0)
        {
            self.0.update(&event);
            if matches!(event.event, EventType::Disconnected) {
                pads.disconnect(event.id.into());
            } else if matches!(event.event, EventType::Connected) {
                let pad = self.0.gamepad(event.id);
                pads.update(event.id.into(), pad.os_name(), read(&pad));
            }
        }
        for (id, pad) in self.0.gamepads() {
            pads.update(id.into(), pad.os_name(), read(&pad));
        }
    }
}

fn read(pad: &Gamepad<'_>) -> State {
    use Button::*;
    let buttons = [
        South,
        East,
        West,
        North,
        LeftTrigger,
        RightTrigger,
        LeftTrigger2,
        RightTrigger2,
        Select,
        Start,
        LeftThumb,
        RightThumb,
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
        Mode,
    ];
    let mut values = buttons.map(|b| pad.button_data(b).map_or(0., |d| d.value()));
    // The generic Linux layout can expose triggers as Z axes instead of SDL-mapped buttons.
    for (button, axis) in [
        (super::Button::LeftTrigger, Axis::LeftZ),
        (super::Button::RightTrigger, Axis::RightZ),
    ] {
        if let Some(data) = pad.axis_data(axis) {
            values[button as usize] = values[button as usize].max((data.value() + 1.) * 0.5);
        }
    }
    // The hat filter emits standard codes even for generic devices without a button mapping.
    for (i, button) in [
        (super::Button::Right, DPadRight),
        (super::Button::Left, DPadLeft),
        (super::Button::Up, DPadUp),
        (super::Button::Down, DPadDown),
    ] {
        if pad.button_code(button).is_none()
            && let Some(code) = button.to_nec()
            && pad.axis_or_btn_name(code).is_none()
            && let Some(value) = pad.state().button_data(code)
        {
            values[i as usize] = value.value();
        }
    }
    State {
        buttons: values,
        axes: [
            pad.value(Axis::LeftStickX),
            -pad.value(Axis::LeftStickY),
            pad.value(Axis::RightStickX),
            -pad.value(Axis::RightStickY),
        ],
    }
}
