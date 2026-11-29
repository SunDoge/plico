//! Own style rules and CSS export, following MyGO ui/inspector_details.go and
//! ui/inspector_copy.go at 74c3f26d.
use super::{
    markup::{Markup, Palette},
    path,
};
use crate::{Engine, Entity, Kind, prelude::*};
use std::fmt::Write;

mod typography;
pub(super) struct Rules(Vec<Rule>);
struct Rule {
    source: Entity,
    selector: String,
    rows: Vec<(&'static str, String)>,
}

fn length(value: Length) -> String {
    match value {
        Length::Auto => "auto".into(),
        Length::Px(0.) => "0".into(),
        Length::Px(v) => format!("{v}px"),
        Length::Percent(v) => format!("{v}%"),
    }
}

fn sides(edges: [Length; 4]) -> String {
    let [t, r, b, l] = edges;
    let count = if r != l || t != b {
        4
    } else if t != r {
        2
    } else {
        1
    };
    edges[..count]
        .iter()
        .copied()
        .map(length)
        .collect::<Vec<_>>()
        .join(" ")
}

fn css_color(engine: &Engine, color: Color) -> String {
    let rgba = engine.theme().resolve_rgba(color);
    if rgba as u8 == 255 {
        format!("#{:06x}", rgba >> 8)
    } else {
        format!("#{rgba:08x}")
    }
}

impl Rule {
    fn own(engine: &Engine, root: Entity, id: Entity) -> Self {
        let node = engine.nodes.get(id).expect("declared inspector element");
        let s = node.style;
        let mut rows = Vec::new();
        let color = |c| css_color(engine, c);
        match s.layout.display {
            Display::Grid => rows.push(("display", "grid".into())),
            Display::Block => rows.push(("display", "block".into())),
            Display::None => rows.push(("display", "none".into())),
            Display::Flex => {
                if let Some(axis) = s
                    .layout
                    .flex_direction
                    .or((node.kind == Kind::Row).then_some(FlexDirection::Row))
                {
                    rows.push((
                        "flex-direction",
                        match axis {
                            FlexDirection::Row => "row",
                            FlexDirection::Column => "column",
                            FlexDirection::RowReverse => "row-reverse",
                            FlexDirection::ColumnReverse => "column-reverse",
                        }
                        .into(),
                    ));
                }
            }
        }
        let [x, y] = s.layout.gap.map(|v| v.unwrap_or(Length::Px(s.gap)));
        if x != y {
            rows.push(("row-gap", length(y)));
            rows.push(("column-gap", length(x)));
        } else if x != Length::Px(0.) {
            rows.push(("gap", length(x)));
        }
        for (key, value) in [
            (
                "width",
                s.width_percent
                    .map(Length::Percent)
                    .or(s.width.map(Length::Px)),
            ),
            (
                "height",
                s.height_percent
                    .map(Length::Percent)
                    .or(s.height.map(Length::Px)),
            ),
            (
                "min-width",
                s.layout.min_size[0].or(s.min_width.map(Length::Px)),
            ),
            (
                "min-height",
                s.layout.min_size[1].or(s.min_height.map(Length::Px)),
            ),
            (
                "max-width",
                s.layout.max_size[0].or(s.max_width.map(Length::Px)),
            ),
            (
                "max-height",
                s.layout.max_size[1].or(s.max_height.map(Length::Px)),
            ),
            (
                "flex-basis",
                (s.layout.flex_basis != Length::Auto).then_some(s.layout.flex_basis),
            ),
        ] {
            if let Some(value) = value {
                rows.push((key, length(value)));
            }
        }
        for (key, value, default) in [
            ("flex-grow", s.grow, 0.),
            ("flex-shrink", s.shrink, 1.),
            ("opacity", s.opacity, 1.),
        ] {
            if value != default {
                rows.push((key, value.to_string()));
            }
        }
        if let Some(aspect) = s.layout.aspect_ratio {
            rows.push(("aspect-ratio", aspect.to_string()));
        }
        for key in ["padding", "margin"] {
            let edges = s.resolved_edges(key).values();
            if edges != [Length::Px(0.); 4] {
                rows.push((key, sides(edges)));
            }
        }
        if s.border_width > 0. {
            rows.push((
                "border",
                format!(
                    "{} solid {}",
                    length(Length::Px(s.border_width)),
                    color(s.border_color)
                ),
            ));
        }
        if s.radius > 0. {
            rows.push(("border-radius", length(Length::Px(s.radius))));
        }
        if let Some(fill) = s.background {
            rows.push(("background-color", color(fill)));
        }
        if let Some((key, value)) = match (s.scroll_x, s.scroll_y, s.clip) {
            (true, true, _) => Some(("overflow", "scroll")),
            (true, false, _) => Some(("overflow-x", "scroll")),
            (false, true, _) => Some(("overflow-y", "scroll")),
            (false, false, true) => Some(("overflow", "clip")),
            _ => None,
        } {
            rows.push((key, value.into()));
        }
        for (key, radius) in [
            ("filter", s.foreground_blur),
            ("backdrop-filter", s.backdrop_blur),
        ] {
            if radius > 0. {
                rows.push((key, format!("blur({radius}px)")));
            }
        }
        Self {
            source: id,
            selector: path::selector(engine, root, id),
            rows,
        }
    }
}

impl Rules {
    pub fn read(engine: &Engine, root: Entity, id: Entity) -> Self {
        let mut own = Rule::own(engine, root, id);
        let mut taken = 0;
        typography::append(engine, id, &mut taken, &mut own.rows);
        let mut rules = vec![own];
        let mut source = id;
        while source != root && taken != typography::ALL {
            let Some(parent) = engine.parent(source) else {
                break;
            };
            source = parent;
            let mut rows = Vec::new();
            typography::append(engine, source, &mut taken, &mut rows);
            if !rows.is_empty() {
                rules.push(Rule {
                    source,
                    selector: path::name(root, source, engine.nodes.get(source).unwrap().kind),
                    rows,
                });
            }
        }
        Self(rules)
    }
    pub fn clipboard(&self) -> String {
        let mut css = String::new();
        for (i, rule) in self.0.iter().enumerate() {
            if i > 0 {
                writeln!(css, "\n/* Inherited from {} */", rule.selector).unwrap();
            }
            writeln!(css, "{} {{", rule.selector).unwrap();
            for (k, v) in &rule.rows {
                writeln!(css, "  {k}: {v};").unwrap();
            }
            css.push('}');
        }
        css
    }

    pub fn show(&self, cx: &mut UiContext) {
        let palette = Palette::new(cx.theme().is_dark());
        column(cx)
            .max_height(Length::Percent(45.))
            .scroll_y(true)
            .padding(8)
            .selectable(true)
            .font_family(crate::FontFamily::Monospace)
            .children(|cx| {
                for (i, rule) in self.0.iter().enumerate() {
                    column(cx).key(rule.source.raw()).shrink(0.).children(|cx| {
                        if i > 0 {
                            text(cx, format!("Inherited from {}", rule.selector))
                                .font_size(11)
                                .color(palette.muted);
                        }
                        text(cx, format!("{} {{", rule.selector)).font_size(12);
                        column(cx).padding_left(12.).shrink(0.).children(|cx| {
                            for (key, value) in &rule.rows {
                                let mut row = Markup::default();
                                row.push(key, palette.property);
                                row.push(": ", palette.text);
                                row.push(value, palette.literal);
                                row.push(";", palette.text);
                                text(cx, &row.label)
                                    .key(*key)
                                    .spans(&row.spans)
                                    .font_size(12);
                            }
                        });
                        text(cx, "}").font_size(12);
                    });
                }
            });
    }
}
