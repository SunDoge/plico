use std::{cell::Cell, sync::OnceLock, time::Duration};

use kurbo::Affine;
use plico::materials::liquid_glass_shader;
use plico_renderer::{PaintContext, ShaderEffectId, ShaderEffectSource};

use crate::{BoxStyle, LiquidGlass, PaintCx, Scene};

pub(super) fn paint_panel(
    panel: Option<&PanelGlass>,
    style: BoxStyle,
    cx: &mut PaintCx<'_>,
    scene: &mut Scene,
) {
    paint_material(panel, style, None, cx, scene);
}

pub(super) fn paint_material(
    panel: Option<&PanelGlass>,
    mut style: BoxStyle,
    feedback: Option<[f32; 2]>,
    cx: &mut PaintCx<'_>,
    scene: &mut Scene,
) {
    let glass = style
        .material
        .map(|glass| glass.follow_preferences(cx.display_preferences()));
    if let Some(glass) = glass.filter(|glass| glass.enabled)
        && let Some(panel) = panel
    {
        style.material = None;
        style.background = None;
        style.hover_background = None;
        style.pressed_background = None;
        style.border_width = 0.;
        cx.paint_box(scene, &style);
        panel.paint(glass, &style, feedback, cx, scene);
    } else {
        cx.paint_box(scene, &style);
    }
}

pub(super) struct PanelGlass {
    id: ShaderEffectId,
    source: ShaderEffectSource,
    started_at: Cell<Option<Duration>>,
}

impl PanelGlass {
    pub(super) fn for_material(material: Option<LiquidGlass>) -> Option<Box<Self>> {
        material
            .filter(|glass| glass.enabled)
            .map(|_| Box::new(Self::new()))
    }

    pub(super) fn update(slot: &mut Option<Box<Self>>, material: Option<LiquidGlass>) {
        if material.is_some_and(|glass| glass.enabled) {
            slot.get_or_insert_with(|| Box::new(Self::new()));
        } else {
            *slot = None;
        }
    }

    pub(super) fn new() -> Self {
        static SOURCE: OnceLock<ShaderEffectSource> = OnceLock::new();
        let source = SOURCE
            .get_or_init(|| {
                super::shader::validate(liquid_glass_shader())
                    .expect("the embedded glass shader must validate")
            })
            .clone();
        Self {
            id: ShaderEffectId::new(),
            source,
            started_at: Cell::new(None),
        }
    }

    pub(super) fn paint(
        &self,
        glass: LiquidGlass,
        style: &BoxStyle,
        feedback: Option<[f32; 2]>,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
    ) {
        let surface = if let Some([hover, press]) = feedback {
            glass.control_shader_surface(
                cx.theme(),
                style.radius,
                style.corner_smoothing,
                hover,
                press,
            )
        } else {
            glass.shader_surface(cx.theme(), style.radius, style.corner_smoothing)
        };
        self.paint_surface(surface, cx.rect(), cx, scene);
    }

    pub(super) fn paint_surface(
        &self,
        surface: plico::materials::GlassShaderSurface,
        rect: kurbo::Rect,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
    ) {
        let margin = f64::from(surface.outset);
        let bounds = rect.inflate(margin, margin);
        let source = self
            .source
            .clone()
            .with_backdrop_prefilter(Some(surface.blur_sigma))
            .expect("validated glass prefilter");
        let time = if surface.animated {
            cx.repaint_next_frame();
            let now = cx.now();
            let start = self.started_at.get().unwrap_or(now);
            self.started_at.set(Some(start));
            now.saturating_sub(start).as_secs_f32()
        } else {
            0.
        };
        let mut paint = PaintContext::new(
            bounds.width() as f32,
            bounds.height() as f32,
            cx.device_scale(),
            cx.text(),
        );
        paint.draw_shader_effect(self.id, source, time, surface.values.as_slice().into());
        scene.append_scene(paint.finish(), Affine::translate(bounds.origin().to_vec2()));
    }
}
