use super::{Devices, Error, State};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Gamepad, GamepadButton};

pub(super) struct Backend {
    window: Option<web_sys::Window>,
    disconnected: Rc<RefCell<Vec<(usize, String)>>>,
    listener: Closure<dyn FnMut(web_sys::GamepadEvent)>,
}
impl Backend {
    pub fn new() -> Result<Self, Error> {
        let window = web_sys::window();
        let disconnected = Rc::new(RefCell::new(Vec::new()));
        let queue = Rc::clone(&disconnected);
        let listener = Closure::new(move |event: web_sys::GamepadEvent| {
            if let Some(pad) = event.gamepad() {
                queue.borrow_mut().push((pad.index() as usize, pad.id()));
            }
        });
        if let Some(w) = &window {
            w.add_event_listener_with_callback(
                "gamepaddisconnected",
                listener.as_ref().unchecked_ref(),
            )
            .map_err(|e| Error {
                message: format!("{e:?}"),
            })?;
        }
        Ok(Self {
            window,
            disconnected,
            listener,
        })
    }
    pub fn poll(&mut self, pads: &mut Devices) {
        for (id, name) in self.disconnected.borrow_mut().drain(..) {
            if pads.0.iter().any(|p| p.0.id == id && p.name() == name) {
                pads.disconnect(id);
            }
        }
        let list = self
            .window
            .as_ref()
            .and_then(|window| window.navigator().get_gamepads().ok());
        let mut present = Vec::new();
        if let Some(list) = list {
            for g in list.iter().filter(|g| !g.is_null() && !g.is_undefined()) {
                let pad = g.unchecked_into::<Gamepad>();
                if !pad.connected() {
                    continue;
                }
                let id = pad.index() as usize;
                let mut state = State::default();
                for (slot, btn) in state.buttons.iter_mut().zip(pad.buttons().iter()) {
                    let btn = btn.unchecked_into::<GamepadButton>();
                    let value = btn.value() as f32;
                    *slot = if value == 0. && btn.pressed() {
                        1.
                    } else {
                        value.clamp(0., 1.)
                    };
                }
                for (slot, axis) in state.axes.iter_mut().zip(pad.axes().iter()) {
                    *slot = axis.as_f64().unwrap_or(0.).clamp(-1., 1.) as f32;
                }
                pads.update(id, &pad.id(), state);
                present.push(id);
            }
        }
        let gone: Vec<_> = pads
            .0
            .iter()
            .map(|p| p.0.id)
            .filter(|id| !present.contains(id))
            .collect();
        for id in gone {
            pads.disconnect(id);
        }
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        if let Some(w) = &self.window {
            let _ = w.remove_event_listener_with_callback(
                "gamepaddisconnected",
                self.listener.as_ref().unchecked_ref(),
            );
        }
    }
}
