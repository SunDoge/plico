use crate::{Animation, motion::ValueChannel};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

/// How an element is aligned inside an enclosing scrollport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAlign {
    /// Move only as far as needed to show the element.
    #[default]
    Nearest,
    Start,
    Center,
    End,
}

/// Requested alignment and motion for revealing a placed element.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollIntoViewOptions {
    /// Vertical alignment.
    pub block: ScrollAlign,
    /// Horizontal alignment. Start is on the right in RTL scrollports.
    pub inline: ScrollAlign,
    /// Optional motion. When reduced motion is enabled, the reveal is immediate.
    pub animation: Option<Animation>,
}

/// The most recent scroll position and limits, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollPosition {
    /// Distance from the inline start and the top of the content.
    pub offset: [f32; 2],
    /// Maximum offsets on the horizontal and vertical axes.
    pub maximum: [f32; 2],
}

/// Scroll feedback and one-shot scroll requests for a tracked scroll area.
///
/// Keep one state per area in the view. Clones refer to the same area.
#[derive(Clone, Default)]
pub struct ScrollState(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    position: Option<ScrollPosition>,
    request: Option<ScrollRequest>,
}

impl ScrollState {
    /// Last position reported by layout. Before mounting, both axes are zero.
    pub fn position(&self) -> ScrollPosition {
        self.0.lock().unwrap().position.unwrap_or_default()
    }

    /// Request an immediate scroll the next time the view is laid out.
    ///
    /// The horizontal axis is relative to the inline start. Use `f32::MAX`
    /// to reach the current end of an axis. Nonfinite coordinates are ignored.
    pub fn scroll_to(&self, x: f32, y: f32) {
        self.request(x, y, None);
    }

    /// Animate to an offset using the runtime clock. Reduced motion jumps to
    /// the destination. Direct scrolling takes over from the animation.
    pub fn animate_to(&self, x: f32, y: f32, animation: Animation) {
        animation.validate();
        self.request(x, y, Some(animation));
    }

    fn request(&self, x: f32, y: f32, animation: Option<Animation>) {
        if x.is_finite() && y.is_finite() {
            self.0.lock().unwrap().request = Some(ScrollRequest {
                offset: [x.max(0.), y.max(0.)],
                animation,
            });
        }
    }

    pub(crate) fn same_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn take_request(&self, restore: bool) -> Option<ScrollRequest> {
        let mut state = self.0.lock().unwrap();
        state.request.take().or_else(|| {
            state
                .position
                .filter(|_| restore)
                .map(|position| ScrollRequest {
                    offset: position.offset,
                    animation: None,
                })
        })
    }

    pub(crate) fn report(&self, position: ScrollPosition) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.position == Some(position) {
            return false;
        }
        state.position = Some(position);
        true
    }
}

#[doc(hidden)]
pub struct ScrollRequest {
    pub offset: [f32; 2],
    pub animation: Option<Animation>,
}

/// Host-owned sampling for a tracked scroll area. Both axes use the same
/// motion channels as the rest of the framework.
///
/// Reference: MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20`,
/// `ui/scroll.go` (`ScrollTo` and `glide`), MIT; see `licenses/MyGo-MIT.txt`.
#[doc(hidden)]
pub struct TrackedScrollMotion {
    state: Option<ScrollState>,
    channels: [ValueChannel; 2],
    target: [f32; 2],
    animation: Animation,
}

impl TrackedScrollMotion {
    pub fn new(
        state: Option<ScrollState>,
        offset: [f32; 2],
        now: Duration,
        target: [f32; 2],
        animation: Animation,
    ) -> Self {
        Self {
            state,
            channels: offset.map(|value| ValueChannel::new(value, now)),
            target,
            animation,
        }
    }

    pub fn belongs_to(&self, state: &ScrollState) -> bool {
        self.state
            .as_ref()
            .is_some_and(|bound| bound.same_storage(state))
    }

    pub fn is_bound(&self) -> bool {
        self.state.is_some()
    }

    pub fn binding_is_current(&self, state: Option<&ScrollState>) -> bool {
        self.state.is_none() || state.is_some_and(|state| self.belongs_to(state))
    }

    pub fn bind(&mut self, state: Option<ScrollState>) {
        self.state = state;
    }

    pub fn retarget(&mut self, target: [f32; 2], animation: Animation) {
        self.target = target;
        self.animation = animation;
    }

    pub fn sample(&mut self, now: Duration, maximum: [f32; 2], reduced: bool) -> ([f32; 2], bool) {
        if reduced {
            return (self.target, false);
        }
        let mut active = false;
        let offset = std::array::from_fn(|axis| {
            let target = self.target[axis].min(maximum[axis]);
            let (value, moving) = self.channels[axis].sample(now, target, self.animation, false);
            active |= moving;
            value.clamp(0., maximum[axis])
        });
        (offset, active)
    }
}
