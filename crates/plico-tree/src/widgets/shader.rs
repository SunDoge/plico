//! Owned WGSL surfaces backed by the renderer's retained shader effects.

use std::{hash::Hash, sync::Arc, time::Duration};

use kurbo::Affine;
use plico::ShaderAsset;
use plico_renderer::{
    PaintContext, Scene, ShaderEffectId, ShaderEffectSource, corner_shape::corner_shape,
    style::CornerRadii,
};

use crate::{
    BoxConstraints, BoxStyle, DirtyFlags, FlexDirection, Key, LayoutCx, PaintCx, Size, Ui, Widget,
    WidgetSpec, impl_box_style_methods,
};

#[must_use = "call .show(ui) to draw the surface"]
pub struct Shader<'a> {
    asset: ShaderAsset,
    key: Option<Key>,
    style: BoxStyle,
    values: &'a [f32],
    pointer_uniforms: bool,
    outset: f32,
    animated: bool,
    paused: bool,
    now: Duration,
}

pub struct ShaderWidget {
    id: ShaderEffectId,
    asset: ShaderAsset,
    source: Result<ShaderEffectSource, String>,
    style: BoxStyle,
    values: Arc<[f32]>,
    pointer_uniforms: bool,
    outset: f32,
    elapsed: Duration,
    sampled_at: Duration,
    running: bool,
}

fn validate(asset: ShaderAsset) -> Result<ShaderEffectSource, String> {
    let source = if asset.is_module() {
        ShaderEffectSource::new_module(asset.source())
    } else {
        ShaderEffectSource::with_backdrop(asset.source(), asset.reads_backdrop())
    }?;
    source
        .with_backdrop_prefilter(asset.backdrop_prefiltered())?
        .with_builtin(asset.builtin_kind())
}

fn same_program(a: ShaderAsset, b: ShaderAsset) -> bool {
    a.source() == b.source()
        && a.is_module() == b.is_module()
        && a.reads_backdrop() == b.reads_backdrop()
        && a.backdrop_prefiltered() == b.backdrop_prefiltered()
        && a.builtin_kind() == b.builtin_kind()
}

impl Widget for ShaderWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style.resolve_size(constraints, 0., 0.)
    }

    fn tracks_world_rect(&self) -> bool {
        self.pointer_uniforms
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let Ok(source) = &self.source else {
            return;
        };
        let size = cx.size();
        let rect = cx
            .rect()
            .inflate(f64::from(self.outset), f64::from(self.outset));
        let size = Size::new(
            size.width + self.outset * 2.,
            size.height + self.outset * 2.,
        );
        let scale = cx.device_scale();
        let uniforms = if self.pointer_uniforms {
            let pointer = cx
                .tree
                .pointer_position()
                .map(|point| {
                    let pod = cx.tree.pod(cx.node_id);
                    let local = pod.world_to_local(point);
                    [local.x as f32 + self.outset, local.y as f32 + self.outset]
                })
                .unwrap_or([-1., -1.]);
            pointer
                .into_iter()
                .chain(self.values.iter().copied())
                .collect::<Arc<[f32]>>()
        } else {
            self.values.clone()
        };
        let text = cx.text();
        let mut paint = PaintContext::new(size.width, size.height, scale, text);
        if self.style.clip {
            let shape = corner_shape(
                rect,
                CornerRadii::uniform(self.style.radius),
                self.style.corner_smoothing,
            );
            scene.push_clip_layer(Affine::IDENTITY, &shape);
        }
        paint.draw_shader_effect(
            self.id,
            source.clone(),
            self.elapsed.as_secs_f32(),
            uniforms,
        );
        scene.append_scene(paint.finish(), Affine::translate((rect.x0, rect.y0)));
        if self.style.clip {
            scene.pop_layer();
        }
    }

    crate::impl_widget_any!();
}

impl<'a> Shader<'a> {
    impl_box_style_methods!(style);

    pub(super) fn box_style(mut self, style: BoxStyle) -> Self {
        self.style = style;
        self
    }

    pub fn key(mut self, value: impl Hash) -> Self {
        self.key = Some(Key::of(value));
        self
    }

    pub fn values(mut self, values: &'a [f32]) -> Self {
        self.values = values;
        self
    }

    /// Prefix the supplied uniforms with the cursor position in surface-local logical pixels.
    /// The prefix is `[-1., -1.]` when the cursor is outside the window.
    pub fn pointer_uniforms(mut self) -> Self {
        self.pointer_uniforms = true;
        self
    }

    /// Expand shader coverage beyond the widget's layout bounds in DIPs.
    pub fn paint_outset(mut self, value: f32) -> Self {
        self.outset = if value.is_finite() { value.max(0.) } else { 0. };
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Submit the surface, returning a diagnostic if the program is invalid.
    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) -> Result<(), String> {
        self.now = ui.now();
        self.paused |= ui.display_preferences().reduce_motion;
        let running = self.animated && !self.paused;
        let pointer_uniforms = self.pointer_uniforms;
        let (id, result) = ui.widget(self);
        let observers = &mut ui.tree.pointer_paint;
        if pointer_uniforms && result.is_ok() {
            if !observers.contains(&id) {
                observers.push(id);
            }
        } else {
            observers.retain(|&node| node != id);
        }
        if running && result.is_ok() {
            ui.request_untracked_animation_frame();
        }
        result
    }
}

impl WidgetSpec for Shader<'_> {
    type Widget = ShaderWidget;
    type Response = Result<(), String>;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let source = validate(self.asset);
        let response = source.as_ref().map(|_| ()).map_err(Clone::clone);
        (
            ShaderWidget {
                id: ShaderEffectId::new(),
                asset: self.asset,
                source,
                style: self.style,
                values: self.values.into(),
                pointer_uniforms: self.pointer_uniforms,
                outset: self.outset,
                elapsed: Duration::ZERO,
                sampled_at: self.now,
                running: self.animated && !self.paused,
            },
            response,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if !same_program(widget.asset, self.asset) {
            widget.asset = self.asset;
            widget.source = validate(self.asset);
            widget.elapsed = Duration::ZERO;
            dirty |= DirtyFlags::PAINT;
        } else if widget.running && self.now > widget.sampled_at {
            widget.elapsed += self.now - widget.sampled_at;
            dirty |= DirtyFlags::PAINT;
        }
        widget.sampled_at = self.now;
        widget.running = self.animated && !self.paused;
        if widget.outset != self.outset {
            widget.outset = self.outset;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.pointer_uniforms != self.pointer_uniforms {
            widget.pointer_uniforms = self.pointer_uniforms;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.values.as_ref() != self.values {
            widget.values = self.values.into();
            dirty |= DirtyFlags::PAINT;
        }
        let response = widget.source.as_ref().map(|_| ()).map_err(Clone::clone);
        (dirty, response)
    }
}

pub fn shader(asset: &ShaderAsset) -> Shader<'_> {
    Shader {
        asset: *asset,
        key: None,
        style: BoxStyle::default(),
        values: &[],
        pointer_uniforms: false,
        outset: 0.,
        animated: false,
        paused: false,
        now: Duration::ZERO,
    }
}
