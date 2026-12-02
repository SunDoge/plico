//! Frame history and chart from MyGO ui/inspector_panel.go at 2b2ff53d (MIT).
use crate::{
    Engine, Entity,
    drawing::{Drawing, RoundedRect},
    prelude::*,
};
use std::collections::{HashSet, VecDeque};

const CAPACITY: usize = 120;
const PHASES: [(&str, Color); 3] = [
    ("Build", Color::Literal(0xf2b630)),
    ("Layout", Color::Literal(0x9a7fd1)),
    ("Paint", Color::Literal(0x71b362)),
];

#[derive(Default)]
pub(crate) struct History {
    roots: HashSet<Entity>,
    samples: VecDeque<[f64; 3]>,
    hz: Option<f64>,
}

impl History {
    pub(crate) fn track(slot: &mut Option<Box<Self>>, root: Entity, visible: bool) {
        if visible {
            slot.get_or_insert_with(Default::default).roots.insert(root);
        } else if let Some(history) = slot
            && history.roots.remove(&root)
            && history.roots.is_empty()
        {
            *slot = None;
        }
    }
}

impl Engine {
    /// Whether an open inspector can consume host timing samples.
    pub fn inspector_collecting_frames(&self) -> bool {
        self.inspector_performance.is_some()
    }

    /// Record disjoint CPU build, layout and paint intervals in milliseconds.
    pub fn observe_inspector_frame(&mut self, phases: [f64; 3], refresh_hz: Option<f64>) {
        if let Some(history) = &mut self.inspector_performance
            && phases.iter().all(|ms| ms.is_finite() && *ms >= 0.)
        {
            if history.samples.len() == CAPACITY {
                history.samples.pop_front();
            }
            history.samples.push_back(phases);
            history.hz = refresh_hz.filter(|hz| hz.is_finite() && *hz > 0.);
        }
    }
}

impl History {
    fn chart(&self, width: f64, height: f64) -> Drawing {
        let mut chart = Drawing::default();
        let budget = self.hz.map(|hz| 1000. / hz);
        let scale = self
            .samples
            .iter()
            .map(|s| s.iter().sum::<f64>() * 1.1)
            .fold(budget.map_or(0., |ms| ms * 2.), f64::max);
        if scale <= 0. || height <= 10. || width <= 8. {
            return chart;
        }
        let h = height - 10.;
        let bottom = height - 4.;
        let bw = (width - 8.) / CAPACITY as f64;
        if let Some(ms) = budget {
            let y = bottom - ms / scale * h;
            chart.fill_rounded_rect(
                RoundedRect::new(4., y, width - 4., y + 1., 0.),
                Color::Muted,
            );
        }
        for (i, sample) in self.samples.iter().enumerate() {
            let x = width - 4. - (self.samples.len() - i) as f64 * bw;
            let mut y = bottom;
            for (ms, (_, color)) in sample.iter().zip(PHASES) {
                let top = y - ms / scale * h;
                chart.fill_rounded_rect(
                    RoundedRect::new(x + bw * 0.15, top, x + bw * 0.85, y, 0.),
                    color,
                );
                y = top;
            }
        }
        chart
    }
}

#[component]
#[rustfmt::skip]
pub(super) fn panel(cx: &mut UiContext, elements: usize) {
    column(cx).grow(1.).min_height(0.).scroll_y(true).padding(12).gap(12) + |cx| {
        let history = cx.engine.inspector_performance.as_deref().expect("open inspector");
        let last = history.samples.back().copied();
        let hz = history.hz;
        let sum = history.samples.iter().map(|s| s.iter().sum::<f64>());
        let average = last.map(|_| sum.clone().sum::<f64>() / history.samples.len() as f64);
        let slowest = sum.reduce(f64::max);
        let ms = |v: Option<f64>| v.map_or_else(|| "—".to_owned(), |v| format!("{v:.2} ms"));
        row(cx).wrap(true).gap(16) + |cx| {
            for (name, value) in [
                ("Last frame", ms(last.map(|s| s.iter().sum()))),
                ("Average", ms(average)),
                ("Slowest", ms(slowest)),
                (
                    "Display",
                    hz.map_or_else(|| "—".into(), |hz| format!("{hz:.1} Hz")),
                ),
                ("Elements", elements.to_string()),
            ] {
                cx.keyed(name, |cx| {
                    column(cx).gap(2).children(|cx| {
                        text(cx, name).font_size(11).color(Color::Muted);
                        text(cx, value).font_size(18).weight(600);
                    })
                });
            }
        };
        column(cx).height(150.).width_percent(100.).shrink(0.).radius(4.).border(1., Color::Border) + |cx| {
            if let Some([w, h]) = cx.layout_size() {
                let chart = cx.engine.inspector_performance.as_ref().unwrap().chart(w.into(), h.into());
                cx.draw(chart);
            }
        };
        row(cx).wrap(true).gap(14) + |cx| {
            for (i, (name, color)) in PHASES.into_iter().enumerate() {
                cx.keyed(name, |cx| {
                    row(cx).align(Align::Center).gap(6).children(|cx| {
                        column(cx).width(10.).height(10.).radius(2.).background(color).end();
                        text!(cx, "{name} {}", ms(last.map(|s| s[i]))).font_size(11);
                    })
                });
            }
        };
        if let Some(hz) = hz {
            text!(cx, "Frame budget {:.2} ms", 1000. / hz).font_size(11).color(Color::Muted);
        }
        if last.is_none() {
            text(cx, "Waiting for frame samples").color(Color::Muted);
        }
    };
}
