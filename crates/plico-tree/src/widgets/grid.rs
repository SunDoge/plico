//! Owned CSS Grid container (`grid()`) backed by Taffy Grid layout.

use std::hash::Hash;

use kurbo::Affine;
use plico::{Track, TrackSize};
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};
use taffy::prelude::*;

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

fn to_min_track(track: TrackSize) -> MinTrackSizingFunction {
    match track {
        TrackSize::Auto => auto(),
        TrackSize::MinContent => min_content(),
        TrackSize::MaxContent => max_content(),
        TrackSize::Px(v) => length(v),
        TrackSize::Percent(v) => percent(v / 100.),
        TrackSize::Fr(_) => auto(),
    }
}

fn to_max_track(track: TrackSize) -> MaxTrackSizingFunction {
    match track {
        TrackSize::Auto => auto(),
        TrackSize::MinContent => min_content(),
        TrackSize::MaxContent => max_content(),
        TrackSize::Px(v) => length(v),
        TrackSize::Percent(v) => percent(v / 100.),
        TrackSize::Fr(v) => fr(v),
    }
}

fn to_grid_track(track: Track) -> TrackSizingFunction {
    match track {
        Track::Auto => auto(),
        Track::MinContent => min_content(),
        Track::MaxContent => max_content(),
        Track::Px(v) => length(v),
        Track::Percent(v) => percent(v / 100.),
        Track::Fr(v) => fr(v),
        Track::MinMax(min, max) => minmax(to_min_track(min), to_max_track(max)),
        Track::FitContent(len) => match len {
            crate::Length::Px(v) => fit_content(taffy::LengthPercentage::length(v)),
            crate::Length::Percent(v) => fit_content(taffy::LengthPercentage::percent(v / 100.)),
            crate::Length::Auto => auto(),
        },
    }
}

/// Retained CSS Grid container widget with persistent `TaffyTree` buffer.
pub struct GridWidget {
    style: BoxStyle,
    columns: Vec<Track>,
    rows: Vec<Track>,
    column_gap: Option<f32>,
    row_gap: Option<f32>,
    layout: super::flex::TaffyLayout,
}

impl GridWidget {
    fn grid_taffy_style(&self) -> taffy::Style {
        let mut s = self.style.to_taffy_flex(FlexDirection::Column);
        s.display = taffy::Display::Grid;
        s.gap.width = length(self.column_gap.unwrap_or(self.style.gap));
        s.gap.height = length(self.row_gap.unwrap_or(self.style.gap));
        s.grid_template_columns = self
            .columns
            .iter()
            .copied()
            .map(|t| taffy::GridTemplateComponent::Single(to_grid_track(t)))
            .collect();
        s.grid_template_rows = self
            .rows
            .iter()
            .copied()
            .map(|t| taffy::GridTemplateComponent::Single(to_grid_track(t)))
            .collect();
        s
    }
}

impl Widget for GridWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.grid_taffy_style()
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.grid_taffy_style();
        self.layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        if self.style.clip {
            let shape = corner_shape(
                cx.rect(),
                CornerRadii::uniform(self.style.radius),
                self.style.corner_smoothing,
            );
            scene.push_clip_layer(Affine::IDENTITY, &shape);
            cx.paint_children(scene);
            scene.pop_layer();
        } else {
            cx.paint_children(scene);
        }
    }

    crate::impl_widget_any!();
}

/// Owned CSS Grid container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Grid {
    key: Option<Key>,
    style: BoxStyle,
    columns: Vec<Track>,
    rows: Vec<Track>,
    column_gap: Option<f32>,
    row_gap: Option<f32>,
}

impl Grid {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn column_gap(mut self, gap: f32) -> Self {
        self.column_gap = gap.is_finite().then_some(gap.max(0.));
        self
    }

    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = gap.is_finite().then_some(gap.max(0.));
        self
    }

    pub fn grid_columns(mut self, tracks: impl IntoIterator<Item = Track>) -> Self {
        self.columns = tracks.into_iter().collect();
        self
    }

    pub fn grid_rows(mut self, tracks: impl IntoIterator<Item = Track>) -> Self {
        self.rows = tracks.into_iter().collect();
        self
    }

    #[track_caller]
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
    type Widget = GridWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        (
            GridWidget {
                style: self.style,
                columns: self.columns,
                rows: self.rows,
                column_gap: self.column_gap,
                row_gap: self.row_gap,
                layout: Default::default(),
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style
            || widget.columns != self.columns
            || widget.rows != self.rows
            || widget.column_gap != self.column_gap
            || widget.row_gap != self.row_gap
        {
            widget.style = self.style;
            widget.columns = self.columns;
            widget.rows = self.rows;
            widget.column_gap = self.column_gap;
            widget.row_gap = self.row_gap;
            dirty = DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (
            dirty,
            Response {
                enabled: !self.style.disabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a CSS Grid container.
#[inline]
pub fn grid() -> Grid {
    Grid {
        key: None,
        style: BoxStyle::default(),
        columns: Vec::new(),
        rows: Vec::new(),
        column_gap: None,
        row_gap: None,
    }
}
