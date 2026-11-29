//! Renderer-independent charts, following MyGO's `ui/chart`.
//!
//! Fractions increase to the right on x and upward on y.

mod nonlinear;
mod plot;
mod sampling;
mod scale;
mod selection;
mod shape;
mod stack;
mod time;

pub use nonlinear::{Log, SymLog};
pub use plot::{Axes, Plot, Side, anchor, plot, point, rect, rule_x, rule_y};
pub use sampling::{MinMaxIndex, min_max};
pub use scale::{Band, Linear, Span, Tick, extent};
pub use selection::{SelectionResponse, select};
pub use shape::{Curve, Slice, area, line, line_into, nearest, pie, polar, sector, slice_at, x, y};
pub use stack::{Segment, Stacking, stack};
pub use time::Time;
