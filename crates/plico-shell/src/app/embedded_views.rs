//! Keep native underlays synchronized with accepted UI frames.

use plico_renderer::{
    FrameSource, SemanticAction,
    platform::{EmbeddedViewFocus, EmbeddedViewKey, EmbeddedViewPlacement},
};

#[cfg(any(
    test,
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
use kurbo::Shape;
#[cfg(any(
    test,
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
use kurbo::{Point, Rect};
#[cfg(any(
    test,
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
use plico_renderer::{PaintShape, corner_shape::corner_shape, style::CornerRadii};

#[cfg(any(
    test,
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
pub(super) fn accepts_pointer(
    placement: &EmbeddedViewPlacement,
    outline: &PaintShape,
    p: Point,
) -> bool {
    let contains = |[left, top, right, bottom]: [f64; 4]| {
        (left..right).contains(&p.x) && (top..bottom).contains(&p.y)
    };
    if !placement.interactive
        || !contains(placement.clip)
        || placement.covers.iter().copied().any(contains)
    {
        return false;
    }
    outline.contains(layout_point(placement, p))
}

#[cfg(any(
    test,
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
pub(super) fn layout_point(placement: &EmbeddedViewPlacement, p: Point) -> Point {
    let [x0, y0, x1, y1] = placement.frame;
    Point::new(
        (p.x - x0) * placement.layout_size[0] / (x1 - x0),
        (p.y - y0) * placement.layout_size[1] / (y1 - y0),
    )
}

#[cfg(any(
    test,
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
pub(super) fn view_outline(placement: &EmbeddedViewPlacement) -> PaintShape {
    let [width, height] = placement.layout_size;
    let [top_left, top_right, bottom_right, bottom_left] = placement.radii.map(|r| r as f32);
    corner_shape(
        Rect::new(0., 0., width, height),
        CornerRadii {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        },
        placement.corner_smoothing,
    )
}

/// UI-thread owner of the native views underneath a single window's UI surface.
pub trait EmbeddedViewHost {
    /// Views ready to appear below the next frame. Withdrawn resources that are
    /// still visible must stay alive until the next accepted placement update.
    /// Wake the event loop after changing this list.
    fn mounted_views(&self) -> Vec<EmbeddedViewKey>;

    /// Composited views paint into the scene and need no alpha-capable surface.
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    fn composited(&self) -> bool {
        false
    }

    /// Update the external dialog parent when a composited host keeps its
    /// browser state across native surface recreation.
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    fn set_dialog_parent(&mut self, _parent: Option<plico_window::DialogParent>) {}

    /// Give a composited child the pinch from begin through end or cancellation.
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    fn trackpad_pinch(
        &mut self,
        _seat: u32,
        _position: Option<plico_renderer::Point>,
        _delta: f64,
        _phase: plico_renderer::GesturePhase,
        _placements: &[EmbeddedViewPlacement],
    ) -> bool {
        false
    }

    /// Focused composited child overrides the underlying application editor.
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    fn ime_state(
        &self,
        _placements: &[EmbeddedViewPlacement],
    ) -> Option<Option<plico_renderer::ImeState>> {
        None
    }

    /// Import the newest frames from a composited child host.
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    fn poll_frames(&mut self, _source: &mut dyn FrameSource) -> bool {
        false
    }

    /// Consume input addressed to a composited child in the last accepted frame.
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    fn input(
        &mut self,
        _event: &plico_renderer::UiEvent,
        _ime_client: Option<u64>,
        _placements: &[EmbeddedViewPlacement],
    ) -> bool {
        false
    }

    /// Apply the complete visible list in paint order. Bounds are logical
    /// coordinates relative to the native surface, including any client inset.
    /// Omitted views hide and keep their state.
    fn place_views(&mut self, placements: &[EmbeddedViewPlacement], scale: f64);

    /// Whether native child windows occlude the parent's drawable during
    /// presentation. Such hosts request another redraw after placing children.
    fn occludes_parent_drawable(&self) -> bool {
        false
    }

    /// Whether this host can enter and leave native child views using Tab.
    fn supports_keyboard_navigation(&self) -> bool {
        false
    }

    /// Focus the first or last element of a visible native view.
    fn enter_view(&mut self, _focus: EmbeddedViewFocus) {}

    /// Drain Tab exits from native callbacks on the event-loop thread.
    fn take_tab_exits(&mut self) -> Vec<EmbeddedViewFocus> {
        Vec::new()
    }

    /// Forward events arriving at the window to a native underlay.
    /// Return true to consume the event before Plico's own input handlers.
    #[cfg(all(target_os = "windows", feature = "wgpu"))]
    fn window_event(
        &mut self,
        _event: &plico_renderer::UiEvent,
        _modifiers: plico_renderer::Modifiers,
        _ui_buttons: u32,
    ) -> bool {
        false
    }

    /// Cursor requested by the native view under the mouse, if any.
    #[cfg(all(target_os = "windows", feature = "wgpu"))]
    fn cursor(&self) -> Option<plico_renderer::style::CursorStyle> {
        None
    }
}

pub(super) struct EmbeddedViews {
    host: Box<dyn EmbeddedViewHost>,
    registered: Vec<EmbeddedViewKey>,
    submitted: Vec<EmbeddedViewPlacement>,
    tab_stops: Vec<EmbeddedViewKey>,
    scale: f64,
}

impl EmbeddedViews {
    pub(super) fn new(host: Box<dyn EmbeddedViewHost>) -> Self {
        Self {
            host,
            registered: Vec::new(),
            submitted: Vec::new(),
            tab_stops: Vec::new(),
            scale: 1.,
        }
    }

    pub(super) fn sync_registration(&mut self, source: &mut dyn FrameSource) -> bool {
        let mounted = self.host.mounted_views();
        if self.registered == mounted {
            return false;
        }
        source.set_embedded_view_underlays(&mounted);
        self.registered = mounted;
        true
    }

    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    pub(super) fn input(
        &mut self,
        event: &plico_renderer::UiEvent,
        ime_client: Option<u64>,
    ) -> bool {
        self.host.input(event, ime_client, &self.submitted)
    }
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    pub(super) fn trackpad_pinch(
        &mut self,
        seat: u32,
        position: Option<plico_renderer::Point>,
        delta: f64,
        phase: plico_renderer::GesturePhase,
    ) -> bool {
        self.host
            .trackpad_pinch(seat, position, delta, phase, &self.submitted)
    }
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    pub(super) fn ime_state(&self) -> Option<Option<plico_renderer::ImeState>> {
        self.host.ime_state(&self.submitted)
    }
    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    pub(super) fn poll_frames(&mut self, source: &mut dyn FrameSource) -> bool {
        self.host.poll_frames(source)
    }

    fn apply(
        &mut self,
        mut placements: Vec<EmbeddedViewPlacement>,
        offset: [f64; 2],
        scale: f64,
    ) -> bool {
        for placement in &mut placements {
            for rect in [&mut placement.frame, &mut placement.clip]
                .into_iter()
                .chain(placement.covers.iter_mut())
            {
                for (coordinate, shift) in rect.iter_mut().zip(offset.into_iter().cycle()) {
                    *coordinate += shift;
                }
            }
        }
        if self.submitted == placements && (placements.is_empty() || self.scale == scale) {
            return false;
        }
        self.host.place_views(&placements, scale);
        self.submitted = placements;
        self.scale = scale;
        true
    }

    pub(super) fn occludes_parent_drawable(&self) -> bool {
        self.host.occludes_parent_drawable()
    }

    pub(super) fn finish_frame(
        &mut self,
        accepted: bool,
        placements: Vec<EmbeddedViewPlacement>,
        offset: [f64; 2],
        scale: f64,
    ) -> bool {
        accepted && self.apply(placements, offset, scale)
    }

    pub(super) fn sync_tab_stops(&mut self, source: &mut dyn FrameSource) -> bool {
        if !self.host.supports_keyboard_navigation() {
            return false;
        }
        let keys: Vec<_> = self
            .submitted
            .iter()
            .filter(|p| p.interactive)
            .map(|p| p.key)
            .collect();
        if self.tab_stops == keys {
            return false;
        }
        source.set_embedded_view_tab_stops(&keys);
        self.tab_stops = keys;
        true
    }

    fn accepts_focus(&self, key: EmbeddedViewKey) -> bool {
        self.submitted
            .iter()
            .any(|placement| placement.key == key && placement.interactive)
    }

    pub(super) fn enter_view(&mut self, focus: EmbeddedViewFocus) {
        if self.accepts_focus(focus.key) {
            self.host.enter_view(focus);
        }
    }

    pub(super) fn take_tab_exits(&mut self) -> Vec<EmbeddedViewFocus> {
        let mut exits = self.host.take_tab_exits();
        exits.retain(|focus| self.accepts_focus(focus.key));
        exits
    }

    #[cfg(all(target_os = "windows", feature = "wgpu"))]
    pub(super) fn window_event(
        &mut self,
        event: &plico_renderer::UiEvent,
        modifiers: plico_renderer::Modifiers,
        ui_buttons: u32,
    ) -> bool {
        self.host.window_event(event, modifiers, ui_buttons)
    }

    #[cfg(all(target_os = "windows", feature = "wgpu"))]
    pub(super) fn cursor(&self) -> Option<plico_renderer::style::CursorStyle> {
        self.host.cursor()
    }

    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    pub(super) fn surface_bound(&self) -> bool {
        !self.host.composited()
    }

    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    pub(super) fn set_dialog_parent(&mut self, parent: Option<plico_window::DialogParent>) {
        self.host.set_dialog_parent(parent);
    }

    pub(super) fn hide(&mut self) {
        self.apply(Vec::new(), [0.; 2], self.scale);
    }
}

pub(super) fn dispatch_semantic_action(
    source: &mut dyn FrameSource,
    views: Option<&mut EmbeddedViews>,
    action: SemanticAction,
) -> bool {
    if let Some(views) = views
        && let SemanticAction::Focus { target } = action
        && let Some(key) = source.embedded_view_for_semantic_focus(target)
    {
        if !views.accepts_focus(key) || !source.handle_semantic_action(action) {
            return false;
        }
        views.enter_view(EmbeddedViewFocus {
            key,
            backwards: false,
        });
        return true;
    }
    source.handle_semantic_action(action)
}

impl super::App {
    pub(super) fn drain_embedded_view_tab_exits(&mut self) {
        let exits = self
            .embedded_views
            .as_mut()
            .map(EmbeddedViews::take_tab_exits)
            .unwrap_or_default();
        for exit in exits {
            self.dispatch_event(plico_renderer::UiEvent::EmbeddedViewTabExit(exit));
        }
    }
}

impl Drop for EmbeddedViews {
    fn drop(&mut self) {
        self.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type PlacementCommit = (Vec<EmbeddedViewPlacement>, f64);

    struct FixedHost {
        keys: Vec<EmbeddedViewKey>,
        commits: Rc<RefCell<Vec<PlacementCommit>>>,
    }

    impl EmbeddedViewHost for FixedHost {
        fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
            self.keys.clone()
        }

        fn place_views(&mut self, placements: &[EmbeddedViewPlacement], scale: f64) {
            self.commits.borrow_mut().push((placements.to_vec(), scale));
        }
    }

    fn placement(key: EmbeddedViewKey) -> EmbeddedViewPlacement {
        EmbeddedViewPlacement {
            key,
            frame: [1., 2., 50., 100.],
            clip: [2., 3., 50., 100.],
            layout_size: [49., 98.],
            radii: [3.; 4],
            corner_smoothing: 1.,
            covers: vec![[4., 5., 10., 12.]],
            opacity: 1.,
            interactive: true,
        }
    }

    #[test]
    fn rejected_frames_keep_current_placement_and_accepted_frames_translate_once() {
        let key = EmbeddedViewKey::from_parts(1, 1).unwrap();
        let commits = Rc::new(RefCell::new(Vec::new()));
        let mut views = EmbeddedViews::new(Box::new(FixedHost {
            keys: vec![key],
            commits: commits.clone(),
        }));
        let original = placement(key);
        views.finish_frame(false, vec![original.clone()], [14., 11.], 2.);
        assert!(commits.borrow().is_empty());

        views.finish_frame(true, vec![original.clone()], [14., 11.], 2.);
        let (shifted, scale) = &commits.borrow()[0].clone();
        assert_eq!(*scale, 2.);
        assert_eq!(shifted[0].frame, [15., 13., 64., 111.]);
        assert_eq!(shifted[0].clip, [16., 14., 64., 111.]);
        assert_eq!(shifted[0].covers, vec![[18., 16., 24., 23.]]);
        assert_eq!(shifted[0].layout_size, original.layout_size);
        assert_eq!(shifted[0].radii, original.radii);

        views.finish_frame(true, vec![original.clone()], [14., 11.], 2.);
        views.finish_frame(false, Vec::new(), [0.; 2], 2.);
        assert_eq!(commits.borrow().len(), 1);
        views.finish_frame(true, vec![original], [14., 11.], 1.5);
        assert_eq!(commits.borrow().len(), 2);
        drop(views);
        assert_eq!(commits.borrow()[2], (Vec::new(), 1.5));
    }
    #[test]
    fn tab_transfers_follow_only_the_last_accepted_interactive_placement() {
        #[derive(Default)]
        struct KeyboardHost {
            entered: Rc<RefCell<Vec<EmbeddedViewFocus>>>,
            exits: Rc<RefCell<Vec<EmbeddedViewFocus>>>,
        }

        impl EmbeddedViewHost for KeyboardHost {
            fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
                Vec::new()
            }
            fn place_views(&mut self, _: &[EmbeddedViewPlacement], _: f64) {}
            fn supports_keyboard_navigation(&self) -> bool {
                true
            }
            fn enter_view(&mut self, focus: EmbeddedViewFocus) {
                self.entered.borrow_mut().push(focus);
            }
            fn take_tab_exits(&mut self) -> Vec<EmbeddedViewFocus> {
                std::mem::take(&mut *self.exits.borrow_mut())
            }
        }

        let host = KeyboardHost::default();
        let entered = host.entered.clone();
        let exits = host.exits.clone();
        let key = EmbeddedViewKey::from_parts(1, 1).unwrap();
        let focus = EmbeddedViewFocus {
            key,
            backwards: true,
        };
        let mut views = EmbeddedViews::new(Box::new(host));
        assert!(!views.finish_frame(false, vec![placement(key)], [0.; 2], 1.));
        views.enter_view(focus);
        assert!(entered.borrow().is_empty());

        assert!(views.finish_frame(true, vec![placement(key)], [0.; 2], 1.));
        views.enter_view(focus);
        assert_eq!(*entered.borrow(), vec![focus]);
        exits.borrow_mut().push(focus);
        assert_eq!(views.take_tab_exits(), vec![focus]);

        let mut inert = placement(key);
        inert.interactive = false;
        assert!(views.finish_frame(true, vec![inert], [0.; 2], 1.));
        exits.borrow_mut().push(focus);
        assert!(views.take_tab_exits().is_empty());
        views.enter_view(focus);
        assert_eq!(*entered.borrow(), vec![focus]);
    }

    #[test]
    fn hit_routing_applies_clip_covers_and_scaled_rounded_corners() {
        let mut placement = EmbeddedViewPlacement {
            key: EmbeddedViewKey::from_parts(1, 1).unwrap(),
            frame: [10., 20., 110., 100.],
            clip: [10., 20., 110., 90.],
            layout_size: [50., 40.],
            radii: [10.; 4],
            corner_smoothing: 1.,
            covers: vec![[45., 50., 55., 60.]],
            opacity: 1.,
            interactive: true,
        };
        let shape = view_outline(&placement);
        let check = |p: &EmbeddedViewPlacement, x, y| accepts_pointer(p, &shape, Point::new(x, y));
        assert!(check(&placement, 72., 59.));
        assert!(!check(&placement, 11., 21.));
        assert!(!check(&placement, 48., 56.));
        assert!(!check(&placement, 67., 93.));
        placement.interactive = false;
        assert!(!check(&placement, 72., 59.));
    }
}
