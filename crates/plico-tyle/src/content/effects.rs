//! Stateful effects run at the retained mount site. No VM callback is retained
//! by a widget and unchanged observations never dispatch another update.
use super::UiProperty as P;
use plico::{Animated, Animation};
use plico_tree::{LivePose, Response, Ui, widgets::Flex};

pub(super) fn observe(
    ui: &mut Ui<'_>,
    key: u64,
    props: &[P],
    response: Response,
    actions: &mut Vec<String>,
) {
    if !props.iter().any(|p| {
        matches!(
            p,
            P::OnHover { .. } | P::OnPress { .. } | P::OnFocus { .. } | P::OnSecondaryClick(_)
        )
    }) {
        return;
    }
    ui.__with_component_site(key, |ui| {
        ui.local(
            || [false; 3],
            |previous, _| {
                let current = [response.hovered(), response.pressed(), response.focused()];
                for prop in props {
                    let (index, on, off) = match prop {
                        P::OnHover { entered, left } => (0, entered, left),
                        P::OnPress { down, up } => (1, down, up),
                        P::OnFocus { gained, lost } => (2, gained, lost),
                        P::OnSecondaryClick(action) if response.secondary_clicked() => {
                            actions.push(action.clone());
                            continue;
                        }
                        _ => continue,
                    };
                    if previous[index] != current[index] {
                        let action = if current[index] { on } else { off };
                        if !action.is_empty() {
                            actions.push(action.clone());
                        }
                    }
                }
                *previous = current;
            },
        )
    });
}

pub(super) fn scroll(
    ui: &mut Ui<'_>,
    key: u64,
    props: &[P],
    (offset, max, back): (f32, f32, bool),
    refreshed: bool,
    actions: &mut Vec<String>,
) {
    let (mut scroll, mut viewport) = (None, None);
    for prop in props {
        match prop {
            P::OnScroll(prefix) => scroll = Some(prefix),
            P::OnViewport(prefix) => viewport = Some(prefix),
            P::OnPullToRefresh(action) if refreshed => actions.push(action.clone()),
            _ => {}
        }
    }
    if scroll.is_none() && viewport.is_none() {
        return;
    }
    ui.__with_component_site(key, |ui| {
        ui.local(
            || None::<(f32, f32)>,
            |last, _| {
                if let Some(prefix) = scroll
                    && last.unwrap_or_default().0 != offset
                {
                    actions.push(format!("{prefix}{offset}"));
                }
                if let Some(prefix) = viewport
                    && *last != Some((offset, max))
                {
                    actions.push(format!("{prefix}{offset},{max},{back}"));
                }
                *last = Some((offset, max));
            },
        );
    });
}

fn track<const N: usize>(
    ui: &mut Ui<'_>,
    key: u64,
    targets: [f32; N],
    animation: Animation,
) -> [Animated; N] {
    ui.__with_component_site(key, |ui| {
        ui.local(
            || targets.map(|v| Animated::new(v.into())),
            |tracks, ui| {
                for (track, target) in tracks.iter_mut().zip(targets) {
                    let target = target as f64;
                    if ui.display_preferences().reduce_motion {
                        track.snap(target);
                    } else if target != track.target() {
                        if animation.duration.is_zero() {
                            track.retarget_spring(ui.now(), target, animation.spring.physics());
                        } else {
                            track.retarget(ui.now(), target, animation.duration, animation.ease);
                        }
                    }
                }
                *tracks
            },
        )
    })
}

pub(super) fn live(ui: &mut Ui<'_>, key: u64, properties: &[P], mut layout: Flex) -> Flex {
    // As for ordinary setters, the last value wins. Allocate each local once.
    let (mut pose, mut alpha_bound) = (false, false);
    for prop in properties.iter().rev() {
        match prop {
            P::LivePose {
                x,
                y,
                scale,
                motion,
            } if !pose => {
                pose = true;
                let [x, y, scale] = track(ui, key ^ 0x504f5345, [*x, *y, *scale], motion.native());
                layout = layout.live_pose(LivePose { x, y, scale });
            }
            P::LiveOpacity { alpha, motion } if !alpha_bound => {
                alpha_bound = true;
                let [opacity] = track(ui, key ^ 0x414c5048, [*alpha], motion.native());
                layout = layout.live_opacity(opacity);
            }
            _ => (),
        }
    }
    layout
}

pub(super) fn after_mount(
    ui: &mut Ui<'_>,
    key: u64,
    id: plico_tree::NodeId,
    props: &[P],
    actions: &mut Vec<String>,
) {
    let mut layout = None;
    for property in props {
        match property {
            P::RevealInScroll(true) => ui.reveal_in_scroll(id),
            P::RequestFocus(true) => ui.request_focus(id),
            P::OnLayout(prefix) => layout = Some(prefix),
            _ => {}
        }
    }
    let Some(prefix) = layout else { return };
    // Record committed geometry only. Never send the pre-layout zero rect or
    // invoke the script from a layout callback.
    ui.__with_component_site(key ^ 0x52454354, |ui| {
        ui.local(
            || {
                (
                    std::rc::Rc::new(std::cell::Cell::new(None::<[f64; 4]>)),
                    None,
                )
            },
            |(pending, last), ui| {
                if let Some([x, y, w, h]) = pending.take() {
                    *last = Some([x, y, w, h]);
                    actions.push(format!("{prefix}{x},{y},{w},{h}"));
                }
                let last = *last;
                let pending = pending.clone();
                ui.observe_layout(move |get| {
                    let Some(rect) = get(id) else { return false };
                    let next = [rect.x0, rect.y0, rect.width(), rect.height()];
                    if last == Some(next) || !next.iter().all(|x| x.is_finite()) {
                        return false;
                    }
                    pending.set(Some(next));
                    true
                });
            },
        );
    });
}

// Group state belongs to the parent. Changing unrelated styles must not
// reissue enter actions, so identify observations independently of their index.
pub(super) fn within(ui: &mut Ui<'_>, props: &[P], actions: &mut Vec<String>) {
    let (mut visibility, mut hover, mut pointer, mut navigation) = (false, false, false, false);
    for prop in props.iter().rev() {
        let (kind, active, entered, left) = match prop {
            P::OnPointer(prefix) if !pointer => {
                pointer = true;
                let position = ui.pointer_within();
                ui.__with_component_site(3, |ui| {
                    ui.local(
                        || None,
                        |last, _| {
                            if *last != position {
                                *last = position;
                                actions.push(match position {
                                    Some(p) => format!("{prefix}{},{}", p.x, p.y),
                                    None => format!("{prefix}leave"),
                                });
                            }
                        },
                    )
                });
                continue;
            }
            P::OnNavigation(prefix) if !navigation => {
                navigation = true;
                if let Some(key) = navigation_key(ui) {
                    actions.push(format!("{prefix}{key}"));
                }
                continue;
            }
            P::OnInView {
                amount,
                margin,
                entered,
                left,
            } if !visibility => {
                visibility = true;
                (1, ui.in_view(*amount, margin.native()), entered, left)
            }
            P::OnHoverWithin { entered, left } if !hover => {
                hover = true;
                (2, ui.hover_within(), entered, left)
            }
            _ => continue,
        };
        ui.__with_component_site(kind, |ui| {
            ui.local(
                || false,
                |last, _| {
                    if *last != active {
                        *last = active;
                        let action = if active { entered } else { left };
                        if !action.is_empty() {
                            actions.push(action.clone());
                        }
                    }
                },
            );
        });
    }
}

// Only unhandled navigation keys from the focused subtree. No character
// input or platform shortcut is delivered through this subscription.
fn navigation_key(ui: &mut Ui<'_>) -> Option<&'static str> {
    use plico::{Modifiers, Shortcut};
    const NAMES: [&str; 8] = [
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
        "Home",
        "End",
        "PageUp",
        "PageDown",
    ];
    const KEYS: [Shortcut; NAMES.len()] = {
        let mut keys = [Shortcut::new("", Modifiers::empty()); NAMES.len()];
        let mut i = 0;
        while i < NAMES.len() {
            keys[i] = Shortcut::new(NAMES[i], Modifiers::empty()).repeating();
            i += 1;
        }
        keys
    };
    let key = ui.scoped_shortcuts(&KEYS)?;
    KEYS.iter().position(|k| *k == key).map(|i| NAMES[i])
}
