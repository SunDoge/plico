//! Bridge from [`Tree`] + [`TreeView`] to `plico_renderer::FrameSource`,
//! enabling direct rendering through `plico-wgpu` and `plico-shell` (`plico_desktop::run_source`).

use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameSourceError, ImeState,
    KeyEvent, Modifiers, Point as RendererPoint, PointerButton, PointerEvent, PointerPhase, Scene,
    SemanticAction, SemanticSnapshot, TabletPadEvent, TextContext, UiEvent, WakeCallback,
    platform::{EmbeddedViewFocus, EmbeddedViewPlacement},
};
use std::{ops::Range, sync::Arc, time::Duration};
use web_time::Instant;

use crate::{
    key::NodeId,
    style::{Color, Theme, resolve_color},
    tree::Tree,
    ui::Ui,
    widget::Size,
};

mod effects;
pub(crate) mod hosted;
mod theme;

/// Minimal application contract for `plico-tree` views.
pub trait TreeView {
    fn theme(&self) -> Theme {
        Theme::light()
    }

    fn show(&mut self, ui: &mut Ui<'_>);

    /// Duration of the window's circular reveal when its palette changes.
    fn theme_transition_duration(&self) -> Duration {
        Duration::ZERO
    }

    fn set_wake_callback(&mut self, _wake: WakeCallback) {}

    /// Observe the native renderer's device, including replacements after device loss.
    fn set_gpu_context(&mut self, _context: Option<&plico_renderer::source::GpuContext>) {}

    fn poll_updates(&mut self) -> bool {
        false
    }

    fn on_app_lifecycle(&mut self, _event: plico::AppLifecycleEvent) -> bool {
        false
    }
    /// Dock activation. Return true if the view needs rebuilding.
    fn on_reopen(&mut self, _visible: bool) -> bool {
        false
    }
    /// Open requests include file URLs. Validate schemes and paths before use.
    fn on_open_urls(&mut self, _urls: &[String]) -> bool {
        false
    }

    /// Applications requesting a lock should provide an explicit escape key.
    fn pointer_constraint(&self) -> plico::PointerConstraint {
        plico::PointerConstraint::Free
    }

    /// Request that a visible window keep its display awake on supporting hosts.
    fn inhibit_display_idle(&self) -> bool {
        false
    }

    /// Return true to rebuild after locked pointer input.
    fn on_relative_motion(&mut self, _motion: plico::RelativeMotion) -> bool {
        false
    }

    /// Return true to rebuild after a tablet pad control or focus change.
    fn on_tablet_pad(&mut self, _event: TabletPadEvent) -> bool {
        false
    }

    /// Handle a key that reached the application, using its host clock timestamp.
    fn on_unhandled_key(&mut self, _key: &KeyEvent, _now: std::time::Duration) -> bool {
        false
    }

    /// Preview platform Back input. Committed Back is delivered as a key
    /// after overlays have had the opportunity to consume it.
    fn on_back_gesture(
        &mut self,
        _event: plico::BackGesture,
        _now: Duration,
        _preferences: plico::DisplayPreferences,
    ) -> bool {
        false
    }

    /// Deliver work queued by a stable declaration. Return true to project
    /// a synchronous host change before publication.
    fn commit_declaration(&mut self) -> bool {
        false
    }

    /// Discard work queued since the last successful declaration commit.
    fn discard_declaration(&mut self) {}

    fn take_effect(&mut self) -> Option<EffectRequest> {
        None
    }

    fn complete_effect(&mut self, _completion: EffectCompletion) {}
}

/// [`FrameSource`] adapter driving a [`TreeView`] through [`Tree`] and `plico-wgpu`.
///
/// Custom hosts support persistence by default. Extension-free hosts can
/// construct a [transient source](Self::transient_with_clock) to keep the
/// checkpoint codec out of their erased frame source.
pub struct TreeSource<V: TreeView, const CHECKPOINTS: bool = true> {
    pub view: V,
    pub tree: Tree,
    effects: effects::Effects,
    viewport: Size,
    background: Option<peniko::Color>,
    font_family: Option<Arc<str>>,
    theme_transition: Option<Box<plico_renderer::theme_transition::ThemeTransition>>,
    clock: Option<Box<dyn plico::Clock>>,
    last_clock_now: std::time::Duration,
    initialized: bool,
    declaration_failed: bool,
    semantics_enabled: bool,
    last_semantics: Option<Arc<SemanticSnapshot>>,
}

impl<V: TreeView> TreeSource<V> {
    pub fn new(view: V) -> Self {
        Self::from_view(view)
    }

    /// Drive the view with a host-provided clock and support checkpoint extensions.
    pub fn with_clock(view: V, clock: impl plico::Clock + 'static) -> Self {
        Self::from_clock(view, clock)
    }

    /// For short-lived windows, such as dialogs, with no checkpoint extension.
    pub fn transient(view: V) -> TreeSource<V, false> {
        TreeSource::from_view(view)
    }

    /// Drive the view without host save/restore hooks. Named values still
    /// survive remounts within this tree.
    pub fn transient_with_clock(
        view: V,
        clock: impl plico::Clock + 'static,
    ) -> TreeSource<V, false> {
        TreeSource::from_clock(view, clock)
    }
}

impl<V: TreeView, const CHECKPOINTS: bool> TreeSource<V, CHECKPOINTS> {
    fn from_view(view: V) -> Self {
        let mut tree = Tree::new();
        tree.set_theme(view.theme());
        Self {
            view,
            tree,
            effects: effects::Effects::default(),
            viewport: Size::new(800., 600.),
            background: None,
            font_family: None,
            theme_transition: None,
            clock: None,
            last_clock_now: std::time::Duration::ZERO,
            initialized: false,
            declaration_failed: false,
            semantics_enabled: false,
            last_semantics: None,
        }
    }

    fn from_clock(view: V, clock: impl plico::Clock + 'static) -> Self {
        let mut source = Self::from_view(view);
        source.enable_theme_transition();
        let now = clock.now();
        source.last_clock_now = now;
        source.tree.set_time(crate::style::FrameTime {
            now,
            delta: std::time::Duration::ZERO,
        });
        source.clock = Some(Box::new(clock));
        source.tree.inner.animate_scroll = true;
        source
    }

    /// Leave the window clear behind the widget tree. Pair with a transparent
    /// or blurred window background, and keep the root free of opaque fills.
    pub fn with_transparent_background(self) -> Self {
        self.with_background(peniko::Color::TRANSPARENT)
    }

    /// Set the host backdrop independently from widget colors.
    pub fn with_background(mut self, background: peniko::Color) -> Self {
        self.background = Some(background);
        self
    }

    /// Set the default CSS-style family list for this source's text and controls.
    pub fn set_font_family(&mut self, family: impl Into<Arc<str>>) {
        let family = family.into();
        let family = (!family.is_empty()
            && family.as_ref() != plico_renderer::text::DEFAULT_UI_FONT_FAMILY)
            .then_some(family);
        if self.font_family != family {
            self.font_family = family;
            self.request_rebuild();
        }
    }

    fn sync_clock_and_viewport(&mut self, viewport: Size) {
        if viewport != self.viewport {
            self.viewport = viewport;
            self.tree.set_viewport(viewport);
            self.tree.needs_rebuild = true;
        } else {
            self.tree.set_viewport(viewport);
        }
        if let Some(now) = self.clock.as_ref().map(|clock| clock.now()) {
            self.advance_clock(now);
        }
        if self.tree.animation_requested() {
            self.tree.needs_rebuild = true;
        }
    }

    fn advance_clock(&mut self, now: std::time::Duration) {
        let delta = now.saturating_sub(self.last_clock_now);
        self.last_clock_now = now;
        self.tree.set_time(crate::style::FrameTime { now, delta });
        self.tree.needs_rebuild |= self.tree.rebuild_at().is_some_and(|due| now >= due);
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.tree.focused()
    }

    /// Whether the active focus target accepts committed text and IME input.
    pub fn has_focused_text_input(&self) -> bool {
        self.tree
            .inner
            .focused_widget()
            .and_then(|pod| pod.as_widget())
            .is_some_and(crate::Widget::accepts_text_input)
    }

    /// Find the interactive node at a position in window-logical coordinates.
    pub fn hit_test(&self, point: plico_renderer::Point) -> Option<NodeId> {
        self.tree.inner.pointer_target(point.into())
    }

    /// Current selection of the focused widget, if it exposes clipboard text.
    pub fn selected_text(&self) -> Option<String> {
        self.tree
            .inner
            .focused_widget()
            .and_then(|pod| pod.as_widget()?.selected_text())
            .or_else(|| self.tree.inner.selected_static_text())
    }

    pub fn view(&self) -> &V {
        &self.view
    }

    pub fn view_mut(&mut self) -> &mut V {
        &mut self.view
    }

    pub fn update(&mut self, f: impl FnOnce(&mut V)) {
        f(&mut self.view);
        self.tree.needs_rebuild = true;
    }

    /// Update presentation visibility for retained media and other components.
    pub fn set_window_occluded(&mut self, occluded: bool) -> bool {
        if self.tree.inner.window_occluded == occluded {
            return false;
        }
        self.tree.inner.window_occluded = occluded;
        self.request_rebuild();
        true
    }

    fn allows_app_shortcut(&self, key: &KeyEvent) -> bool {
        if key.phase != plico_renderer::KeyPhase::Down
            || key.synthetic
            || !self.tree.inner.native_menus.open.is_empty()
            || self.application_overlay_blocks_input()
        {
            return false;
        }
        let tree = &self.tree.inner;
        let editor = tree
            .focused_widget()
            .and_then(|pod| pod.as_widget())
            .filter(|widget| widget.accepts_text_input());
        !editor.is_some_and(|widget| {
            widget.ime_composing()
                || (key.key.chars().count() == 1
                    && !key
                        .modifiers
                        .intersects(Modifiers::CONTROL | Modifiers::META | Modifiers::ALT))
        })
    }

    fn application_overlay_blocks_input(&self) -> bool {
        let tree = &self.tree.inner;
        tree.overlays.iter().rev().any(|&id| {
            !tree.is_inert(id)
                && tree
                    .pod(id)
                    .as_widget()
                    .is_some_and(|overlay| overlay.is_modal() || overlay.is_menu_overlay())
        })
    }

    pub fn request_rebuild(&mut self) {
        self.tree.needs_rebuild = true;
    }

    pub fn semantics(&mut self) -> Arc<SemanticSnapshot> {
        if let Some(snapshot) = &self.last_semantics {
            return snapshot.clone();
        }
        if self.declaration_failed {
            return Arc::default();
        }
        let snapshot = self.tree.build_semantic_snapshot();
        self.last_semantics = Some(snapshot.clone());
        snapshot
    }

    pub fn paint_scene(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) {
        if self.declaration_failed {
            return;
        }
        tcx.set_native_paragraph_scale(scale);
        tcx.set_default_font_family(self.font_family.as_ref());
        self.tree.set_device_scale(scale);
        let viewport = Size::new(width as f32, height as f32);
        self.invalidate_due_hosted_frames();
        self.tree
            .paint_scene(scene, tcx, viewport, self.background.is_none());
        self.compose_theme_transition(scene, viewport, scale);
    }

    fn settle(&mut self) -> Result<(), FrameSourceError> {
        self.settle_declaration(false)
    }

    fn settle_after_input(&mut self) -> Result<(), FrameSourceError> {
        self.settle_declaration(true)
    }

    fn settle_declaration(&mut self, mut input_follow_up: bool) -> Result<(), FrameSourceError> {
        const MAX_PASSES: usize = 8;
        if self.clock.is_some() && self.tree.inner.event_time > self.last_clock_now {
            self.advance_clock(self.tree.inner.event_time);
        }
        let urls_before = self.tree.inner.pending_urls.len();
        let dialogs_before = self.tree.inner.pending_dialogs.len();
        let announcements_before = self.tree.inner.announcements.len();

        for _ in 0..MAX_PASSES {
            self.tree.set_theme(self.view.theme());
            let view = &mut self.view;
            let stats = self.tree.declare(|ui| view.show(ui));
            if stats.duplicate_keys != 0 {
                break;
            }
            // Input callbacks may mutate a value after an earlier sibling has read it.
            if !self.tree.needs_rebuild
                && !std::mem::take(&mut input_follow_up)
                && !self.view.commit_declaration()
            {
                if !self.semantics_enabled {
                    self.tree.inner.announcements.clear();
                }
                self.last_semantics = None;
                self.initialized = true;
                self.declaration_failed = false;
                return Ok(());
            }
        }
        self.view.discard_declaration();
        self.tree.inner.pending_urls.truncate(urls_before);
        self.tree.inner.pending_dialogs.truncate(dialogs_before);
        self.tree.inner.announcements.truncate(announcements_before);
        self.declaration_failed = true;
        self.tree.needs_rebuild = true;
        let error = if let Some((parent, key, kind)) = self.tree.inner.first_duplicate {
            let count = self.tree.inner.duplicate_keys;
            FrameSourceError::new(format!(
                "view declaration contained {count} duplicate UI keys; first: {key:?} under {parent:?} ({kind})"
            ))
        } else {
            FrameSourceError::new("view declaration did not settle")
        };
        Err(error)
    }

    fn accessible_focus_target(&self, id: NodeId) -> Option<NodeId> {
        let widget = self.tree.inner.mounted_widget(id)?;
        Some(widget.accessibility_focus_proxy().unwrap_or(id))
    }

    fn refresh_accessible_focus(&mut self, focus_revision: u64) {
        let previous_tip = self.tree.inner.tooltips.shown_custom();
        self.tree.inner.tooltips.semantic_focus();
        self.tree.inner.refresh_tooltips();
        self.tree.needs_rebuild |= previous_tip != self.tree.inner.tooltips.shown_custom();
        self.tree.needs_rebuild |= focus_revision != self.tree.inner.focus_rebuild_revision;
        self.tree.needs_paint = true;
        self.last_semantics = None;
    }

    fn focus_accessible_widget(&mut self, id: NodeId) -> bool {
        if self.tree.inner.is_inert(id) || !self.tree.inner.in_active_modal(id) {
            return false;
        }
        if let Some(anchor) = self.tree.inner.select_option_anchor(id) {
            self.tree.inner.option_focus = Some(id);
            self.tree.inner.set_focus_visible(true);
            let target = self.accessible_focus_target(anchor).unwrap_or(anchor);
            self.tree.inner.focus_with_reveal(target);
            let _ = self.settle_after_input();
            return true;
        }
        let Some(target) = self.accessible_focus_target(id) else {
            return false;
        };
        if target != id
            && (self.tree.inner.is_inert(target) || !self.tree.inner.in_active_modal(target))
        {
            return false;
        }
        let focusable = self
            .tree
            .inner
            .mounted_widget(target)
            .is_some_and(crate::Widget::focusable);
        if !focusable {
            return false;
        }
        let changed = self.tree.focused() != Some(target);
        let focus_rebuild = self.tree.inner.focus_rebuild_revision;
        self.tree.inner.set_focus_visible(true);
        self.tree.inner.focus_with_reveal(target);
        if target != id {
            self.tree.inner.scroll_reveal = Some((id, None));
        }
        self.refresh_accessible_focus(focus_rebuild);
        if changed || self.tree.needs_rebuild {
            let _ = self.settle();
        }
        true
    }

    fn blur_accessible_widget(&mut self, id: NodeId) -> bool {
        if self.tree.focused().is_none()
            || self.tree.focused() != self.accessible_focus_target(id)
            || self.tree.inner.is_inert(id)
        {
            return false;
        }
        let focus_revision = self.tree.inner.focus_rebuild_revision;
        self.tree.inner.set_focus(None);
        self.refresh_accessible_focus(focus_revision);
        let _ = self.settle();
        true
    }

    fn edit_accessible_widget(
        &mut self,
        target: u64,
        edit: impl FnOnce(&mut dyn crate::Widget) -> crate::EventResult,
    ) -> bool {
        let Some(id) = NodeId::from_raw(target) else {
            return false;
        };
        if self.tree.inner.is_inert(id) || !self.tree.apply_widget_action(id, edit) {
            return false;
        }
        if self.tree.needs_rebuild {
            // An earlier sibling may read the value before the widget applies the edit.
            let _ = self.settle_after_input();
        } else {
            self.last_semantics = None;
        }
        true
    }

    fn layout_view(&mut self, tcx: &mut TextContext) -> Result<(), FrameSourceError> {
        tcx.set_default_font_family(self.font_family.as_ref());
        let scrolled = self
            .tree
            .inner
            .advance_selection_scroll(self.tree.time().now);
        // Normally settle once after geometry changes. A mixed-height group
        // first learns its clip, then measures its rows. Give it one extra
        // pass only if the measured rows left visible space empty.
        for pass in 0..=2 {
            self.tree.layout(tcx, self.viewport);
            if !(self.tree.inner.layout_needs_rebuild | self.tree.refresh_visibility()) {
                break;
            }
            if pass == 2 || (pass == 1 && !self.tree.inner.visibility.needs_refill()) {
                self.tree.needs_rebuild = true;
                break;
            }
            self.settle()?;
        }
        self.sync_hosted_geometry(tcx);
        if scrolled {
            self.tree.inner.retarget_selection_drag();
        }
        Ok(())
    }

    fn prepare_input_geometry(&mut self, tcx: &mut TextContext) -> Result<(), FrameSourceError> {
        let timed_layout = self.clock.as_ref().map(|clock| clock.now()).filter(|&now| {
            !self.tree.inner.layout_active.is_empty()
                || !self.tree.inner.style_motions.is_empty()
                || self.tree.needs_rebuild
                || self.tree.inner.wheel_motion_pending()
                || self
                    .tree
                    .inner
                    .snap_deadline()
                    .is_some_and(|deadline| deadline <= now)
        });
        if let Some(now) = timed_layout {
            self.advance_clock(now);
        }
        if !self.initialized || self.tree.needs_rebuild {
            self.settle()?;
        }
        tcx.set_default_font_family(self.font_family.as_ref());
        self.tree.sync_text_geometry(tcx);
        if self.tree.geometry_dirty() || timed_layout.is_some() {
            self.layout_view(tcx)?;
            self.last_semantics = None;
        }
        if let Some(id) = self.tree.focused() {
            let dirty = self
                .tree
                .inner
                .pod_mut(id)
                .as_widget_mut()
                .map_or_else(crate::DirtyFlags::empty, |widget| {
                    widget.prepare_for_event(tcx)
                });
            if !dirty.is_empty() {
                self.tree.inner.mark_dirty(id, dirty);
                self.tree.needs_paint = true;
            }
        }
        Ok(())
    }

    /// Dispatch a synthetic event and immediately re-settle (for headless tests).
    pub fn dispatch(&mut self, tcx: &mut TextContext, event: UiEvent) -> EventResponse {
        if self.prepare_for_input(tcx, &event).is_err() {
            return EventResponse::IGNORED;
        }
        let resp = self.handle_event(event);
        if !self.declaration_failed && self.tree.needs_rebuild && self.settle().is_ok() {
            let _ = self.layout_view(tcx);
        }
        resp
    }
}

impl<V: TreeView, const CHECKPOINTS: bool> FrameSource for TreeSource<V, CHECKPOINTS> {
    fn may_request_screenshots() -> bool {
        false
    }

    fn set_presentation_lead(&mut self, lead: std::time::Duration) {
        self.tree.inner.presentation_lead = lead;
    }

    fn set_multi_click_settings(&mut self, settings: plico_renderer::MultiClickSettings) {
        let settings = settings.normalized();
        self.tree.inner.multi_click_settings = settings;
        self.tree.inner.hosted.clicks = settings;
        self.tree.inner.install_host_services();
    }

    fn set_gpu_context(&mut self, context: Option<plico_renderer::source::GpuContext>) {
        self.view.set_gpu_context(context.as_ref());
        self.tree.inner.hosted.gpu = context;
        self.tree.inner.install_host_services();
    }

    fn prepare_for_event(&mut self, tcx: &mut TextContext) -> Result<(), FrameSourceError> {
        self.prepare_input_geometry(tcx)?;
        if self.semantics_enabled && self.last_semantics.is_none() {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }
        Ok(())
    }

    fn prepare_for_input(
        &mut self,
        tcx: &mut TextContext,
        event: &UiEvent,
    ) -> Result<(), FrameSourceError> {
        // Hit testing needs current geometry, but the host consumes semantics
        // only for explicit actions and at frame publication. Several wheel
        // events may arrive before one frame.
        self.prepare_input_geometry(tcx)?;
        if let UiEvent::Key(key) = event
            && let Some(id) = self.tree.focused()
            && let Some(widget) = self.tree.inner.pod_mut(id).as_widget_mut()
        {
            widget.prepare_for_key_event(tcx, key);
        }
        Ok(())
    }

    fn prepare_layout(
        &mut self,
        tcx: &mut TextContext,
        width: u32,
        height: u32,
    ) -> Result<(), FrameSourceError> {
        self.sync_clock_and_viewport(Size::new(width as f32, height as f32));
        if !self.initialized || self.tree.needs_rebuild {
            self.settle()?;
        }
        self.layout_view(tcx)?;
        self.tree.inner.sync_embedded_views(self.viewport);
        if self.semantics_enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        } else {
            self.last_semantics = None;
        }
        Ok(())
    }

    fn render_frame(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        self.render_logical_frame(scene, tcx, (width as f32, height as f32), scale)
    }

    fn render_logical_frame(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (f32, f32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        if ![width, height]
            .into_iter()
            .all(|size| size.is_finite() && size >= 0.)
        {
            return Err(FrameSourceError::new("invalid logical viewport dimensions"));
        }
        tcx.set_native_paragraph_scale(scale);
        self.tree.set_device_scale(scale);
        let start_build = Instant::now();
        self.sync_clock_and_viewport(Size::new(width, height));
        if !self.initialized || self.tree.needs_rebuild {
            self.settle()?;
        }
        self.layout_view(tcx)?;
        let build_ms = start_build.elapsed().as_secs_f64() * 1000.;

        let start_paint = Instant::now();
        self.invalidate_due_hosted_frames();
        self.tree
            .paint_scene(scene, tcx, self.viewport, self.background.is_none());
        self.compose_theme_transition(scene, self.viewport, scale);
        let paint_ms = start_paint.elapsed().as_secs_f64() * 1000.;

        if self.semantics_enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }

        let node_count = self.tree.inner.node_count();
        Ok((node_count, build_ms, paint_ms))
    }

    fn set_embedded_view_underlays(&mut self, views: &[plico::EmbeddedViewKey]) {
        if self.tree.inner.embedded_views.registered != views {
            if self.tree.inner.embedded_views.registered.is_empty() != views.is_empty()
                && let Some(transition) = &mut self.theme_transition
            {
                transition.reset_endpoints();
            }
            self.tree
                .inner
                .embedded_views
                .images
                .retain(|k, _| views.contains(k));
            self.tree.inner.embedded_views.registered = views.to_vec();
            self.request_rebuild();
        }
    }

    fn set_embedded_view_image(&mut self, key: plico::EmbeddedViewKey, image: peniko::ImageData) {
        let tree = &mut self.tree.inner;
        if image.width == 0 || image.height == 0 || !tree.embedded_views.registered.contains(&key) {
            return;
        }
        tree.embedded_views.images.insert(key, image);
        let node = tree
            .embedded_views
            .openings
            .keys()
            .copied()
            .find(|&id| tree.web_view_widget(id).is_some_and(|v| v.view == key));
        if let Some(id) = node {
            tree.mark_dirty(id, crate::DirtyFlags::PAINT);
        }
    }

    fn set_embedded_view_tab_stops(&mut self, views: &[plico::EmbeddedViewKey]) {
        self.tree.inner.embedded_views.tab_stops = views.to_vec();
    }

    fn composited_embedded_views(&self) -> Vec<EmbeddedViewPlacement> {
        self.tree.inner.embedded_views.placements.clone()
    }

    fn embedded_view_placements(&self, _scale: f64) -> Vec<EmbeddedViewPlacement> {
        self.composited_embedded_views()
    }

    fn embedded_view_for_semantic_focus(&self, target: u64) -> Option<plico::EmbeddedViewKey> {
        let key = self
            .last_semantics
            .as_ref()?
            .embedded_view_for_focus(target)?;
        self.tree
            .inner
            .embedded_views
            .placements
            .iter()
            .any(|placement| placement.key == key && placement.interactive)
            .then_some(key)
    }

    fn set_semantics_enabled(&mut self, enabled: bool) {
        if self.semantics_enabled && enabled {
            return;
        }
        self.semantics_enabled = enabled;
        if enabled {
            if !self.declaration_failed {
                self.last_semantics = Some(self.tree.build_semantic_snapshot());
            }
        } else {
            self.tree.inner.announcements.clear();
            self.last_semantics = None;
        }
    }

    fn take_accessibility_announcements(&mut self) -> Vec<String> {
        std::mem::take(&mut self.tree.inner.announcements)
    }

    fn semantic_snapshot(&self) -> Option<Arc<SemanticSnapshot>> {
        self.last_semantics.clone()
    }

    fn pointer_target(
        &self,
        position: RendererPoint,
        button: PointerButton,
    ) -> Option<(u64, Option<u64>)> {
        if self.declaration_failed {
            return None;
        }
        let point = kurbo::Point::from(position);
        let hit = self.tree.inner.pointer_target(point);
        if button == PointerButton::Secondary
            && let Some(owner) = self.tree.inner.context_at(point)
        {
            let hit = hit
                .filter(|&id| self.tree.inner.contains_node(owner, id))
                .unwrap_or(owner);
            return Some((hit.raw(), Some(owner.raw())));
        }
        hit.map(|id| (id.raw(), None))
    }

    fn pointer_constraint(&self) -> plico::PointerConstraint {
        if self.tree.inner.active_modal().is_some() {
            return plico::PointerConstraint::Free;
        }
        self.view.pointer_constraint()
    }

    fn pointer_cursor(&self) -> plico::CursorStyle {
        self.tree.inner.pointer_cursor()
    }

    fn inhibit_display_idle(&self) -> bool {
        self.view.inhibit_display_idle()
    }

    fn has_primary_pointer_capture(&self) -> bool {
        self.tree.inner.pressed.is_some()
    }

    fn handle_semantic_action(&mut self, action: SemanticAction) -> bool {
        if self.declaration_failed {
            return false;
        }
        if let Some(clock) = &self.clock {
            self.tree.inner.event_time = clock.now();
        }
        match action {
            SemanticAction::Click { target } => {
                let Some(id) = NodeId::from_raw(target) else {
                    return false;
                };
                if self.tree.inner.is_inert(id) || !self.tree.inner.in_active_modal(id) {
                    return false;
                }
                let Some(pod) = self.tree.inner.get_pod(id) else {
                    return false;
                };
                if pod
                    .as_widget()
                    .is_some_and(crate::Widget::focus_only_on_semantic_click)
                {
                    return self.focus_accessible_widget(id);
                }
                let [press, release] = UiEvent::click(pod.world_rect.center().into());
                let previous_tip = self.tree.inner.tooltips.shown_custom();
                self.tree.inner.tooltips.dismiss(id);
                self.tree.inner.refresh_tooltips();
                self.tree.needs_rebuild |= previous_tip != self.tree.inner.tooltips.shown_custom();
                let down = self.tree.inner.dispatch_to(id, &press);
                let up = self.tree.inner.dispatch_to(id, &release);
                if down.request_rebuild || up.request_rebuild {
                    let _ = self.settle_after_input();
                }
                down.handled || up.handled
            }
            SemanticAction::Focus { target } => {
                let Some(id) = NodeId::from_raw(target) else {
                    return false;
                };
                self.focus_accessible_widget(id)
            }
            SemanticAction::Blur { target } => {
                NodeId::from_raw(target).is_some_and(|id| self.blur_accessible_widget(id))
            }
            SemanticAction::ScrollIntoView { target } => {
                let Some(id) = NodeId::from_raw(target) else {
                    return false;
                };
                if self.tree.inner.is_inert(id) {
                    return false;
                }
                self.tree.inner.scroll_reveal = Some((id, None));
                self.tree.needs_paint = true;
                true
            }
            SemanticAction::SetExpanded { target, expanded } => {
                self.edit_accessible_widget(target, |widget| widget.set_expanded(expanded))
            }
            SemanticAction::SetNumericValue { target, value } => {
                self.edit_accessible_widget(target, |widget| widget.set_numeric_value(value))
            }
            SemanticAction::Increment { target } | SemanticAction::Decrement { target } => {
                let increase = matches!(action, SemanticAction::Increment { .. });
                self.edit_accessible_widget(target, |widget| widget.step_numeric_value(increase))
            }
            SemanticAction::SetTextSelection {
                target,
                revision,
                selection,
            } => self.edit_accessible_widget(target, |widget| {
                widget.set_text_selection(revision, selection)
            }),
            SemanticAction::ActivateTextLink {
                target,
                revision,
                start,
            } => self.edit_accessible_widget(target, |widget| {
                widget.activate_text_link(revision, start)
            }),
            SemanticAction::ReplaceText {
                target,
                range,
                text,
            } => self.edit_accessible_widget(target, |widget| widget.replace_text(range, &text)),
        }
    }

    fn primary_selection(&self) -> Option<(u64, String)> {
        let id = self.tree.focused()?;
        let widget = self.tree.inner.focused_widget()?.as_widget()?;
        if widget.accepts_text_input() {
            let input = widget.text_edit_client()?;
            let text = input
                .allows_primary_selection()
                .then(|| widget.selected_text())
                .flatten();
            return Some((id.raw(), text.unwrap_or_default()));
        }
        let scope = self.tree.inner.selection_scope(id)?;
        Some((
            scope.raw(),
            self.tree.inner.selected_static_text().unwrap_or_default(),
        ))
    }

    fn primary_paste_target(&self, at: RendererPoint) -> Option<u64> {
        let id = self.hit_test(at)?;
        let inner = &self.tree.inner;
        let widget = inner.mounted_widget(id)?;
        (inner.window_focused
            && inner.in_active_modal(id)
            && !inner.is_inert(id)
            && widget.text_edit_client().is_some()
            && widget.accepts_text_input()
            && !widget.ime_composing())
        .then_some(id.raw())
    }

    fn paste_primary(&mut self, target: u64, position: RendererPoint, text: String) -> bool {
        if text.is_empty() || self.primary_paste_target(position) != Some(target) {
            return false;
        }
        let Some(id) = NodeId::from_raw(target) else {
            return false;
        };
        // Only place the caret after PRIMARY has been read. The source can be
        // this very field. Use the ordinary local-coordinate event transform.
        self.tree.inner.set_focus_visible(false);
        let result = self.tree.inner.dispatch_to(
            id,
            &UiEvent::mouse(
                PointerPhase::Down,
                position,
                Some(PointerButton::Auxiliary),
                2,
                Modifiers::empty(),
            ),
        );
        if !result.handled || self.tree.focused() != Some(id) {
            return false;
        }
        self.last_semantics = None;
        self.request_rebuild();
        self.handle_event(UiEvent::Paste(text)).handled
    }

    fn ime_state(&self) -> Option<ImeState> {
        let id = self.tree.focused()?;
        let pod = self.tree.inner.focused_widget()?;
        let widget = pod.as_widget()?;
        let r = pod.world_rect;
        if let Some(state) = widget.ime_state() {
            return Some(ImeState {
                client_id: id.raw(),
                cursor_area: window_bounds(state.cursor_area, pod),
                surrounding_text: state.surrounding_text,
                surrounding_cursor: state.surrounding_cursor,
                surrounding_anchor: state.surrounding_anchor,
                selection_utf16: state.selection_utf16,
                selection_reversed: state.selection_reversed,
                marked_range_utf16: state.marked_range_utf16,
                purpose: state.purpose,
                multiline: state.multiline,
                completion: state.completion,
                spellcheck: state.spellcheck,
            });
        }
        let text = widget.ime_text()?;
        let utf16_len = text.encode_utf16().count();
        Some(ImeState {
            surrounding_text: text.to_owned(),
            surrounding_cursor: text.len(),
            surrounding_anchor: text.len(),
            selection_utf16: utf16_len..utf16_len,
            ..ImeState::new(id.raw(), [r.x0, r.y0, r.x1, r.y1])
        })
    }

    fn ime_text_for_range(&self, range: Range<usize>) -> Option<String> {
        self.ime_query_text(range).map(|result| result.value)
    }

    fn ime_bounds_for_range(&self, range: Range<usize>) -> Option<[f64; 4]> {
        self.ime_query_bounds(range).map(|result| result.value)
    }

    fn ime_query_text(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<String>> {
        let widget = self.tree.inner.focused_widget()?.as_widget()?;
        widget.ime_query_text(range.start.min(range.end)..range.start.max(range.end))
    }

    fn ime_query_bounds(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        let pod = self.tree.inner.focused_widget()?;
        let result = pod
            .as_widget()?
            .ime_query_bounds(range.start.min(range.end)..range.start.max(range.end))?;
        Some(plico::ImeRangeResult {
            value: window_bounds(result.value, pod),
            actual_range: result.actual_range,
        })
    }

    fn ime_character_index_for_point(&self, point: RendererPoint) -> Option<usize> {
        let pod = self.tree.inner.focused_widget()?;
        pod.as_widget()?.ime_character_index_for_point({
            let local = pod.world_to_local(point.into());
            RendererPoint {
                x: local.x,
                y: local.y,
            }
        })
    }

    fn base_color(&self) -> peniko::Color {
        self.background
            .unwrap_or_else(|| resolve_color(self.tree.theme(), Color::Surface))
    }

    fn has_anim(&self) -> bool {
        (self.initialized && self.tree.needs_rebuild)
            || self.theme_transition_active()
            || (self.clock.is_some()
                && (self.tree.animation_requested()
                    || !self.tree.inner.live.active.is_empty()
                    || !self.tree.inner.layout_active.is_empty()
                    || !self.tree.inner.presentation_motions.is_empty()
                    || !self.tree.inner.matches.faces.is_empty()
                    || !self.tree.inner.style_motions.is_empty()
                    || self.tree.inner.wheel_motion_pending()
                    || self.tree.paint_frame_requested()
                    || self.tree.inner.selection_scroll_pending()))
    }

    fn animation_deadline(&self) -> Option<Instant> {
        let deadline = self
            .tree
            .rebuild_at()
            .into_iter()
            .chain(self.tree.paint_deadline())
            .chain(self.tree.inner.snap_deadline())
            .chain(self.tree.inner.tooltips.deadline())
            .min()
            .and_then(|deadline| {
                let now = self.clock.as_ref()?.now();
                Instant::now().checked_add(deadline.saturating_sub(now))
            });
        deadline
            .into_iter()
            .chain(self.hosted_animation_deadline())
            .min()
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.tree.inner.rebuild_inbox.set_wake(wake.clone());
        self.tree.inner.hosted.wake = Some(wake.clone());
        self.tree.inner.install_host_services();
        self.view
            .set_wake_callback(self.tree.inner.rebuild_inbox.service_wake());
    }

    fn persisted_snapshot(&mut self) -> Option<Vec<u8>> {
        if !CHECKPOINTS {
            return None;
        }
        match self.tree.inner.storage.as_ref()?.dump() {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                #[cfg(feature = "profiling")]
                tracing::warn!(%error, "could not snapshot retained state");
                let _ = error;
                None
            }
        }
    }

    fn restore_persisted(&mut self, bytes: &[u8]) {
        if CHECKPOINTS && let Err(error) = self.tree.load_persisted(bytes) {
            #[cfg(feature = "profiling")]
            tracing::warn!(%error, "could not restore retained state");
            let _ = error;
        }
    }

    fn poll_async(&mut self) -> bool {
        let rebuilt = self.tree.inner.rebuild_inbox.take() | self.view.poll_updates();
        self.tree.needs_rebuild |= rebuilt;
        rebuilt | self.poll_hosted()
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        if self.declaration_failed {
            return None;
        }
        self.drain_effect()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) {
        self.finish_effect(completion);
    }

    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        if self.declaration_failed {
            return EventResponse::IGNORED;
        }
        self.update_theme_origin(&event);
        if let Some(clock) = &self.clock {
            self.tree.inner.event_time = clock.now();
        }
        let (inspected, inspection_changed) =
            crate::widgets::inspector::picker::input(&self.tree.inner, &event);
        self.tree.needs_rebuild |= inspection_changed;
        if inspected {
            return EventResponse {
                handled: true,
                request_redraw: inspection_changed,
                ..EventResponse::IGNORED
            };
        }
        if let UiEvent::BackGesture(gesture) = event {
            let handled = !(gesture == plico::BackGesture::Started
                && self.tree.blocks_predictive_back())
                && self.view.on_back_gesture(
                    gesture,
                    self.tree.inner.event_time,
                    self.tree.inner.display_preferences,
                );
            self.tree.needs_rebuild |= handled;
            return EventResponse {
                handled,
                request_redraw: handled,
                ..EventResponse::IGNORED
            };
        }
        if let UiEvent::WindowMetrics(metrics) = &event {
            let effects_changed = self.update_effect_window(metrics.window_key);
            let preferences = self
                .tree
                .set_display_preferences(metrics.display_preferences());
            let safe_area = self.tree.set_safe_area(metrics.safe_area);
            let visibility = self.set_window_occluded(metrics.occluded);
            let window_changed = self.tree.inner.window_maximized != metrics.maximized
                || self.tree.inner.window_fullscreen != metrics.fullscreen;
            if window_changed {
                self.tree.inner.window_maximized = metrics.maximized;
                self.tree.inner.window_fullscreen = metrics.fullscreen;
                self.request_rebuild();
            }
            if preferences || safe_area || effects_changed || visibility || window_changed {
                return EventResponse::handled();
            }
        }
        if let UiEvent::NativeDrag(event) = event {
            let response = match event {
                plico::NativeDragEvent::Finished { id, outcome } => {
                    let changed = self.tree.inner.finish_native_drag(id, outcome);
                    EventResponse {
                        handled: changed,
                        request_redraw: changed,
                        ..EventResponse::IGNORED
                    }
                }
                event => self.tree.inner.handle_native_drop(event),
            };
            if response.request_redraw {
                self.request_rebuild();
            }
            return response;
        }
        if !cfg!(target_arch = "wasm32")
            && let Some(response) =
                self.open_text_menu(&event, self.tree.context_menu_request(&event).is_some())
        {
            return response;
        }
        if let UiEvent::Pointer(pointer) = &event
            && let Some(request) = self.tree.inner.start_native_drag(pointer)
        {
            // Native drag takes ownership of the press and may never return a pointer-up.
            self.tree.handle_event(&UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                ..*pointer
            }));
            self.request_rebuild();
            return EventResponse {
                handled: true,
                request_redraw: true,
                start_native_drag: Some(request),
                ..EventResponse::IGNORED
            };
        }
        let focused = self.tree.focused();
        let mut r = self.tree.handle_event(&event);
        let next_focus = self.tree.focused();
        if focused != next_focus {
            self.last_semantics = None;
            // Static selection moves an internal caret among text nodes. Only a
            // change involving an interactive focus target needs a declaration.
            r.request_rebuild |= [focused, next_focus].into_iter().flatten().any(|id| {
                self.tree
                    .inner
                    .mounted_widget(id)
                    .is_none_or(|widget| !widget.as_any().is::<crate::widgets::TextWidget>())
            });
        }
        if let UiEvent::RelativeMotion(motion) = &event
            && self.pointer_constraint() == plico::PointerConstraint::Locked
            && self.view.on_relative_motion(*motion)
        {
            r.handled = true;
            r.request_rebuild = true;
            r.request_paint = true;
        }
        if let UiEvent::TabletPad(event) = event {
            let blocked = self.application_overlay_blocks_input();
            let event = if blocked {
                event.through_modal()
            } else {
                Some(event)
            };
            if event.is_some_and(|event| self.view.on_tablet_pad(event)) {
                r.handled = true;
                r.request_rebuild = true;
                r.request_paint = true;
            }
            r.handled |= blocked;
        }
        let application_changed = match &event {
            UiEvent::AppLifecycle(event) => self.view.on_app_lifecycle(*event),
            UiEvent::Reopen { visible } => self.view.on_reopen(*visible),
            UiEvent::OpenUrls(urls) => self.view.on_open_urls(urls),
            _ => false,
        };
        if application_changed {
            r.handled = true;
            r.request_rebuild = true;
            r.request_paint = true;
        }

        if !r.handled
            && let UiEvent::Key(ref key) = event
            && self.allows_app_shortcut(key)
            && self.view.on_unhandled_key(key, self.tree.inner.event_time)
        {
            r.handled = true;
            r.consume_key_text = true;
            r.request_rebuild = true;
            r.request_paint = true;
        }
        // A wheel event can change the virtual window on every row boundary.
        // The next frame or prepare_for_event will declare it before hit testing.
        if r.request_rebuild && !matches!(event, UiEvent::Wheel(_)) {
            let _ = self.settle_after_input();
        }
        let tab_direction = match &event {
            UiEvent::Key(key)
                if key.phase == plico_renderer::KeyPhase::Down && key.key == "Tab" =>
            {
                Some(key.modifiers.shift())
            }
            UiEvent::EmbeddedViewTabExit(exit) => Some(exit.backwards),
            _ => None,
        };
        let embedded_view_focus = if r.handled {
            tab_direction.and_then(|backwards| {
                let view = self.tree.inner.web_view_widget(self.tree.focused()?)?;
                Some(EmbeddedViewFocus {
                    key: view.view,
                    backwards,
                })
            })
        } else {
            None
        };
        EventResponse {
            handled: r.handled,
            request_redraw: inspection_changed
                || self.tree.needs_paint
                || r.request_paint
                || r.request_rebuild
                || r.request_layout,
            consume_key_text: r.consume_key_text,
            text_input: Some(self.has_focused_text_input()),
            clipboard: r.clipboard,
            embedded_view_focus,
            ..EventResponse::IGNORED
        }
    }
}

fn window_bounds([x0, y0, x1, y1]: [f32; 4], pod: &crate::tree::WidgetPod) -> [f64; 4] {
    let first = pod.local_to_world(kurbo::Vec2::new(f64::from(x0), f64::from(y0)));
    let last = pod.local_to_world(kurbo::Vec2::new(f64::from(x1), f64::from(y1)));
    [first.x, first.y, last.x, last.y]
}
