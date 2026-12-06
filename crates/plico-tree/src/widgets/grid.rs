//! Owned CSS Grid container (`grid()`) backed by Taffy Grid layout.

use std::any::Any;
use std::hash::Hash;

use kurbo::Affine;
use plico::{Track, TrackSize};
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};
use taffy::prelude::*;

use crate::{
    impl_box_style_methods,
    key::{Key, NodeId},
    style::{BoxStyle, FlexDirection},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, InnerResponse, LayoutCx, PaintCx, Point, Response, Size,
        Widget, WidgetSpec,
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

/// Retained CSS Grid container widget.
pub struct GridWidget {
    style: BoxStyle,
    columns: Vec<Track>,
    rows: Vec<Track>,
}

impl GridWidget {
    fn grid_taffy_style(&self) -> taffy::Style {
        let mut s = self.style.to_taffy_flex(FlexDirection::Column);
        s.display = taffy::Display::Grid;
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

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children = cx.children();
        let mut taffy: TaffyTree<NodeId> = TaffyTree::with_capacity(children.len() + 1);
        let mut child_taffy_ids = Vec::with_capacity(children.len());
        for &child in &children {
            let child_style = cx.child_taffy_style(child);
            if let Ok(tid) = taffy.new_leaf_with_context(child_style, child) {
                child_taffy_ids.push((child, tid));
            }
        }
        let child_ids_only: Vec<_> = child_taffy_ids.iter().map(|&(_, tid)| tid).collect();
        let Ok(root_tid) = taffy.new_with_children(self.grid_taffy_style(), &child_ids_only) else {
            return constraints.min;
        };

        let avail = taffy::Size {
            width: if constraints.max.width.is_finite() {
                AvailableSpace::Definite(constraints.max.width)
            } else {
                AvailableSpace::MaxContent
            },
            height: if constraints.max.height.is_finite() {
                AvailableSpace::Definite(constraints.max.height)
            } else {
                AvailableSpace::MaxContent
            },
        };

        let _ =
            taffy.compute_layout_with_measure(
                root_tid,
                avail,
                |inputs, _tid, node_context, _style| {
                    let Some(&mut child_id) = node_context else {
                        return taffy::LayoutOutput::from_outer_size(taffy::Size::ZERO);
                    };
                    let max_w = inputs.known_dimensions.width.unwrap_or(
                        match inputs.available_space.width {
                            AvailableSpace::Definite(v) => v,
                            AvailableSpace::MinContent => 0.,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    );
                    let max_h = inputs.known_dimensions.height.unwrap_or(
                        match inputs.available_space.height {
                            AvailableSpace::Definite(v) => v,
                            AvailableSpace::MinContent => 0.,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    );
                    let min_w = inputs.known_dimensions.width.unwrap_or(0.);
                    let min_h = inputs.known_dimensions.height.unwrap_or(0.);
                    let measured = cx.layout_child(
                        child_id,
                        BoxConstraints {
                            min: Size::new(min_w, min_h),
                            max: Size::new(max_w, max_h),
                        },
                    );
                    taffy::LayoutOutput::from_outer_size(taffy::Size {
                        width: measured.width,
                        height: measured.height,
                    })
                },
            );

        for &(child_id, tid) in &child_taffy_ids {
            if let Ok(layout) = taffy.layout(tid) {
                let final_size = Size::new(layout.size.width, layout.size.height);
                cx.layout_child(child_id, BoxConstraints::tight(final_size));
                cx.place_child(child_id, Point::new(layout.location.x, layout.location.y));
            }
        }

        let root_size = taffy
            .layout(root_tid)
            .map(|l| Size::new(l.size.width, l.size.height))
            .unwrap_or(constraints.min);
        constraints.constrain(root_size)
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

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned CSS Grid container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Grid {
    key: Option<Key>,
    style: BoxStyle,
    columns: Vec<Track>,
    rows: Vec<Track>,
}

impl Grid {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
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
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style || widget.columns != self.columns || widget.rows != self.rows
        {
            widget.style = self.style;
            widget.columns = self.columns;
            widget.rows = self.rows;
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
    }
}
