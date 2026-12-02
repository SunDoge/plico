//! Android predictive back, after MyGO ui/touch_back.go at 2b2ff53d.
use super::{PageRef, SLIDE_TIME};
use crate::{Animation, Display, Easing, Engine, Entity, UiContext};

/// Preview notifications preceding a separately dispatched, committed system Back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BackGesture {
    Started,
    Progress(f32),
    Cancelled,
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Tracking,
    Release,
    Settling,
}

#[derive(Debug, Clone, Copy)]
struct Preview {
    owner: Entity,
    progress: f32,
    phase: Phase,
}

#[derive(Debug, Default)]
pub(crate) struct PredictiveBack {
    candidates: Vec<Entity>,
    active: Option<Preview>,
}

impl Engine {
    #[doc(hidden)]
    pub fn back_gesture(&mut self, event: BackGesture) -> bool {
        match (event, &mut self.predictive_back.active) {
            (BackGesture::Started, _) => {
                let Some(owner) =
                    self.predictive_back
                        .candidates
                        .iter()
                        .rev()
                        .copied()
                        .find(|&owner| {
                            std::iter::successors(Some(owner), |&id| self.parent(id)).all(|id| {
                                self.node(id).is_some_and(|n| {
                                    n.style.layout.display != Display::None
                                        && !n.style.disabled
                                        && !n.style.semantic_hidden
                                })
                            })
                        })
                else {
                    return false;
                };
                self.predictive_back.active = Some(Preview {
                    owner,
                    progress: 0.,
                    phase: Phase::Tracking,
                });
            }
            (BackGesture::Progress(value), Some(preview))
                if matches!(preview.phase, Phase::Tracking) && value.is_finite() =>
            {
                preview.progress = value.clamp(0., 1.) * 0.35;
            }
            (BackGesture::Cancelled, Some(preview)) if matches!(preview.phase, Phase::Tracking) => {
                preview.phase = Phase::Release
            }
            _ => return false,
        }
        self.bump_declaration_context();
        true
    }
}

pub(super) struct Presentation<Route> {
    pub preview: Option<(PageRef<Route>, f32)>,
    pub resume: Option<f32>,
}

pub(super) fn presentation<Route>(
    cx: &mut UiContext,
    eligible: bool,
    previous: Option<PageRef<Route>>,
    switched: bool,
    backwards: bool,
) -> Presentation<Route> {
    let owner = cx.parent;
    let state = &mut cx.engine.predictive_back;
    if eligible && previous.is_some() {
        if state.candidates.last() != Some(&owner) {
            state.candidates.retain(|&id| id != owner);
            state.candidates.push(owner);
        }
    } else {
        state.candidates.retain(|&id| id != owner);
    }
    let mut result = Presentation {
        preview: None,
        resume: None,
    };
    let Some(preview) = state.active.filter(|p| p.owner == owner) else {
        return result;
    };
    if !eligible {
        state.active = None;
        return result;
    }
    let value = match preview.phase {
        Phase::Tracking => preview.progress,
        Phase::Release | Phase::Settling => {
            if matches!(preview.phase, Phase::Release) {
                state.active.as_mut().unwrap().phase = Phase::Settling;
                cx.jump("router.back", preview.progress);
            }
            cx.animate_to(
                "router.back",
                0.,
                Animation::tween(SLIDE_TIME, Easing::EaseOut),
            )
        }
    };
    if switched {
        result.resume = backwards.then_some(value);
        cx.engine.predictive_back.active = None;
    } else if !matches!(preview.phase, Phase::Tracking) && cx.settled("router.back") {
        cx.engine.predictive_back.active = None;
    } else {
        result.preview = previous.map(|page| (page, value));
    }
    result
}

impl PredictiveBack {
    pub(crate) fn remove(&mut self, owner: Entity) {
        self.candidates.retain(|&id| id != owner);
        if self.active.is_some_and(|preview| preview.owner == owner) {
            self.active = None;
        }
    }
}
