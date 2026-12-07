//! MyGO's Charts gallery, using the retained Plico drawing and mark APIs.
//! Reference: examples/gallery/charts.go at 74c3f26d (crates/plico/third_party/mygo-LICENSE).
use plico::{
    Layout,
    chart::{self, Axes, Band, Curve, Linear, Log, Stacking, SymLog, Tick},
    drawing::{BezPath, Drawing, Point, Rect},
    prelude::*,
};
use std::time::Duration;

pub(crate) mod audio;
mod page;
pub(crate) use page::ChartPage;
pub(crate) mod retained;
mod scales;
pub(crate) mod waveforms;
pub(crate) use scales::{latency, signed};

mod distribution;
pub(crate) use distribution::{donut, scatter, visits};

mod series;
pub(crate) use series::{live, sales};

const MONTHS: &[&str] = &[
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const COLORS: [Color; 4] = [
    Color::Literal(0x3b82f6),
    Color::Literal(0x10b981),
    Color::Literal(0xf59e0b),
    Color::Literal(0xec4899),
];

const SHARES: [f64; 4] = [46., 31., 14., 9.];
const PLATFORMS: [&str; 4] = ["macOS", "Windows", "Linux", "Browsers"];

const VISITS: [&[f64]; 3] = [
    &[30., 34., 38., 36., 42., 47., 45., 52., 58., 55., 61., 66.],
    &[12., 15., 13., 19., 24., 22., 28., 31., 27., 35., 38., 36.],
    &[20., 19., 22., 21., 23., 22., 25., 24., 27., 26., 28., 30.],
];

#[derive(Clone, Debug, PartialEq)]
pub struct Charts {
    sales: [f64; 12],
    month: Option<usize>,
    sample: Option<usize>,
    stacking: usize,
    log: bool,
    sym_region: usize,
    shuffle: u64,
}

impl Default for Charts {
    fn default() -> Self {
        Self {
            sales: std::array::from_fn(|i| {
                40. + 50. * (i as f64 / 3.5).sin() + 20. * noise(i as u64)
            }),
            month: None,
            sample: None,
            stacking: 0,
            log: true,
            sym_region: 0,
            shuffle: 0,
        }
    }
}

#[component]
pub(crate) fn page(cx: &mut UiContext<'_>, state: &mut Charts) {
    column(cx)
        .grow(1.)
        .min_height(0.)
        .scroll_y(true)
        .padding_right(22.)
        .gap(16.)
        .children(|cx| {
            text(cx, "Charts").font_size(24).weight(650);
            row(cx)
                .gap(16.)
                .wrap(true)
                .align(Align::Start)
                .children(|cx| {
                    card(cx, "Sales", |cx| sales(cx, state));
                    card(cx, "Live data", |cx| live(cx, &mut state.sample));
                    card(cx, "Visits by source", |cx| visits(cx, &mut state.stacking));
                    card(cx, "Weight and fuel use", scatter);
                    card(cx, "Users by platform", donut);
                    card(cx, "Latency across orders of magnitude", |cx| {
                        latency(cx, &mut state.log)
                    });
                    card(cx, "Signed changes around zero", |cx| {
                        signed(cx, &mut state.sym_region)
                    });
                });
        });
}

#[component]
fn card(cx: &mut UiContext<'_>, label: &str, body: impl FnOnce(&mut UiContext<'_>)) {
    column(cx)
        .flex_basis(320.)
        .grow(1.)
        .min_width(0.)
        .padding(18.)
        .gap(12.)
        .radius(10.)
        .background(Color::Surface)
        .border(1., Color::Border)
        .children(|cx| {
            text(cx, label).font_size(15).weight(650);
            body(cx);
        });
}

fn plot_chart<R>(
    cx: &mut UiContext<'_>,
    axes: Axes<'_>,
    height: f32,
    build: impl FnOnce(Layout<'_, '_>) -> InnerResponse<R>,
) -> InnerResponse<R> {
    chart::plot(cx, axes)
        .height(height)
        .gap(8.)
        .area_with_labels(
            |cx, _, tick| {
                text(cx, &tick.label)
                    .no_wrap()
                    .shrink(0.)
                    .font_size(11)
                    .color(Color::Muted);
            },
            build,
        )
}

fn draw(cx: &mut UiContext<'_>, xs: &[Tick], ys: &[Tick], series: impl FnOnce(&mut Drawing, Rect)) {
    let Some([w, h]) = cx.layout_size() else {
        return;
    };
    let bounds = Rect::new(0., 0., f64::from(w), f64::from(h));
    let mut paint = Drawing::default();
    if !xs.is_empty() || !ys.is_empty() {
        let mut grid = BezPath::new();
        for tick in ys {
            let y = chart::y(bounds, tick.at);
            grid.move_to((0., y));
            grid.line_to((bounds.x1, y));
        }
        for tick in xs {
            let x = chart::x(bounds, tick.at);
            grid.move_to((x, 0.));
            grid.line_to((x, bounds.y1));
        }
        paint.stroke(grid, Color::Border, 1.);
    }
    series(&mut paint, bounds);
    cx.draw(paint);
}

#[component]
fn legend(cx: &mut UiContext<'_>, labels: &[&str]) {
    row(cx).gap(14.).wrap(true).children(|cx| {
        for (i, label) in labels.iter().enumerate() {
            cx.keyed(i, |cx| {
                row(cx).gap(6.).align(Align::Center).children(|cx| {
                    column(cx)
                        .width(10.)
                        .height(10.)
                        .radius(3.)
                        .background(COLORS[i])
                        .end();
                    text(cx, *label).font_size(12).color(Color::Muted);
                });
            });
        }
    });
}

fn noise(index: u64) -> f64 {
    let mut bits = index.wrapping_add(0x9e37_79b9_7f4a_7c15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((bits ^ (bits >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

fn sample(second: f64) -> f64 {
    (0.52
        + 0.19 * (second * 0.13).sin()
        + 0.14 * (second * 0.49).cos()
        + 0.13 * (noise(second as i64 as u64) - 0.5))
        .clamp(0., 1.)
}
