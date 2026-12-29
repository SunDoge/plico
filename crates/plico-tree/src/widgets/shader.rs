//! Owned WGSL surfaces backed by the renderer's retained shader effects.

use std::sync::Arc;

use crate::widget::prelude::*;

use plico::{ShaderAsset, ShaderTransition, ShaderValue};
use plico_renderer::{ShaderEffect, ShaderEffectId, ShaderEffectSource};

mod uniform_motion;
use uniform_motion::UniformMotion;

#[must_use = "call .show(ui) to draw the surface"]
#[derive(plico::Defaults)]
#[required(asset)]
pub struct Shader<'a> {
    asset: ShaderAsset,
    key: Option<Key>,
    style: BoxStyle,
    values: &'a [f32],
    parameters: Vec<(String, ShaderValue)>,
    transitions: Vec<ShaderTransition>,
    reduce_motion: bool,
    time: f32,
    pointer_uniforms: bool,
    outset: [f32; 2],
    animated: bool,
    paused: bool,
    now: Duration,
}

pub struct ShaderWidget {
    id: ShaderEffectId,
    asset: ShaderAsset,
    program: Result<ShaderEffectSource, String>,
    source: Option<ShaderEffectSource>,
    diagnostic: Option<String>,
    style: BoxStyle,
    values: Arc<[f32]>,
    motion: UniformMotion,
    pointer_uniforms: bool,
    outset: [f32; 2],
    elapsed: Duration,
    started_at: Option<Duration>,
    time: f32,
}

fn same_program(a: ShaderAsset, b: ShaderAsset) -> bool {
    a.source() == b.source()
        && a.is_module() == b.is_module()
        && a.reads_backdrop() == b.reads_backdrop()
        && a.backdrop_prefiltered().map(f32::to_bits) == b.backdrop_prefiltered().map(f32::to_bits)
        && a.builtin_kind() == b.builtin_kind()
}

impl PaintCx<'_> {
    /// Use local logical bounds for both placement and physical shader resolution.
    pub fn paint_shader(
        &self,
        scene: &mut Scene,
        bounds: Rect,
        id: ShaderEffectId,
        source: ShaderEffectSource,
        time: f32,
        values: Arc<[f32]>,
    ) {
        let size = [bounds.width() as f32, bounds.height() as f32];
        let effect = ShaderEffect::new(id, source, size, self.device_scale(), time, values);
        scene.draw_shader_effect(effect, Affine::translate(bounds.origin().to_vec2()));
    }
}

impl Widget for ShaderWidget {
    crate::widget::impl_taffy_box_style!(Column);

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style.resolve_size(constraints, 0., 0.)
    }

    fn tracks_world_rect(&self) -> bool {
        self.pointer_uniforms
    }

    fn paint_outset(&self) -> [f32; 2] {
        self.outset
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let Some(source) = &self.source else {
            return;
        };
        let [x, y] = self.outset;
        let rect = cx.rect().inflate(f64::from(x), f64::from(y));
        let (values, moving) = self.motion.sample(cx.now(), &self.values);
        let uniforms = if self.pointer_uniforms {
            let pointer = cx.tree.pointer_position().map_or([-1., -1.], |point| {
                let pod = cx.tree.pod(cx.node_id);
                let local = pod.world_to_local(point);
                [local.x as f32 + x, local.y as f32 + y]
            });
            pointer
                .into_iter()
                .chain(values.iter().copied())
                .collect::<Arc<[f32]>>()
        } else {
            values
        };
        let mut elapsed = self.elapsed;
        if let Some(start) = self.started_at {
            elapsed += cx.now().saturating_sub(start);
        }
        if moving || self.started_at.is_some() {
            cx.repaint_next_frame();
        }
        if self.style.clip {
            let shape = self.style.contour(rect).shape();
            scene.push_clip(&shape);
        }
        cx.paint_shader(
            scene,
            rect,
            self.id,
            source.clone(),
            self.time + elapsed.as_secs_f32(),
            uniforms,
        );
        if self.style.clip {
            scene.pop_layer();
        }
    }
}

impl<'a> Shader<'a> {
    impl_box_style_methods!(style);

    pub(super) fn box_style(mut self, style: BoxStyle) -> Self {
        self.style = style;
        self
    }

    plico::builder_setters! {
        key(value: impl Hash) => key = Some(Key::of(value));
        values(values: &'a [f32]);
    }

    /// Set a named float or float-vector uniform on a complete WGSL module.
    /// A repeated name replaces its earlier value.
    pub fn param(mut self, name: &str, value: impl Into<ShaderValue>) -> Self {
        let value = value.into();
        if let Some((_, current)) = self.parameters.iter_mut().find(|(key, _)| key == name) {
            *current = value;
        } else {
            self.parameters.push((name.to_owned(), value));
        }
        self
    }

    plico::builder_setters! {
        /// Provide the starting shader time, in seconds. Paused surfaces hold that time plus any elapsed time.
        time(seconds: f32);
        /// Prefix the supplied uniforms with the cursor position in surface-local logical pixels.
        /// The prefix is `[-1., -1.]` when the cursor is outside the window.
        pointer_uniforms() => pointer_uniforms = true;
    }

    /// Expand shader coverage beyond the widget's layout bounds in DIPs.
    pub fn paint_outset(mut self, x: f32, y: f32) -> Self {
        self.outset = [x, y].map(|value| if value.is_finite() { value.max(0.) } else { 0. });
        self
    }

    /// Retarget a scalar from its current painted value over the given duration.
    pub fn transition_value(mut self, index: usize, milliseconds: u16) -> Self {
        let transition = ShaderTransition {
            index,
            milliseconds,
        };
        if let Some(current) = self
            .transitions
            .iter_mut()
            .find(|current| current.index == index)
        {
            *current = transition;
        } else {
            self.transitions.push(transition);
        }
        self
    }

    plico::builder_setters! {
        animated(animated: bool);
        paused(paused: bool);
    }

    /// Submit the surface, returning a diagnostic if the program is invalid.
    pub fn show(mut self, ui: &mut Ui<'_>) -> Result<(), String> {
        self.now = ui.now();
        self.reduce_motion = ui.reduced_motion();
        let (id, result) = ui.widget(self);
        let active = ui.tree.pod(id).as_widget().and_then(|widget| {
            let shader = widget.as_any().downcast_ref::<ShaderWidget>()?;
            Some(shader.pointer_uniforms && shader.source.is_some())
        }) == Some(true);
        let observers = &mut ui.tree.pointer_paint;
        if active {
            if !observers.contains(&id) {
                observers.push(id);
            }
        } else {
            observers.retain(|&node| node != id);
        }
        result
    }
}

leaf_component!(Shader<'_> => Result<(), String>);

impl WidgetSpec for Shader<'_> {
    crate::widget::keyed_spec!(ShaderWidget => Result<(), String>);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let mut widget = ShaderWidget {
            id: ShaderEffectId::new(),
            asset: self.asset,
            program: ShaderEffectSource::try_from(self.asset),
            source: None,
            diagnostic: None,
            style: self.style,
            values: Arc::from([]),
            motion: UniformMotion::default(),
            pointer_uniforms: self.pointer_uniforms,
            outset: self.outset,
            elapsed: Duration::ZERO,
            started_at: None,
            time: 0.,
        };
        let (_, response) = self.update(&mut widget);
        (widget, response)
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = widget.style.update(self.style);
        if !same_program(widget.asset, self.asset) {
            widget.program = ShaderEffectSource::try_from(self.asset);
        }
        widget.asset = self.asset;

        let surface = widget
            .program
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|source| {
                let values = self.resolve_values(source)?;
                if self
                    .transitions
                    .iter()
                    .any(|transition| transition.index >= values.len())
                {
                    return Err("shader transition index is outside the uniform values".into());
                }
                if !self.time.is_finite() {
                    return Err("shader time must be finite".into());
                }
                Ok((source, values))
            });
        let response = match surface {
            Ok((source, values)) => {
                let new_program = widget.source.as_ref() != Some(source);
                if new_program {
                    widget.source = Some(source.clone());
                    widget.elapsed = Duration::ZERO;
                    widget.started_at = None;
                    dirty |= DirtyFlags::PAINT;
                }
                let transitions = if new_program || self.reduce_motion {
                    &[][..]
                } else {
                    &self.transitions
                };
                if widget
                    .motion
                    .retarget(self.now, &widget.values, &values, transitions)
                {
                    dirty |= DirtyFlags::PAINT;
                }
                if widget.values.as_ref() != values.as_ref() {
                    widget.values = Arc::from(values.as_ref());
                    dirty |= DirtyFlags::PAINT;
                }
                dirty |= update_fields!(widget, self, PAINT => time);
                dirty |= update_fields!(widget, self, PAINT => pointer_uniforms);
                widget.diagnostic = None;
                Ok(())
            }
            Err(error) => {
                let error = match self.asset.source_path() {
                    Some(path) => format!("{path}: {error}"),
                    None => error,
                };
                widget.diagnostic = Some(error.clone());
                Err(error)
            }
        };
        if self.reduce_motion && widget.motion.retarget(self.now, &[], &[], &[]) {
            dirty |= DirtyFlags::PAINT;
        }
        if widget.update_clock(
            self.now,
            self.animated && !self.paused && !self.reduce_motion && widget.source.is_some(),
        ) {
            dirty |= DirtyFlags::PAINT;
        }
        dirty |= update_fields!(widget, self, PAINT => outset);
        (dirty, response)
    }
}

impl Shader<'_> {
    fn resolve_values(&self, source: &ShaderEffectSource) -> Result<Cow<'_, [f32]>, String> {
        let limit = if self.pointer_uniforms { 254 } else { 256 };
        if self.parameters.is_empty() {
            if self.values.len() > limit || !self.values.iter().all(|value| value.is_finite()) {
                return Err("shader values must be finite and fit in the uniform buffer".into());
            }
            return Ok(Cow::Borrowed(self.values));
        }
        if !self.values.is_empty() {
            return Err("choose named shader parameters or raw values(), not both".into());
        }
        if self.pointer_uniforms {
            return Err("choose named shader parameters or pointer_uniforms(), not both".into());
        }
        source.encode_parameters(&self.parameters).map(Cow::Owned)
    }
}

impl ShaderWidget {
    pub(crate) fn diagnostic(&self) -> Option<&str> {
        self.diagnostic.as_deref()
    }

    fn update_clock(&mut self, now: Duration, running: bool) -> bool {
        match (self.started_at, running) {
            (None, true) => self.started_at = Some(now),
            (Some(start), false) => {
                self.elapsed += now.saturating_sub(start);
                self.started_at = None;
            }
            _ => return false,
        }
        true
    }
}

pub fn shader(asset: &ShaderAsset) -> Shader<'_> {
    Shader::with_defaults(*asset)
}
