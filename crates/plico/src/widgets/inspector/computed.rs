//! Computed details and box model from MyGO ui/inspector_panel.go at 74c3f26d.
mod pane;
use super::path;
use crate::{Engine, Entity, Key, Kind, ResolvedBoxModel, prelude::*};
use std::{collections::BTreeMap, fmt::Write};

pub(super) struct Computed {
    selector: String,
    foreground: Color,
    model: ResolvedBoxModel,
    auto_margin: [bool; 4],
    values: BTreeMap<&'static str, String>,
}

fn num(v: f32) -> String {
    if v.fract() == 0. {
        v.to_string()
    } else {
        format!("{v:.1}")
    }
}
fn px(v: f32) -> String {
    if v == 0. {
        "0".into()
    } else {
        format!("{}px", num(v))
    }
}

impl Computed {
    pub fn read(engine: &Engine, root: Entity, id: Entity, model: ResolvedBoxModel) -> Self {
        let node = engine.nodes.get(id).expect("selected element");
        let mut selector = path::name(root, id, node.kind);
        match node.identity.key {
            Key::Static(key) => {
                write!(selector, "#{key}").unwrap();
            }
            Key::Number(key) => {
                write!(selector, "#{key}").unwrap();
            }
            _ => {}
        }
        let s = node.style;
        let display = match (s.layout.display, node.kind) {
            (Display::None, _) => "none",
            (Display::Grid, _) => "grid",
            (_, Kind::Text) => "text",
            (_, Kind::Image | Kind::Svg) => "image",
            (Display::Flex, _) => "flex",
            (Display::Block, _) => "block",
        };
        let mut values = BTreeMap::from([
            ("display", display.into()),
            (
                "direction",
                if s.layout.direction == Direction::Rtl {
                    "rtl"
                } else {
                    "ltr"
                }
                .into(),
            ),
            ("width", px(model.border_size[0])),
            ("height", px(model.border_size[1])),
            ("left", px(model.position[0])),
            ("top", px(model.position[1])),
            (
                "font-family",
                match s.font_family {
                    crate::FontFamily::Default => "system-ui",
                    crate::FontFamily::SansSerif => "sans-serif",
                    crate::FontFamily::Serif => "serif",
                    crate::FontFamily::Monospace => "monospace",
                }
                .into(),
            ),
            ("font-size", px(s.font_size.into())),
            ("font-weight", s.font_weight.to_string()),
            ("opacity", num(s.opacity)),
            (
                "color",
                format!("#{:08x}", engine.theme().resolve_rgba(s.foreground)),
            ),
        ]);
        if matches!(node.kind, Kind::Column | Kind::Row) && display == "flex" {
            let axis = s
                .layout
                .flex_direction
                .unwrap_or(if node.kind == Kind::Row {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                });
            values.insert(
                "flex-direction",
                match axis {
                    FlexDirection::Row => "row",
                    FlexDirection::RowReverse => "row-reverse",
                    FlexDirection::Column => "column",
                    FlexDirection::ColumnReverse => "column-reverse",
                }
                .into(),
            );
        }
        if let Some((offset, extent)) = model.scroll {
            for (key, value) in [
                ("scroll-left", offset[0]),
                ("scroll-top", offset[1]),
                ("scroll-width", extent[0]),
                ("scroll-height", extent[1]),
            ] {
                values.insert(key, px(value));
            }
        }
        Self {
            selector,
            model,
            values,
            foreground: s.foreground,
            auto_margin: s
                .resolved_edges("margin")
                .values()
                .map(|v| v == Length::Auto),
        }
    }

    pub fn clipboard(&self) -> String {
        let mut values = self.values.clone();
        for (name, sides) in [
            ("margin", self.model.margin),
            ("border-width", self.model.border),
            ("padding", self.model.padding),
        ] {
            let sides: Vec<_> = sides
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    if name == "margin" && self.auto_margin[i] {
                        "auto".into()
                    } else {
                        px(v)
                    }
                })
                .collect();
            values.insert(name, sides.join(" "));
        }
        let mut css = format!("{} {{\n", self.selector);
        for (name, value) in values {
            writeln!(css, "  {name}: {value};").unwrap();
        }
        css.push('}');
        css
    }
}
