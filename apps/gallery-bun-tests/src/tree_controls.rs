//! Headless control matrices mounted directly in the retained tree.

mod alert;
mod calendar;
mod menu;
mod pointer;
mod sidebar;
mod toolbar;

use gallery::component_preview::{ComponentPreview, PreviewView};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::{FrameSource, ImeEvent, SemanticRole, UiEvent};
use plico_runtime::testing::{Command, TestClipboard};
use plico_tree::{TreeTester, prelude::*};

use crate::{
    accessibility::ControlState,
    ime::ImeSnapshot,
    input::KeyModifier,
    session::{Bounds, Target, frame_interval, test_error, virtual_duration},
};

#[napi(object)]
pub struct SliderConfig {
    pub initial: f64,
    pub step: f64,
    pub vertical: bool,
    pub disabled: bool,
    pub length: f64,
}

#[napi(object)]
pub struct SwitchConfig {
    pub initial: bool,
    pub disabled: bool,
}

enum Controls {
    Preview(PreviewView),
    Calendar(calendar::Fixture),
    Sidebar(sidebar::Fixture),
    Toolbar(toolbar::Fixture),
    Alert(alert::Alert),
    Cursor(pointer::CursorDemo),
    Slider { config: SliderConfig, value: f64 },
    Switch { checked: bool, disabled: bool },
    TextInput { value: String, multiline: bool },
    Filename(FilenameState),
    NumberField { value: f64 },
    DecimalField { value: String },
}

impl TreeView for Controls {
    fn theme(&self) -> Theme {
        if let Self::Preview(view) = self {
            view.theme()
        } else {
            Theme::light()
        }
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        if let Self::Preview(view) = self {
            view.show(ui);
            return;
        }
        if let Self::Alert(alert) = self {
            alert.show(ui);
            return;
        }
        column().align(Align::Start).show(ui, |ui| match self {
            Self::Preview(_) | Self::Alert(_) => unreachable!(),
            Self::Calendar(fixture) => fixture.show(ui),
            Self::Sidebar(fixture) => fixture.show(ui),
            Self::Toolbar(fixture) => fixture.show(ui),
            Self::Cursor(cursor) => cursor.show(ui),
            Self::Slider { config, value } => {
                let length = config.length as f32;
                let (width, height) = if config.vertical {
                    (24., length)
                } else {
                    (length, 24.)
                };
                slider("Volume", value, 0.0..=100.0)
                    .step(config.step)
                    .vertical(config.vertical)
                    .disabled(config.disabled)
                    .size(width, height)
                    .show(ui);
            }
            Self::Switch { checked, disabled } => {
                switch("Notifications", checked)
                    .disabled(*disabled)
                    .show(ui);
            }
            Self::TextInput { value, multiline } => {
                if *multiline {
                    text_area("Notes", value).size(240., 96.).show(ui);
                } else {
                    text_input("Message", value).show(ui);
                }
            }
            Self::NumberField { value } => {
                number_input("Count", value, 0. ..=10., 0.5).show(ui);
                button("Outside").show(ui);
            }
            Self::DecimalField { value } => {
                decimal_input("Amount", value, "0.01")
                    .min("0")
                    .max("9007199254740992.03")
                    .show(ui);
                if button("Reset Amount").show(ui).clicked() {
                    "55.50".clone_into(value);
                }
                button("Outside").show(ui);
            }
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
    fn mount(tester: TreeTester<Controls>) -> Self {
        Self {
            tester,
            clipboard: TestClipboard::default(),
            native_menu: None,
            #[cfg(feature = "gpu-tests")]
            capture: Default::default(),
        }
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
        Ok(())
    }
}

fn modifier_flags(modifiers: Option<Vec<KeyModifier>>) -> plico::Modifiers {
    modifiers
        .unwrap_or_default()
        .into_iter()
        .fold(plico::Modifiers::empty(), |flags, modifier| {
            flags | modifier.into()
        })
}

#[napi]
impl TreeSession {
    /// Inspect the exposed semantic tree in source order, optionally filtering by role.
    #[napi]
    pub fn controls(&self, role: Option<String>) -> Result<Vec<ControlState>> {
        ControlState::from_snapshot(&self.tester.semantics(), role.as_deref())
    }

    #[napi]
    pub fn set_accessibility_enabled(&mut self, enabled: bool) {
        self.tester.set_accessibility_enabled(enabled);
    }

    #[napi]
    pub fn take_announcements(&mut self) -> Vec<String> {
        self.tester.take_accessibility_announcements()
    }

    #[napi]
    pub fn take_alerts(&mut self) -> Vec<String> {
        self.tester.take_accessibility_alerts()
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
        let role = SemanticRole::from_name(&target.role).ok_or_else(|| {
            Error::from_reason(format!("unknown semantic role {:?}", target.role))
        })?;
        Ok(self
            .tester
            .semantics()
            .node_by_role(role, &target.label, target.occurrence())
            .is_some_and(|node| node.bounds[0] < node.bounds[2] && node.bounds[1] < node.bounds[3]))
    }

    #[napi]
    pub fn control(&self, target: Target) -> Result<ControlState> {
        let role = SemanticRole::from_name(&target.role).ok_or_else(|| {
            Error::from_reason(format!("unknown semantic role {:?}", target.role))
        })?;
        let snapshot = self.tester.semantics();
        let node = snapshot
            .node_by_role(role, &target.label, target.occurrence())
            .ok_or_else(|| {
                Error::from_reason(format!(
                    "missing or ambiguous {} {:?}",
                    target.role, target.label
                ))
            })?;
        Ok(ControlState::from_node(&snapshot, node))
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
            .source
            .handle_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
                reduced_motion: reduced,
                ..Default::default()
            }));
        self.tester.frame();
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
        Err(test_error(plico_runtime::testing::Error::DidNotSettle {
            frames: 120,
        }))
    }

    #[napi]
    pub fn ime_preedit(&mut self, text: String) {
        self.tester.source.dispatch(
            &mut self.tester.text,
            UiEvent::Ime(ImeEvent::Preedit { text, cursor: None }),
        );
        self.tester.frame();
    }

    #[napi]
    pub fn ime_commit(&mut self, text: String) {
        self.tester
            .source
            .dispatch(&mut self.tester.text, UiEvent::Ime(ImeEvent::Commit(text)));
        self.tester.frame();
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
        use plico_renderer::{GesturePhase, Point, WheelDeltaMode, WheelEvent};

        if ![x, y, dx, dy].into_iter().all(f64::is_finite) {
            return Err(Error::from_reason(
                "scroll coordinates and deltas must be finite",
            ));
        }
        self.tester.source.dispatch(
            &mut self.tester.text,
            UiEvent::Wheel(WheelEvent {
                position: Point { x, y },
                delta_x: dx,
                delta_y: dy,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: plico::Modifiers::empty(),
            }),
        );
        self.tester.frame();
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
    pub fn number_field_value(&self) -> Result<f64> {
        match self.tester.view() {
            Controls::NumberField { value } => Ok(*value),
            _ => Err(Error::from_reason(
                "session does not contain a number field",
            )),
        }
    }

    #[napi]
    pub fn decimal_field_value(&self) -> Result<String> {
        match self.tester.view() {
            Controls::DecimalField { value } => Ok(value.clone()),
            _ => Err(Error::from_reason(
                "session does not contain a decimal field",
            )),
        }
    }

    #[napi]
    pub fn set_expanded(&mut self, label: String, expanded: bool) -> Result<()> {
        self.apply(Command::SetExpanded { label, expanded })
    }

    #[napi]
    pub fn set_numeric_value(&mut self, label: String, value: f64) -> Result<()> {
        self.apply(Command::SetValue { label, value })
    }

    #[napi]
    pub fn drag(&mut self, x: f64, y: f64, to_x: f64, to_y: f64) -> Result<()> {
        if ![x, y, to_x, to_y].into_iter().all(f64::is_finite) {
            return Err(test_error(plico_runtime::testing::Error::PointerPosition));
        }
        self.apply(Command::PointerMove { x, y })?;
        self.apply(Command::PointerDown { x, y })?;
        self.apply(Command::PointerMove { x: to_x, y: to_y })?;
        self.apply(Command::PointerUp { x: to_x, y: to_y })
    }
}

#[cfg(feature = "gpu-tests")]
#[napi]
impl TreeSession {
    /// Capture the retained frame using the offscreen wgpu renderer.
    #[napi]
    pub fn screenshot(
        &mut self,
        options: Option<crate::capture::ScreenshotOptions>,
    ) -> Result<crate::capture::Screenshot> {
        let (width, height) = self.tester.viewport_size();
        let scale = options
            .as_ref()
            .and_then(|options| options.scale)
            .unwrap_or(1.);
        let frame = self
            .capture
            .render(
                &mut self.tester.source,
                plico_desktop::CaptureOptions {
                    width,
                    height,
                    scale,
                    settle_passes: 0,
                },
            )
            .map_err(|error| Error::from_reason(error.to_string()))?;
        self.tester.frame();
        crate::capture::screenshot_result(frame, options.and_then(|options| options.png_path))
    }
}

#[napi]
pub fn mount_retained_preview(slug: String) -> Result<TreeSession> {
    let view = ComponentPreview::from_slug(&slug)
        .and_then(|preview| preview.tree_view(Theme::light()))
        .ok_or_else(|| Error::from_reason(format!("unknown retained Gallery preview: {slug}")))?;
    Ok(TreeSession::mount(TreeTester::new(Controls::Preview(view))))
}

#[napi]
pub fn mount_slider(config: SliderConfig) -> Result<TreeSession> {
    if !(0.0..=100.0).contains(&config.initial)
        || !config.step.is_finite()
        || config.step <= 0.
        || !(config.length as f32).is_finite()
        || config.length < 1.
    {
        return Err(Error::from_reason(
            "slider requires an initial value in [0, 100], a positive finite step, and a finite length of at least one pixel",
        ));
    }
    Ok(TreeSession::mount(TreeTester::new(Controls::Slider {
        value: config.initial,
        config,
    })))
}

#[napi]
pub fn mount_switch(config: SwitchConfig) -> TreeSession {
    TreeSession::mount(TreeTester::new(Controls::Switch {
        checked: config.initial,
        disabled: config.disabled,
    }))
}

#[napi]
pub fn mount_decimal_field(initial: String) -> TreeSession {
    TreeSession::mount(TreeTester::new(Controls::DecimalField { value: initial }))
}

#[napi]
pub fn mount_number_field(initial: f64) -> TreeSession {
    TreeSession::mount(TreeTester::new(Controls::NumberField { value: initial }))
}

#[napi]
pub fn mount_text_input(initial: String) -> TreeSession {
    TreeSession::mount(TreeTester::new(Controls::TextInput {
        value: initial,
        multiline: false,
    }))
}

#[napi]
pub fn mount_text_area(initial: String) -> TreeSession {
    TreeSession::mount(TreeTester::new(Controls::TextInput {
        value: initial,
        multiline: true,
    }))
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
    TreeSession::mount(TreeTester::with_viewport(
        Controls::Filename(FilenameState {
            name,
            changes: 0,
            other_clicks: 0,
        }),
        plico_tree::Size::new(420., 160.),
    ))
}
