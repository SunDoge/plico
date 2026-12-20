use super::*;
use plico_renderer::KeyPhase;
use plico_window::WindowEvent;
use popup_window::native::MenuSource;
use std::{cell::Cell, time::Duration};
type Key = WindowResourceKey;

pub(super) struct Popup {
    pub key: Key,
    owner: Key,
    requester: Key,
    id: crate::EffectId,
    result: Rc<Cell<Option<String>>>,
    grab_seat: Option<u32>,
    seen_focus: bool,
    focus_loss_deadline: Option<Instant>,
}
impl Desktop {
    pub(super) fn poll_menu_focus(&mut self, now: Instant) -> Option<Duration> {
        let popup = self.popup.as_mut()?;
        if self.driver.keyboard_focused(popup.owner, popup.grab_seat)
            || self.driver.keyboard_focused(popup.key, popup.grab_seat)
        {
            popup.seen_focus = true;
            popup.focus_loss_deadline = None;
            return None;
        }
        if !popup.seen_focus {
            return None;
        }
        // A Wayland leave and the corresponding enter can arrive in separate
        // dispatches when focus moves between the parent and its menu.
        let deadline = *popup
            .focus_loss_deadline
            .get_or_insert_with(|| now + Duration::from_millis(40));
        if now < deadline {
            return Some(deadline - now);
        }
        self.dismiss_popup();
        Some(Duration::ZERO)
    }

    pub(super) fn dismiss_popup(&mut self) {
        let Some(p) = self.popup.take() else { return };
        self.apps.remove(&p.key);
        self.driver.remove(p.key);
        self.release(p.key);
        if let Some(app) = self.apps.get_mut(&p.requester) {
            app.complete_menu(
                p.id,
                crate::EffectResult::ContextMenuSelection(p.result.take()),
            );
            self.driver.request_redraw(p.requester);
        }
    }
    pub(super) fn dismiss_related(&mut self, key: Key) {
        if self
            .popup
            .as_ref()
            .is_some_and(|p| p.owner == key || p.requester == key || p.key == key)
        {
            self.dismiss_popup();
        }
    }
    pub(super) fn open_popup(
        &mut self,
        requester: Key,
        id: crate::EffectId,
        menu: &crate::ContextMenuRequest,
    ) {
        self.dismiss_popup();
        let owner = menu.window_id;
        let result = Rc::new(Cell::new(None));
        let opened = || {
            let app = self.apps.get(&owner).ok_or("missing popup owner")?;
            let anchor = menu.position.as_ref().map_or(
                [app.pointer_position.x as i32, app.pointer_position.y as i32],
                |p| [p.x, p.y],
            );
            let transparent = self.driver.transparent_popups();
            let text = self.driver.text(owner).ok_or("missing popup surface")?;
            let dark = app.window_metrics.color_scheme == Some(plico_renderer::ColorScheme::Dark);
            let (source, opts) = MenuSource::new(text, menu, result.clone(), dark, transparent);
            let key = self.reserve();
            let grab_seat =
                match self
                    .driver
                    .popup(key, owner, opts.clone(), anchor, menu.right_to_left)
                {
                    Ok(seat) => seat,
                    Err(e) => {
                        self.release(key);
                        return Err(e.to_string());
                    }
                };
            self.attach(key, Box::new(source), opts);
            self.popup = Some(Popup {
                key,
                owner,
                requester,
                id,
                result,
                grab_seat,
                seen_focus: self.driver.keyboard_focused(owner, grab_seat),
                focus_loss_deadline: None,
            });
            Ok(())
        };
        let failure = if menu.items.is_empty() {
            Some(crate::EffectResult::ContextMenuSelection(None))
        } else {
            opened().err().map(|message| crate::EffectResult::Error {
                code: crate::EffectErrorCode::PlatformFailure,
                message,
            })
        };
        if let Some(error) = failure
            && let Some(app) = self.apps.get_mut(&requester)
        {
            app.complete_menu(id, error);
            self.driver.request_redraw(requester);
        }
    }
    pub(super) fn route_menu_input(&mut self) {
        let Some(popup) = &self.popup else { return };
        let (owner, key) = (popup.owner, popup.key);
        let seat = popup.grab_seat;
        let Some(events) = self.driver.events(owner).map(|q| &mut q.0) else {
            return;
        };
        let Some(keys) = forward_owner_input(events, seat) else {
            self.dismiss_popup();
            return;
        };
        if let Some(events) = self.driver.events(key) {
            if let Some(seat) = seat {
                events.0.retain(|packet| {
                    packet.seat == seat
                        || !matches!(
                            packet.event,
                            UiEvent::Key(_)
                                | UiEvent::Pointer(_)
                                | UiEvent::Wheel(_)
                                | UiEvent::TabletPad(_)
                                | UiEvent::Ime(_)
                                | UiEvent::TextInput(_)
                        )
                });
            }
            events.0.extend(keys);
        }
    }
}

fn forward_owner_input(
    events: &mut Vec<WindowEvent>,
    grab_seat: Option<u32>,
) -> Option<Vec<WindowEvent>> {
    let belongs_to_menu = |packet: &WindowEvent| grab_seat.is_none_or(|seat| seat == packet.seat);
    events.retain_mut(|packet| {
        if belongs_to_menu(packet)
            && let UiEvent::TabletPad(event) = packet.event
        {
            let Some(event) = event.through_modal() else {
                return false;
            };
            packet.event = UiEvent::TabletPad(event);
        }
        true
    });
    if let Some(i) = events.iter().position(|packet| {
        belongs_to_menu(packet)
            && matches!(&packet.event, UiEvent::Pointer(p) if p.phase == PointerPhase::Down)
    }) {
        events.remove(i);
        return None;
    }
    Some(
        events
            .extract_if(.., |packet| {
                belongs_to_menu(packet)
                    && match &packet.event {
                        UiEvent::Key(key) => !(key.synthetic && key.phase == KeyPhase::Up),
                        UiEvent::Ime(_) | UiEvent::TextInput(_) => true,
                        _ => false,
                    }
            })
            .collect(),
    )
}

#[test]
fn grabbed_menu_routes_only_its_seats_input() {
    use plico_renderer::{KeyEvent, Point, PointerEvent};
    let event = |seat, event| WindowEvent {
        seat,
        event,
        stamp: Default::default(),
    };
    let key = |name| UiEvent::Key(KeyEvent::logical(KeyPhase::Down, name, Default::default()));
    let down = || {
        UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Down,
            position: Point { x: 0., y: 0. },
            button: Some(plico_renderer::PointerButton::Primary),
            buttons: 1,
            modifiers: Default::default(),
            properties: Default::default(),
        })
    };
    let mut events = vec![
        event(1, down()),
        event(1, key("Enter")),
        event(0, key("Escape")),
    ];
    let keys = forward_owner_input(&mut events, Some(0)).unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].seat, 0);
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|event| event.seat == 1));
    events.push(event(0, down()));
    assert!(forward_owner_input(&mut events, Some(0)).is_none());
    assert_eq!(events.len(), 2);
    assert!(forward_owner_input(&mut events, None).is_none());
}

#[test]
fn grabbed_menu_leaves_synthetic_key_releases_with_the_owner() {
    let mut key = plico_renderer::KeyEvent::logical(KeyPhase::Up, "Space", Default::default());
    key.synthetic = true;
    let mut events = vec![WindowEvent {
        seat: 0,
        stamp: Default::default(),
        event: UiEvent::Key(key.clone()),
    }];
    assert!(
        forward_owner_input(&mut events, Some(0))
            .unwrap()
            .is_empty()
    );
    assert_eq!(events[0].event, UiEvent::Key(key));
}

#[test]
fn grabbed_menu_blocks_only_its_seats_tablet_pad_actions() {
    use plico_renderer::{TabletPadControl::*, TabletPadEvent};
    let event = |seat, control| WindowEvent {
        seat,
        stamp: Default::default(),
        event: UiEvent::TabletPad(TabletPadEvent {
            device: u64::from(seat),
            control,
        }),
    };
    let button = |pressed| Button { index: 2, pressed };
    let mut events = vec![
        event(0, button(true)),
        event(1, button(true)),
        event(0, button(false)),
        event(0, Focus(false)),
    ];
    assert!(
        forward_owner_input(&mut events, Some(0))
            .unwrap()
            .is_empty()
    );
    let actual = events
        .into_iter()
        .map(|packet| (packet.seat, packet.event))
        .collect::<Vec<_>>();
    let expected = [
        event(1, button(true)),
        event(0, ButtonCancelled { index: 2 }),
        event(0, Focus(false)),
    ]
    .map(|packet| (packet.seat, packet.event));
    assert_eq!(actual, expected);
}
