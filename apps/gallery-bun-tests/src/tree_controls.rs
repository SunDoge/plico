//! Headless control matrices mounted directly in the retained tree.

mod accessibility;
mod alert;
mod attachment;
#[cfg(feature = "gpu-tests")]
mod capture;
mod gallery_shell;
mod menu;

use gallery::component_preview::{ComponentPreview, PreviewView};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::testing::{Command, TestClipboard};
use plico_renderer::{FrameSource, UiEvent};
use plico_tree::{TreeTester, prelude::*};

use crate::{
    accessibility::ControlState,
    ime::{ImeSelection, ImeSnapshot, preedit_event},
    input::{KeyModifier, modifier_flags},
    session::{Bounds, Target, frame_interval, test_error, virtual_duration},
};

enum Controls {
    Preview(PreviewView),
    Gallery(Box<gallery::retained_gallery::RetainedGallery>),
    Alert(alert::Alert),
    Checkout(accessibility::Checkout),
    Attachment(attachment::AttachmentView),
    Filename(FilenameState),
}

impl TreeView for Controls {
    fn theme(&self) -> Theme {
        match self {
            Self::Preview(view) => view.theme(),
            Self::Gallery(view) => view.theme(),
            _ => Theme::light(),
        }
    }

    fn take_effect(&mut self) -> Option<plico_renderer::EffectRequest> {
        match self {
            Self::Gallery(view) => view.take_effect(),
            _ => None,
        }
    }

    fn on_unhandled_key(&mut self, key: &plico::KeyEvent, now: std::time::Duration) -> bool {
        match self {
            Self::Gallery(view) => view.on_unhandled_key(key, now),
            _ => false,
        }
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        match self {
            Self::Preview(view) => return view.show(ui),
            Self::Gallery(view) => return view.show(ui),
            Self::Alert(view) => return view.show(ui),
            Self::Attachment(view) => return view.show(ui),
            _ => {}
        }
        column().align(Align::Start).show(ui, |ui| match self {
            Self::Preview(_) | Self::Gallery(..) | Self::Alert(_) | Self::Attachment(_) => {
                unreachable!()
            }
            Self::Checkout(fixture) => fixture.show(ui),
            Self::Filename(state) => {
                if editable_text(&mut state.name).show(ui).changed {
                    state.changes += 1;
                }
                if button("Other").show(ui).clicked() {
                    state.other_clicks += 1;
                }
            }
        });
    }
}

#[napi]
pub struct TreeSession {
    tester: TreeTester<Controls>,
    pub(crate) clipboard: TestClipboard,
    native_menu: Option<plico_renderer::EffectRequest>,
    #[cfg(feature = "gpu-tests")]
    capture: plico_desktop::CaptureSession,
}

impl TreeSession {
    fn with_target<T>(
        &self,
        target: Target,
        read: impl FnOnce(&plico_renderer::SemanticSnapshot, &plico_renderer::SemanticNode) -> T,
    ) -> Result<T> {
        let snapshot = self.tester.semantics();
        let node = target.find(&snapshot)?.ok_or_else(|| {
            Error::from_reason(format!(
                "missing or ambiguous {} {:?}",
                target.role, target.label
            ))
        })?;
        Ok(read(&snapshot, node))
    }

    fn mount(tester: TreeTester<Controls>) -> Self {
        Self {
            tester,
            clipboard: TestClipboard::default(),
            native_menu: None,
            #[cfg(feature = "gpu-tests")]
            capture: Default::default(),
        }
    }

    fn from_view(view: Controls) -> Self {
        Self::mount(TreeTester::new(view))
    }

    fn with_viewport(view: Controls, size: plico_tree::Size) -> Self {
        Self::mount(TreeTester::with_viewport(view, size))
    }

    fn dispatch_input(&mut self, event: UiEvent) -> Result<()> {
        let _ = self.tester.source.prepare_for_event(&mut self.tester.text);
        self.tester.dispatch_event(event);
        Ok(())
    }

    fn refresh_fixture(&mut self) {
        self.tester.source.request_rebuild();
        self.tester.frame();
    }

    fn target_center(&self, label: &str) -> Result<(f64, f64)> {
        let snapshot = self.tester.semantics();
        let node = snapshot
            .exposed_nodes()
            .into_iter()
            .find(|node| node.label.as_deref() == Some(label))
            .ok_or_else(|| Error::from_reason(format!("missing target {label:?}")))?;
        let [left, top, right, bottom] = node.bounds;
        Ok((f64::from(left + right) * 0.5, f64::from(top + bottom) * 0.5))
    }

    fn apply(&mut self, command: Command) -> Result<()> {
        self.apply_modified(command, plico::Modifiers::empty())
    }

    fn apply_modified(&mut self, command: Command, modifiers: plico::Modifiers) -> Result<()> {
        self.clipboard
            .dispatch(
                &mut self.tester.source,
                &mut self.tester.text,
                &command,
                modifiers,
            )
            .map_err(test_error)?;
        self.tester.frame();
        if matches!(self.tester.source.view(), Controls::Gallery(_)) {
            self.collect_effects()?;
        }
        Ok(())
    }
}

#[napi]
impl TreeSession {
    /// Apply the Gallery's large-text preference to a retained preview.
    #[napi]
    pub fn set_gallery_large_text(&mut self, enabled: bool) -> Result<()> {
        let Controls::Preview(view) = self.tester.view_mut() else {
            return Err(Error::from_reason("large text requires a Gallery preview"));
        };
        let mut theme = Theme::light();
        if enabled {
            theme.metrics.font_size = theme.metrics.font_size.saturating_add(2);
        }
        view.set_theme(theme);
        self.refresh_fixture();
        Ok(())
    }

    /// Inspect the exposed semantic tree in source order, optionally filtering by role.
    #[napi]
    pub fn controls(&self, role: Option<String>) -> Result<Vec<ControlState>> {
        ControlState::from_snapshot(&self.tester.semantics(), role.as_deref())
    }

    #[napi]
    pub fn semantic_click(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.apply(Command::Click {
            role: target.role,
            label: target.label,
            occurrence,
        })
    }

    #[napi]
    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        if width == 0 || height == 0 {
            return Err(Error::from_reason("viewport size must be positive"));
        }
        self.tester.resize(width, height);
        Ok(())
    }

    #[napi]
    pub fn visible(&self, target: Target) -> Result<bool> {
        Ok(target
            .find(&self.tester.semantics())?
            .is_some_and(|node| node.bounds[0] < node.bounds[2] && node.bounds[1] < node.bounds[3]))
    }

    #[napi]
    pub fn control(&self, target: Target) -> Result<ControlState> {
        self.with_target(target, ControlState::from_node)
    }

    /// Pin an accessibility target to its current mounted node.
    #[napi]
    pub fn motion_target(&self, target: Target) -> Result<String> {
        self.with_target(target, |_, node| node.id.to_string())
    }

    #[napi]
    pub fn target_motion_pending(&self, id: String) -> Result<bool> {
        let id = id
            .parse::<u64>()
            .map_err(|_| Error::from_reason("invalid motion target ID"))?;
        Ok(self.tester.source.tree.target_motion_pending(id))
    }

    #[napi]
    pub fn click_at(&mut self, x: f64, y: f64, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        let flags = modifier_flags(modifiers);
        self.apply_modified(Command::PointerMove { x, y }, flags)?;
        self.apply_modified(Command::PointerDown { x, y }, flags)?;
        self.apply_modified(Command::PointerUp { x, y }, flags)
    }

    #[napi]
    pub fn press_at(&mut self, x: f64, y: f64) -> Result<()> {
        self.apply(Command::PointerDown { x, y })
    }

    #[napi]
    pub fn move_pointer(&mut self, x: f64, y: f64) -> Result<()> {
        self.apply(Command::PointerMove { x, y })
    }

    #[napi]
    pub fn release_at(&mut self, x: f64, y: f64) -> Result<()> {
        self.apply(Command::PointerUp { x, y })
    }

    #[napi]
    pub fn secondary_click(
        &mut self,
        target: Target,
        modifiers: Option<Vec<KeyModifier>>,
    ) -> Result<()> {
        let occurrence = target.occurrence();
        self.apply_modified(
            Command::SecondaryClick {
                role: target.role,
                label: target.label,
                occurrence,
            },
            modifier_flags(modifiers),
        )
    }

    #[napi]
    pub fn focus(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.apply(Command::Focus {
            role: target.role,
            label: target.label,
            occurrence,
        })
    }

    #[napi]
    pub fn placed_text_bounds(&self, label: String) -> Result<Bounds> {
        let rect = self
            .tester
            .text_bounds(&label)
            .ok_or_else(|| Error::from_reason(format!("missing placed text {label:?}")))?;
        Ok(Bounds {
            left: rect.x0,
            top: rect.y0,
            right: rect.x1,
            bottom: rect.y1,
        })
    }

    #[napi]
    pub fn has_text(&self, label: String) -> bool {
        self.tester.has_text(&label)
    }

    #[napi]
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.tester
            .send_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
                reduced_motion: reduced,
                ..Default::default()
            }));
    }

    #[napi]
    pub fn advance(&mut self, ns: f64) -> Result<()> {
        self.tester.advance(virtual_duration(ns)?);
        Ok(())
    }

    #[napi]
    pub fn settle(&mut self, frame_ns: Option<f64>) -> Result<()> {
        if self.tester.settle_for(120, frame_interval(frame_ns)?) {
            return Ok(());
        }
        Err(test_error(plico_renderer::testing::Error::DidNotSettle {
            frames: 120,
        }))
    }

    #[napi]
    pub fn ime_preedit(&mut self, text: String, selection: Option<ImeSelection>) -> Result<()> {
        self.tester.dispatch_event(preedit_event(text, selection)?);
        Ok(())
    }

    #[napi]
    pub fn ime_commit(&mut self, text: String) {
        self.tester.dispatch_event(UiEvent::ime_commit(text));
    }

    #[napi]
    pub fn ime_state(&self) -> Option<ImeSnapshot> {
        self.tester.source.ime_state().map(Into::into)
    }

    #[napi]
    pub fn filename_state(&self) -> Result<FilenameState> {
        match self.tester.view() {
            Controls::Filename(state) => Ok(state.clone()),
            _ => Err(Error::from_reason(
                "operation requires the editable filename fixture",
            )),
        }
    }

    #[napi]
    pub fn key(&mut self, key: String, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        let flags = modifier_flags(modifiers);
        for phase in [plico::KeyPhase::Down, plico::KeyPhase::Up] {
            self.apply(Command::KeyEvent {
                event: plico::KeyEvent::logical(phase, &key, flags),
            })?;
        }
        Ok(())
    }

    #[napi]
    pub fn scroll(&mut self, x: f64, y: f64, dx: f64, dy: f64) -> Result<()> {
        use plico_renderer::{Point, WheelDeltaMode};

        if ![x, y, dx, dy].into_iter().all(f64::is_finite) {
            return Err(Error::from_reason(
                "scroll coordinates and deltas must be finite",
            ));
        }
        self.tester.dispatch_event(UiEvent::scroll(
            Point { x, y },
            [dx, dy],
            WheelDeltaMode::Pixel,
        ));
        Ok(())
    }

    #[napi]
    pub fn type_text(&mut self, text: String) -> Result<()> {
        self.apply(Command::Text { text })
    }

    #[napi]
    pub fn click(&mut self, target: Target, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        let occurrence = target.occurrence();
        self.apply_modified(
            Command::PointerClick {
                role: target.role,
                label: target.label,
                occurrence,
            },
            modifier_flags(modifiers),
        )
    }

    #[napi]
    pub fn set_numeric_value(&mut self, label: String, value: f64) -> Result<()> {
        self.apply(Command::SetValue { label, value })
    }

    #[napi]
    pub fn touch_at(
        &mut self,
        phase: crate::gestures::TouchPhase,
        x: f64,
        y: f64,
        contact: Option<u32>,
        primary: Option<bool>,
    ) -> Result<()> {
        if !x.is_finite() || !y.is_finite() {
            return Err(test_error(plico_renderer::testing::Error::PointerPosition));
        }
        use crate::gestures::TouchPhase;
        use plico_renderer::{Point, PointerPhase};
        let phase = match phase {
            TouchPhase::Down => PointerPhase::Down,
            TouchPhase::Move => PointerPhase::Move,
            TouchPhase::Up => PointerPhase::Up,
            TouchPhase::Cancel => PointerPhase::Cancel,
        };
        self.dispatch_input(UiEvent::touch(
            phase,
            Point { x, y },
            contact.unwrap_or(1),
            primary.unwrap_or(true),
        ))
    }

    #[napi]
    pub fn pointer_cursor(&self) -> String {
        format!("{:?}", self.tester.source.pointer_cursor())
    }

    #[napi]
    pub fn frame_pending(&self) -> bool {
        self.tester.frame_pending()
    }

    #[napi]
    pub fn pinch(
        &mut self,
        delta: f64,
        stage: Option<crate::gestures::GestureStage>,
    ) -> Result<()> {
        let ev = UiEvent::Gesture(plico_renderer::GestureEvent::Pinch {
            delta,
            position: None,
            phase: stage.unwrap_or_default().into(),
        });
        self.dispatch_input(ev)
    }

    #[napi]
    pub fn pan(
        &mut self,
        dx: f64,
        dy: f64,
        stage: Option<crate::gestures::GestureStage>,
    ) -> Result<()> {
        let ev = UiEvent::Gesture(plico_renderer::GestureEvent::Pan {
            position: None,
            delta_x: dx,
            delta_y: dy,
            phase: stage.unwrap_or_default().into(),
        });
        self.dispatch_input(ev)
    }

    #[napi]
    pub fn smart_zoom(&mut self) -> Result<()> {
        let ev = UiEvent::Gesture(plico_renderer::GestureEvent::DoubleTap);
        self.dispatch_input(ev)
    }

    #[napi]
    pub fn hover(&mut self, label: String) -> Result<()> {
        let (x, y) = self.target_center(&label)?;
        self.apply(Command::PointerMove { x, y })
    }

    #[napi]
    pub fn drag(&mut self, x: f64, y: f64, to_x: f64, to_y: f64) -> Result<()> {
        if ![x, y, to_x, to_y].into_iter().all(f64::is_finite) {
            return Err(test_error(plico_renderer::testing::Error::PointerPosition));
        }
        self.apply(Command::PointerMove { x, y })?;
        self.apply(Command::PointerDown { x, y })?;
        self.apply(Command::PointerMove { x: to_x, y: to_y })?;
        self.apply(Command::PointerUp { x: to_x, y: to_y })
    }
}

#[napi]
pub fn mount_retained_preview(slug: String) -> Result<TreeSession> {
    let view = ComponentPreview::from_slug(&slug)
        .map(|preview| preview.tree_view(Theme::light()))
        .ok_or_else(|| Error::from_reason(format!("unknown Gallery preview: {slug}")))?;
    Ok(TreeSession::from_view(Controls::Preview(view)))
}

#[derive(Clone)]
#[napi(object, object_from_js = false)]
pub struct FilenameState {
    pub name: String,
    pub changes: u32,
    pub other_clicks: u32,
}

#[napi]
pub fn mount_editable_filename(name: String) -> TreeSession {
    TreeSession::with_viewport(
        Controls::Filename(FilenameState {
            name,
            changes: 0,
            other_clicks: 0,
        }),
        plico_tree::Size::new(420., 160.),
    )
}
