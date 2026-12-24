//! Owned CSS Grid container (`grid()`) backed by Taffy Grid layout.

use std::hash::Hash;

use plico::{
    GridFlow, GridTemplate, Track,
    taffy_layout::{GridTracks, apply_grid_tracks, grid_areas, grid_auto_flow},
};
use plico_renderer::Scene;
use taffy::{prelude::*, style::GridTemplateAreas};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, FlexDirection},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, InnerResponse, LayoutCx, PaintCx, Response, Size, Widget,
        WidgetSpec,
    },
};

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

    crate::impl_widget_any!();
}

/// Owned CSS Grid container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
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
    }

    pub fn grid_columns(mut self, tracks: impl IntoIterator<Item = Track>) -> Self {
        self.template.columns = tracks.into_iter().collect();
        self
    }

    pub fn grid_rows(mut self, tracks: impl IntoIterator<Item = Track>) -> Self {
        self.template.rows = tracks.into_iter().collect();
        self
    }

    pub fn grid_auto_rows(mut self, tracks: impl IntoIterator<Item = Track>) -> Self {
        self.template.auto_rows = tracks.into_iter().collect();
        self
    }

    pub fn grid_auto_columns(mut self, tracks: impl IntoIterator<Item = Track>) -> Self {
        self.template.auto_columns = tracks.into_iter().collect();
        self
    }

    pub fn grid_flow(mut self, flow: GridFlow) -> Self {
        self.flow = flow;
        self
    }

    /// Apply a validated grid template, including named areas.
    pub fn grid_template(mut self, template: GridTemplate) -> Option<Self> {
        if !template.valid() {
            return None;
        }
        self.template = template;
        Some(self)
    }

    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let (_id, response, inner) = ui.container(self, children);
        InnerResponse { inner, response }
    }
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
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style
            || widget.template != self.template
            || widget.flow != self.flow
            || widget.column_gap != self.column_gap
            || widget.row_gap != self.row_gap
        {
            PanelGlass::update(&mut widget.glass, self.glass_program);
            widget.style = self.style;
            if widget.template != self.template {
                widget.named_areas = grid_areas(&self.template);
                widget.template = self.template;
            }
            widget.flow = self.flow;
            widget.column_gap = self.column_gap;
            widget.row_gap = self.row_gap;
            dirty = DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, Response::idle(!self.style.disabled))
    }
}

/// Declare a CSS Grid container.
#[inline]
pub fn grid() -> Grid {
    Grid {
        key: None,
        style: BoxStyle::default(),
        glass_program: None,
        template: GridTemplate::default(),
        flow: GridFlow::Row,
        column_gap: None,
        row_gap: None,
    }
}
