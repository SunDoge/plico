//! Owned CSS Grid container (`grid()`) backed by Taffy Grid layout.

use crate::widget::prelude::*;
use plico::{
    GridFlow, GridTemplate, Track,
    taffy_layout::{GridTracks, apply_grid_tracks, grid_areas, grid_auto_flow},
};
use taffy::{prelude::length, style::GridTemplateAreas};

use crate::style::FlexDirection;

use super::panel_glass::{GlassProgram, PanelGlass, paint_panel};

/// Retained CSS Grid container backed by the shared layout graph.
pub struct GridWidget {
    style: BoxStyle,
    template: GridTemplate,
    flow: GridFlow,
    column_gap: Option<f32>,
    row_gap: Option<f32>,
    baselines: [Option<f32>; 2],
    named_areas: Option<GridTemplateAreas<String>>,
    glass: Option<Box<PanelGlass>>,
}

impl GridWidget {
    fn grid_taffy_style(&self) -> taffy::Style {
        let mut s = self.style.to_taffy_flex(FlexDirection::Column);
        s.display = taffy::Display::Grid;
        s.gap.width = length(self.column_gap.unwrap_or(self.style.gap));
        s.gap.height = length(self.row_gap.unwrap_or(self.style.gap));
        apply_grid_tracks(&mut s, &self.template, GridTracks::Individual);
        s.grid_template_areas.clone_from(&self.named_areas);
        s.grid_auto_flow = grid_auto_flow(self.flow);
        s
    }
}

impl Widget for GridWidget {
    fn layout_baselines(&self) -> [Option<f32>; 2] {
        self.baselines
    }

    fn taffy_style(&self) -> taffy::Style {
        self.grid_taffy_style()
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.grid_taffy_style();
        let (size, baselines) = cx.layout_children_with_baselines(root_style, constraints);
        self.baselines = baselines;
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        paint_panel(self.glass.as_deref(), self.style, cx, scene);
        cx.paint_box_children(scene, &self.style);
    }
}

/// Owned CSS Grid container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
#[derive(Default)]
pub struct Grid {
    key: Option<Key>,
    style: BoxStyle,
    glass_program: Option<GlassProgram>,
    template: GridTemplate,
    flow: GridFlow,
    column_gap: Option<f32>,
    row_gap: Option<f32>,
}

impl Grid {
    impl_box_style_methods!(style, glass_program);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        column_gap(gap: f32) => column_gap = gap.is_finite().then_some(gap.max(0.));
        row_gap(gap: f32) => row_gap = gap.is_finite().then_some(gap.max(0.));
        grid_columns(tracks: impl IntoIterator<Item = Track>) => template.columns = tracks.into_iter().collect();
        grid_rows(tracks: impl IntoIterator<Item = Track>) => template.rows = tracks.into_iter().collect();
        grid_flow(flow: GridFlow) => flow = flow;
        grid_auto_rows(tracks: impl IntoIterator<Item = Track>) => template.auto_rows = tracks.into_iter().collect();
        grid_auto_columns(tracks: impl IntoIterator<Item = Track>) => template.auto_columns = tracks.into_iter().collect();
    }

    /// Distribute the available width over equally weighted columns.
    pub fn equal_columns(self, count: usize) -> Self {
        self.grid_columns(std::iter::repeat_n(Track::Fr(1.), count.max(1)))
    }

    /// Apply a validated grid template, including named areas.
    pub fn grid_template(mut self, template: GridTemplate) -> Option<Self> {
        if !template.valid() {
            return None;
        }
        self.template = template;
        Some(self)
    }

    child_component!(container);
}

impl WidgetSpec for Grid {
    crate::widget::keyed_spec!(GridWidget => Response);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        (
            GridWidget {
                style: self.style,
                glass: self.glass_program.map(GlassProgram::panel),
                named_areas: grid_areas(&self.template),
                template: self.template,
                flow: self.flow,
                column_gap: self.column_gap,
                row_gap: self.row_gap,
                baselines: [None; 2],
            },
            Response::idle(enabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = widget.style.update(self.style);
        if !dirty.is_empty() {
            PanelGlass::update(&mut widget.glass, self.glass_program);
        }
        if widget.template != self.template {
            widget.named_areas = grid_areas(&self.template);
            widget.template = self.template;
            dirty |= DirtyFlags::LAYOUT_PAINT;
        }
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => flow, column_gap, row_gap);
        (dirty, Response::idle(!self.style.disabled))
    }
}

/// Declare a CSS Grid container.
#[inline]
pub fn grid() -> Grid {
    Grid::default()
}
