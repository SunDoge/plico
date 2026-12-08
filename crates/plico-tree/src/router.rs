//! Retained page presentation and Android predictive Back.
//! Follows MyGO ui/router.go and ui/touch_back.go at e577a4d7.
use std::time::Duration;

use plico::{
    Animation, BackGesture, Direction, DisplayPreferences, Easing, KeyEvent, RouterTransition,
    ValueChannel,
};

use crate::{NodeId, Ui, Widget, widgets::column};

mod page;
use page::{Page, Pose};

const SLIDE: Animation = Animation::tween(Duration::from_millis(250), Easing::EaseOut);
const FADE: Animation = Animation::tween(Duration::from_millis(150), Easing::EaseOut);
const RETAINED_NEIGHBORS: usize = 10;

#[derive(Default)]
enum Gesture {
    #[default]
    Idle,
    Tracking(f32),
    Cancelling(Box<ValueChannel>),
}

impl Gesture {
    fn progress(&mut self, now: Duration) -> (Option<f32>, bool) {
        match self {
            Self::Idle => (None, false),
            Self::Tracking(progress) => (Some(*progress), false),
            Self::Cancelling(channel) => {
                let (progress, moving) = channel.sample(now, 0., SLIDE, false);
                if moving {
                    (Some(progress), true)
                } else {
                    *self = Self::Idle;
                    (None, false)
                }
            }
        }
    }
}

struct Transition {
    outgoing: u64,
    direction: i8,
    progress: ValueChannel,
}

struct MountedPage {
    key: u64,
    node: NodeId,
    focus: Option<NodeId>,
}

#[derive(Default)]
struct Presentation {
    current: Option<u64>,
    transition: Option<Box<Transition>>,
    gesture: Gesture,
    mounted: Vec<MountedPage>,
}

/// Typed navigation history with a retained Tree page host.
pub struct Router<Route> {
    /// Navigation history and transition policy shared with the immediate router.
    pub history: plico::Router<Route>,
    presentation: Presentation,
}

impl<Route: Copy + Eq + Default + 'static> Default for Router<Route> {
    fn default() -> Self {
        Self::new(Route::default())
    }
}

impl<Route: Copy + Eq + 'static> Router<Route> {
    pub fn new(route: Route) -> Self {
        Self {
            history: plico::Router::new(route),
            presentation: Presentation::default(),
        }
    }

    pub fn handle_key_event(&mut self, event: &KeyEvent) -> bool {
        self.history.handle_key_event(event)
    }

    /// Forward this from `TreeView::on_back_gesture` for the active page host.
    pub fn back_gesture(
        &mut self,
        event: BackGesture,
        now: Duration,
        preferences: DisplayPreferences,
    ) -> bool {
        if preferences.reduce_motion || self.history.transition != RouterTransition::Auto {
            self.presentation.gesture = Gesture::Idle;
            return false;
        }
        let gesture = &mut self.presentation.gesture;
        match (event, &mut *gesture) {
            (BackGesture::Started, _) if self.history.can_back() => {
                *gesture = Gesture::Tracking(0.)
            }
            (BackGesture::Progress(value), Gesture::Tracking(progress)) if value.is_finite() => {
                *progress = value.clamp(0., 1.) * 0.35;
            }
            (BackGesture::Cancelled, Gesture::Tracking(progress)) => {
                let mut channel = ValueChannel::new(*progress, now);
                channel.sample(now, 0., SLIDE, false);
                *gesture = Gesture::Cancelling(Box::new(channel));
            }
            _ => return false,
        }
        true
    }

    /// Declare the current page. Previously mounted neighbors retain their nodes.
    /// Return navigation actions from the active page and apply them after `show`.

    pub fn show<R>(&mut self, ui: &mut Ui<'_>, mut page: impl FnMut(&mut Ui<'_>, Route) -> R) -> R {
        let snapshot = self.history.view();
        let (keys, cursor) = snapshot.history_keys();
        let current = snapshot.page_key();
        let style = self.history.transition;
        let reduced = ui.display_preferences().reduce_motion;
        let state = &mut self.presentation;
        state
            .mounted
            .retain(|entry| ui.tree.get_pod(entry.node).is_some());
        if state.current.is_some() && state.mounted.is_empty() {
            *state = Presentation::default();
        }
        let outgoing = state.current.replace(current).filter(|&key| key != current);
        if reduced || style != RouterTransition::Auto {
            state.gesture = Gesture::Idle;
        }
        if reduced || style == RouterTransition::None {
            state.transition = None;
        }
        let (preview, cancelling) = state.gesture.progress(ui.now());
        if let Some(outgoing) = outgoing {
            let resume = preview.filter(|_| snapshot.navigation_direction() < 0);
            state.gesture = Gesture::Idle;
            state.transition = (!reduced && style != RouterTransition::None).then(|| {
                let direction = if resume.is_some() {
                    -1
                } else if style == RouterTransition::Slide {
                    if snapshot.navigation_direction() < 0 {
                        -1
                    } else {
                        1
                    }
                } else {
                    0
                };
                Box::new(Transition {
                    outgoing,
                    direction,
                    progress: ValueChannel::new(resume.unwrap_or(0.), ui.now()),
                })
            });
        }
        let mut current_pose = Pose::CURRENT;
        let mut companion = None;
        let mut moving = cancelling && outgoing.is_none();
        let mut current_on_top = true;
        let direction = match ui.env::<Direction>() {
            Some(Direction::Rtl) => -1.,
            _ => 1.,
        };
        if let Some(transition) = &mut state.transition {
            let animation = self
                .history
                .animation
                .unwrap_or(if transition.direction == 0 {
                    FADE
                } else {
                    SLIDE
                });
            let (progress, active) = transition.progress.sample(ui.now(), 1., animation, false);
            moving |= active;
            if !active {
                state.transition = None;
            } else {
                let progress = progress.clamp(0., 1.);
                match transition.direction {
                    0 => current_pose.opacity = progress,
                    -1 => {
                        current_on_top = false;
                        current_pose = Pose::lower(1. - progress, direction, true);
                        companion =
                            Some((transition.outgoing, Pose::upper(progress, direction, false)));
                    }
                    _ => {
                        current_pose = Pose::upper(1. - progress, direction, true);
                        companion =
                            Some((transition.outgoing, Pose::lower(progress, direction, false)));
                    }
                }
            }
        } else if let Some(progress) = preview.filter(|_| outgoing.is_none())
            && let Some(previous) = cursor.checked_sub(1)
        {
            current_pose = Pose::upper(progress, direction, true);
            companion = Some((keys[previous], Pose::lower(1. - progress, direction, false)));
        }
        if moving {
            ui.request_animation_frame();
        }

        let focused = ui.tree.focused;
        let popup_focus =
            focused.is_some()
                && (focused == ui.tree.focus_restored_from_popup
                    || ui.tree.overlays.iter().any(|&overlay| {
                        focused.is_some_and(|id| ui.tree.contains_node(overlay, id))
                    }));
        let mut restore_focus = outgoing.is_some() && (focused.is_none() || popup_focus);
        if let Some(old) =
            outgoing.and_then(|key| state.mounted.iter_mut().find(|entry| entry.key == key))
            && let Some(focused) = focused.filter(|&id| ui.tree.contains_node(old.node, id))
        {
            old.focus = Some(focused);
            restore_focus = true;
        }

        let hidden: Vec<_> = (1..keys.len())
            .flat_map(|distance| [cursor.checked_sub(distance), cursor.checked_add(distance)])
            .flatten()
            .filter_map(|index| keys.get(index).copied())
            .filter(|&key| companion.is_none_or(|(visible, _)| key != visible))
            .filter(|&key| state.mounted.iter().any(|entry| entry.key == key))
            .take(RETAINED_NEIGHBORS)
            .collect();
        state.mounted.retain(|entry| {
            entry.key == current
                || companion.is_some_and(|(key, _)| entry.key == key)
                || hidden.contains(&entry.key)
        });

        column()
            .size_full()
            .clip(true)
            .show(ui, |ui| {
                for key in hidden {
                    ui.widget(Page::new(key, Pose::HIDDEN));
                }

                let show_companion = |ui: &mut Ui<'_>, state: &mut Presentation, page: &mut _| {
                    if let Some((key, pose)) = companion {
                        let (node, ()) = ui.widget(Page::new(key, pose));
                        if !state.mounted.iter().any(|entry| entry.key == key)
                            && let Some(route) = keys
                                .iter()
                                .position(|&id| id == key)
                                .map(|index| self.history.history()[index])
                        {
                            ui.with_parent(node, |ui| paint_initial_page(ui, page, route));
                            state.mounted.push(MountedPage {
                                key,
                                node,
                                focus: None,
                            });
                        }
                    }
                };
                if current_on_top {
                    show_companion(ui, state, &mut page);
                }
                let title = self.history.title();
                let (node, (), result) = ui
                    .container(Page::new(current, current_pose).title(title), |ui| {
                        page(ui, self.history.current())
                    });
                let entry = if let Some(entry) =
                    state.mounted.iter_mut().find(|entry| entry.key == current)
                {
                    entry
                } else {
                    state.mounted.push(MountedPage {
                        key: current,
                        node,
                        focus: None,
                    });
                    state.mounted.last_mut().unwrap()
                };
                entry.node = node;
                if restore_focus && ui.tree.focused == focused {
                    let focus = entry.focus.filter(|&id| {
                        ui.tree.contains_node(node, id)
                            && !ui.tree.is_inert(id)
                            && ui
                                .tree
                                .get_pod(id)
                                .and_then(|pod| pod.widget.as_deref())
                                .is_some_and(Widget::focusable)
                    });
                    ui.request_focus(focus.unwrap_or(node));
                } else if outgoing.is_some()
                    && ui.tree.focused == focused
                    && let Some(title) = title
                {
                    ui.announce(title);
                }
                if !current_on_top {
                    show_companion(ui, state, &mut page);
                }
                result
            })
            .inner
    }
}

fn paint_initial_page<Route, R>(
    ui: &mut Ui<'_>,
    page: &mut impl FnMut(&mut Ui<'_>, Route) -> R,
    route: Route,
) {
    page(ui, route);
}
