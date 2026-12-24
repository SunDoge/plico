use plico_renderer::{PointerPhase, Scene, UiEvent, theme_transition::ThemeTransition};

use super::{Size, TreeSource, TreeView};

impl<V: TreeView, const CHECKPOINTS: bool> TreeSource<V, CHECKPOINTS> {
    pub(super) fn enable_theme_transition(&mut self) {
        let duration = self.view.theme_transition_duration();
        if !duration.is_zero() {
            let mut transition = Box::<ThemeTransition>::default();
            transition.set_duration(duration);
            self.theme_transition = Some(transition);
        }
    }

    pub(super) fn theme_transition_active(&self) -> bool {
        self.theme_transition
            .as_ref()
            .is_some_and(|transition| transition.active())
    }

    pub(super) fn update_theme_origin(&mut self, event: &UiEvent) {
        if let Some(transition) = &mut self.theme_transition
            && let UiEvent::Pointer(pointer) = event
            && pointer.phase == PointerPhase::Up
        {
            transition.set_origin(pointer.position.x, pointer.position.y);
        }
    }

    pub(super) fn compose_theme_transition(
        &mut self,
        scene: &mut Scene,
        viewport: Size,
        scale: f64,
    ) {
        let Some(transition) = &mut self.theme_transition else {
            return;
        };
        transition.set_enabled(
            !self.tree.inner.display_preferences.reduce_motion
                && self.tree.inner.embedded_views.registered.is_empty(),
        );
        transition.compose(
            scene,
            *self.tree.theme(),
            (viewport.width, viewport.height, scale),
            self.tree.time().now,
        );
    }
}
