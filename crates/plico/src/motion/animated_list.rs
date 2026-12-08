//! Keyed one-dimensional layout motion based on MyGO ui/transition.go
//! (2b2ff53d, MIT): move surviving items, collapse entries and retain exits.
use super::{Animation, ValueChannel};
use crate::UiContext;
use std::{cell::RefCell, collections::HashMap, hash::Hash, time::Duration};

/// Presentation of one keyed row or column in logical pixels along the list axis.
#[derive(Clone, Copy, Debug)]
pub struct ListItemFrame<K> {
    pub key: K,
    pub offset: f32,
    pub extent: f32,
    /// From zero to one for entry, and one to zero for exit.
    pub presence: f32,
    /// The item has left the data. Its presentation should ignore input.
    pub exiting: bool,
}

struct Item {
    offset: ValueChannel,
    extent: ValueChannel,
    presence: ValueChannel,
    target_offset: f32,
    target_extent: f32,
    live: bool,
}

pub struct ListState<K> {
    mounted: bool,
    items: HashMap<K, Item>,
    order: Vec<K>,
    next: Vec<K>,
    frames: Vec<ListItemFrame<K>>,
}

impl<K> Default for ListState<K> {
    fn default() -> Self {
        Self {
            mounted: false,
            items: HashMap::new(),
            order: Vec::new(),
            next: Vec::new(),
            frames: Vec::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> ListState<K> {
    pub fn frames(&self) -> &[ListItemFrame<K>] {
        &self.frames
    }

    pub fn sample(
        &mut self,
        targets: impl IntoIterator<Item = (K, f32)>,
        now: Duration,
        animation: Animation,
        reduced: bool,
    ) -> (f32, bool) {
        for item in self.items.values_mut() {
            item.live = false;
        }
        let mut offset = 0.;
        self.next.clear();
        for (key, extent) in targets {
            assert!(
                extent.is_finite() && extent >= 0.,
                "list item extent must be finite and nonnegative"
            );
            let item = self.items.entry(key).or_insert_with(|| Item {
                offset: ValueChannel::new(offset, now),
                extent: ValueChannel::new(if self.mounted { 0. } else { extent }, now),
                presence: ValueChannel::new(if self.mounted { 0. } else { 1. }, now),
                target_offset: offset,
                target_extent: extent,
                live: false,
            });
            assert!(!item.live, "duplicate animated list key");
            item.live = true;
            item.target_offset = offset;
            item.target_extent = extent;
            self.next.push(key);
            offset += extent;
        }
        self.next.extend(
            self.order
                .iter()
                .copied()
                .filter(|key| !self.items[key].live),
        );
        self.mounted = true;
        self.frames.clear();
        self.order.clear();
        let mut total = 0.;
        let mut active = false;
        for &key in &self.next {
            let item = self.items.get_mut(&key).unwrap();
            let (offset, moving) = item
                .offset
                .sample(now, item.target_offset, animation, reduced);
            let (extent, resizing) = item.extent.sample(
                now,
                if item.live { item.target_extent } else { 0. },
                animation,
                reduced,
            );
            let (presence, fading) =
                item.presence
                    .sample(now, if item.live { 1. } else { 0. }, animation, reduced);
            if !item.live && !resizing && !fading {
                self.items.remove(&key);
                continue;
            }
            self.order.push(key);
            let extent = extent.max(0.);
            total += extent;
            active |= moving || resizing || fading;
            self.frames.push(ListItemFrame {
                key,
                offset,
                extent,
                presence: presence.clamp(0., 1.),
                exiting: !item.live,
            });
        }
        (total, active)
    }
}

impl UiContext<'_> {
    /// Animate ordered business keys and their measured or known extents on one
    /// axis. The callback gets the container extent and presentation of each
    /// item, including removed keys until their exit completes. Initial items
    /// appear immediately. Retargets sample the injected clock before changing
    /// destination. Supply row spacing as part of its extent.
    pub fn animated_list<K: Copy + Eq + Hash + 'static, R>(
        &mut self,
        key: &'static str,
        targets: impl IntoIterator<Item = (K, f32)>,
        animation: Animation,
        build: impl FnOnce(&mut Self, f32, &[ListItemFrame<K>]) -> R,
    ) -> R {
        animation.validate();
        let state = self.channel_state(7, key, || RefCell::new(ListState::<K>::default()));
        let slot = state.read();
        let mut state = slot.borrow_mut();
        let (extent, active) = state.sample(
            targets,
            self.now(),
            animation,
            self.display_preferences().reduce_motion,
        );
        if active {
            self.request_animation_frame();
        }
        build(self, extent, &state.frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Easing;

    #[test]
    fn interrupted_exit_reuses_key_and_samples_actual_variable_extents() {
        let animation = Animation::tween(Duration::from_millis(100), Easing::Linear);
        let mut list = ListState::default();
        let mut show = |ms, targets: &[(u8, f32)], reduced| {
            let (height, active) = list.sample(
                targets.iter().copied(),
                Duration::from_millis(ms),
                animation,
                reduced,
            );
            (height, active, list.frames.clone())
        };
        assert_eq!(show(0, &[(1, 20.), (2, 60.)], false).0, 80.);
        show(0, &[(2, 60.)], false);
        let (height, active, frames) = show(50, &[(2, 60.)], false);
        assert!(active);
        assert_eq!(
            (height, frames[0].offset, frames[1].extent),
            (70., 10., 10.)
        );
        assert!(frames[1].exiting);
        let (_, _, returned) = show(50, &[(2, 60.), (1, 40.)], false);
        assert_eq!(
            (returned[1].offset, returned[1].presence, returned[1].extent),
            (0., 0.5, 10.)
        );
        assert!(!returned[1].exiting);
        let (height, active, frames) = show(150, &[(2, 60.), (1, 40.)], false);
        assert!(!active);
        assert_eq!(
            (height, frames[1].offset, frames[1].extent),
            (100., 60., 40.)
        );
        let (height, active, frames) = show(150, &[(1, 25.)], true);
        assert_eq!(frames.len(), 1);
        assert!(!active);
        assert_eq!((height, frames[0].offset), (25., 0.));
    }
}
