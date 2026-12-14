//! The portable layout vocabulary maps here; Taffy stays out of application crates.
use crate::{Length, Track, TrackSize};
use taffy::{style::*, style_helpers::*};

fn lp(value: Length) -> LengthPercentage {
    match value {
        Length::Px(value) => length(value),
        Length::Percent(value) => percent(value / 100.),
        Length::Auto => length(0.),
    }
}
#[doc(hidden)]
#[inline]
pub fn alignment(a: crate::Align) -> AlignItems {
    match a {
        crate::Align::Start => AlignItems::START,
        crate::Align::Center => AlignItems::CENTER,
        crate::Align::End => AlignItems::END,
        crate::Align::Stretch => AlignItems::STRETCH,
        crate::Align::Baseline => AlignItems::BASELINE,
    }
}
#[doc(hidden)]
#[inline]
pub fn justification(a: crate::Justify) -> AlignContent {
    match a {
        crate::Justify::Start => AlignContent::START,
        crate::Justify::Center => AlignContent::CENTER,
        crate::Justify::End => AlignContent::END,
        crate::Justify::SpaceBetween => AlignContent::SPACE_BETWEEN,
        crate::Justify::SpaceAround => AlignContent::SPACE_AROUND,
        crate::Justify::SpaceEvenly => AlignContent::SPACE_EVENLY,
        crate::Justify::Stretch => AlignContent::STRETCH,
    }
}
/// Grid templates validate the CSS track grammar. The retained track setters
/// also accept individual tracks and retain their existing auto fallbacks.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum GridTracks {
    Template,
    Individual,
}

#[inline]
fn track_min(t: TrackSize, source: GridTracks) -> MinTrackSizingFunction {
    match t {
        TrackSize::Auto => auto(),
        TrackSize::MinContent => min_content(),
        TrackSize::MaxContent => max_content(),
        TrackSize::Px(v) => length(v),
        TrackSize::Percent(v) => percent(v / 100.),
        TrackSize::Fr(_) => match source {
            GridTracks::Template => unreachable!("validated track minimum"),
            GridTracks::Individual => auto(),
        },
    }
}
#[inline]
fn track_max(t: TrackSize) -> MaxTrackSizingFunction {
    match t {
        TrackSize::Auto => auto(),
        TrackSize::MinContent => min_content(),
        TrackSize::MaxContent => max_content(),
        TrackSize::Px(v) => length(v),
        TrackSize::Percent(v) => percent(v / 100.),
        TrackSize::Fr(v) => fr(v),
    }
}
#[inline]
fn track(t: Track, source: GridTracks) -> TrackSizingFunction {
    match t {
        Track::Auto => auto(),
        Track::MinContent => min_content(),
        Track::MaxContent => max_content(),
        Track::Px(v) => length(v),
        Track::Percent(v) => percent(v / 100.),
        Track::Fr(v) => fr(v),
        Track::MinMax(a, b) => minmax(track_min(a, source), track_max(b)),
        Track::FitContent(Length::Auto) if matches!(source, GridTracks::Individual) => auto(),
        Track::FitContent(v) => fit_content(lp(v)),
    }
}
/// Translate explicit and automatic grid tracks without touching named areas.
#[doc(hidden)]
#[inline]
pub fn apply_grid_tracks(style: &mut Style, template: &crate::GridTemplate, source: GridTracks) {
    let explicit = |t: &Track| GridTemplateComponent::Single(track(*t, source));
    let automatic = |t: &Track| track(*t, source);
    style.grid_template_columns = template.columns.iter().map(explicit).collect();
    style.grid_template_rows = template.rows.iter().map(explicit).collect();
    style.grid_auto_columns = template.auto_columns.iter().map(automatic).collect();
    style.grid_auto_rows = template.auto_rows.iter().map(automatic).collect();
}

/// Resolve CSS-style named areas in the order expected by Taffy.
#[doc(hidden)]
pub fn grid_areas(template: &crate::GridTemplate) -> Option<GridTemplateAreas<String>> {
    if template.areas.is_empty() {
        return None;
    }
    let mut areas = std::collections::BTreeMap::new();
    let mut columns = 0;
    for (y, row) in template.areas.iter().enumerate() {
        for (x, name) in row.split_whitespace().enumerate() {
            columns = columns.max(x + 1);
            if name == "." {
                continue;
            }
            let row = y as u16 + 1;
            let column = x as u16 + 1;
            let area = areas.entry(name).or_insert_with(|| GridTemplateArea {
                name: name.into(),
                row_start: row,
                row_end: row + 1,
                column_start: column,
                column_end: column + 1,
            });
            area.row_end = row + 1;
            area.column_end = area.column_end.max(column + 1);
        }
    }
    Some(GridTemplateAreas {
        areas: areas.into_values().collect(),
        row_count: template.areas.len() as u16,
        column_count: columns as u16,
    })
}

#[doc(hidden)]
#[inline]
pub fn grid_auto_flow(flow: crate::GridFlow) -> GridAutoFlow {
    match flow {
        crate::GridFlow::Row => GridAutoFlow::Row,
        crate::GridFlow::Column => GridAutoFlow::Column,
        crate::GridFlow::RowDense => GridAutoFlow::RowDense,
        crate::GridFlow::ColumnDense => GridAutoFlow::ColumnDense,
    }
}
