use std::{cell::Cell, sync::LazyLock, time::Duration};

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
        (panel.program.0.paint)(panel, glass, &style, feedback, cx, scene);
    } else {
        cx.paint_box(scene, &style);
    }
}

/// One pointer carries both drawing and lazy shader validation. Only the
/// opt-in setter references the implementation, even for matched transitions.
#[derive(Clone, Copy)]
pub(super) struct GlassProgram(&'static GlassRenderer);

struct GlassRenderer {
    source: LazyLock<ShaderEffectSource>,
    paint: fn(&PanelGlass, LiquidGlass, &BoxStyle, Option<[f32; 2]>, &mut PaintCx<'_>, &mut Scene),
}

impl PartialEq for GlassProgram {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl GlassProgram {
    pub(super) fn bind() -> Self {
        static RENDERER: GlassRenderer = GlassRenderer {
            source: LazyLock::new(|| {
                super::shader::validate(liquid_glass_shader())
                    .expect("the embedded glass shader must validate")
            }),
            paint: PanelGlass::paint,
        };
        Self(&RENDERER)
    }

    pub(super) fn prefiltered(self, sigma: f32) -> ShaderEffectSource {
        LazyLock::force(&self.0.source)
            .clone()
            .with_backdrop_prefilter(Some(sigma))
            .expect("validated glass prefilter")
    }

    pub(super) fn panel(self) -> Box<PanelGlass> {
        Box::new(PanelGlass::new(self))
    }
}

/// A material bound by an opt-in constructor. Composite controls can carry
/// this through their style context without referencing shader initialization
/// in their shared rendering paths.
#[derive(Clone, Copy, PartialEq)]
pub struct BoundGlass {
    pub(super) value: LiquidGlass,
    pub(super) program: GlassProgram,
}

impl BoundGlass {
    pub fn new(value: LiquidGlass) -> Self {
        Self {
            value,
            program: GlassProgram::bind(),
        }
    }

    pub fn value(self) -> LiquidGlass {
        self.value
    }

    pub(super) fn enabled_program(self) -> Option<GlassProgram> {
        self.value.enabled.then_some(self.program)
    }
}

pub(super) struct PanelGlass {
    id: ShaderEffectId,
    pub(super) program: GlassProgram,
    started_at: Cell<Option<Duration>>,
}

impl PanelGlass {
    pub(super) fn update(slot: &mut Option<Box<Self>>, program: Option<GlassProgram>) {
        if let Some(program) = program {
            slot.get_or_insert_with(|| program.panel());
        } else {
            *slot = None;
        }
    }

    pub(super) fn new(program: GlassProgram) -> Self {
        Self {
            id: ShaderEffectId::new(),
            program,
            started_at: Cell::new(None),
        }
    }

    fn paint(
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
        let source = self.program.prefiltered(surface.blur_sigma);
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
