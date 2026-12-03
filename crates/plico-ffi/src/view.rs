use plico_core::{
    Align, Color, Display, GridLine, GridTemplate, Justify, Key, Kind, LayoutStyle, Length,
    ShaderParams, Style, UiContext,
};
use serde::Deserialize;
use std::{collections::HashSet, sync::Arc};

use crate::shaders::{self, Program};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Node {
    Element(Box<ElementNode>),
    Shader {
        key: Option<u64>,
        #[serde(deserialize_with = "shaders::resolve")]
        shader: Arc<Program>,
        width: f32,
        height: f32,
        #[serde(default)]
        values: Vec<f32>,
        #[serde(default)]
        animated: bool,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ElementNode {
    key: Option<u64>,
    element: Element,
    #[serde(default)]
    label: String,
    action: Option<u32>,
    #[serde(default)]
    style: ElementStyle,
    grid: Option<GridTemplate>,
    #[serde(default)]
    children: Vec<Node>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Element {
    Column,
    Row,
    Grid,
    Text,
    Pressable,
}

impl From<Element> for Kind {
    fn from(value: Element) -> Self {
        match value {
            Element::Column | Element::Grid => Self::Column,
            Element::Row => Self::Row,
            Element::Text => Self::Text,
            Element::Pressable => Self::ButtonBase,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ElementStyle {
    gap: f32,
    padding: f32,
    radius: f32,
    width: Option<f32>,
    height: Option<f32>,
    width_percent: Option<f32>,
    height_percent: Option<f32>,
    min_width: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    max_height: Option<f32>,
    grow: Option<f32>,
    shrink: Option<f32>,
    basis: Option<f32>,
    wrap: bool,
    align: Option<Align>,
    align_self: Option<Align>,
    justify: Option<Justify>,
    absolute: Option<[f32; 2]>,
    grid_column: Option<[i16; 2]>,
    grid_row: Option<[i16; 2]>,
    font_size: Option<u16>,
    font_weight: Option<u16>,
    foreground: Option<u32>,
    background: Option<u32>,
    hover_background: Option<u32>,
    pressed_background: Option<u32>,
    center: bool,
    disabled: bool,
}

impl ElementStyle {
    fn valid(&self) -> bool {
        [
            Some(self.gap),
            Some(self.padding),
            Some(self.radius),
            self.width,
            self.height,
            self.width_percent,
            self.height_percent,
            self.min_width,
            self.max_width,
            self.min_height,
            self.max_height,
            self.grow,
            self.shrink,
            self.basis,
        ]
        .into_iter()
        .flatten()
        .all(|value| value.is_finite() && value >= 0.)
            && (self.width.is_none() || self.width_percent.is_none())
            && (self.height.is_none() || self.height_percent.is_none())
            && self
                .absolute
                .is_none_or(|position| position.into_iter().all(f32::is_finite))
            && [
                self.foreground,
                self.background,
                self.hover_background,
                self.pressed_background,
            ]
            .into_iter()
            .flatten()
            .all(|color| color <= 0xff_ffff)
            && self.font_size.is_none_or(|size| size > 0)
            && self
                .font_weight
                .is_none_or(|weight| (1..=1000).contains(&weight))
    }

    fn resolve(&self, element: Element) -> Style {
        let defaults = Style::default();
        Style {
            gap: self.gap,
            padding: self.padding,
            radius: self.radius,
            width: self.width,
            height: self.height,
            width_percent: self.width_percent,
            height_percent: self.height_percent,
            grow: self.grow.unwrap_or(defaults.grow),
            shrink: self.shrink.unwrap_or(defaults.shrink),
            wrap: self.wrap,
            absolute: self.absolute,
            layout: LayoutStyle {
                display: if matches!(element, Element::Grid) {
                    Display::Grid
                } else {
                    Display::Flex
                },
                min_size: [
                    self.min_width.map(Length::Px),
                    self.min_height.map(Length::Px),
                ],
                max_size: [
                    self.max_width.map(Length::Px),
                    self.max_height.map(Length::Px),
                ],
                flex_basis: self.basis.map_or(Length::Auto, Length::Px),
                align_self: self.align_self,
                shrink_control: self.shrink.is_some(),
                grid_column: grid_placement(self.grid_column),
                grid_row: grid_placement(self.grid_row),
                ..Default::default()
            },
            font_size: self.font_size.unwrap_or(defaults.font_size),
            font_weight: self.font_weight.unwrap_or(defaults.font_weight),
            foreground: self.foreground.map_or(defaults.foreground, Color::Literal),
            background: self.background.map(Color::Literal),
            hover_background: self.hover_background.map(Color::Literal),
            pressed_background: self.pressed_background.map(Color::Literal),
            align: self.align.or(self.center.then_some(Align::Center)),
            justify: self.justify.or(self.center.then_some(Justify::Center)),
            disabled: self.disabled,
            ..defaults
        }
    }
}

fn grid_placement(lines: Option<[i16; 2]>) -> [GridLine; 2] {
    lines.unwrap_or_default().map(|line| {
        if line == 0 {
            GridLine::Auto
        } else {
            GridLine::Line(line)
        }
    })
}

impl Node {
    fn key(&self) -> Option<u64> {
        match self {
            Self::Element(node) => node.key,
            Self::Shader { key, .. } => *key,
        }
    }

    pub(crate) fn valid(&self) -> bool {
        self.valid_node(false)
    }

    fn valid_node(&self, inside_pressable: bool) -> bool {
        match self {
            Self::Element(node) => {
                let ElementNode {
                    element,
                    label,
                    action,
                    style,
                    grid,
                    children,
                    ..
                } = node.as_ref();
                let pressable = matches!(element, Element::Pressable);
                if pressable {
                    if inside_pressable
                        || label.trim().is_empty()
                        || !action.is_some_and(|action| action > 0)
                    {
                        return false;
                    }
                } else if action.is_some()
                    || matches!(element, Element::Text) && !children.is_empty()
                {
                    return false;
                }
                let mut keys = HashSet::new();
                style.valid()
                    && grid
                        .as_ref()
                        .is_none_or(|grid| matches!(element, Element::Grid) && grid.valid())
                    && children.iter().all(|child| {
                        child.key().is_none_or(|key| keys.insert(key))
                            && child.valid_node(inside_pressable || pressable)
                    })
            }
            Self::Shader {
                width,
                height,
                values,
                ..
            } => {
                [*width, *height]
                    .into_iter()
                    .all(|v| v.is_finite() && v > 0.)
                    && values.len() <= 256
                    && values.iter().all(|v| v.is_finite())
            }
        }
    }

    pub(crate) fn show(&self, cx: &mut UiContext<'_>, action: &mut u32) {
        self.show_at(cx, action, 0);
    }

    fn show_at(&self, cx: &mut UiContext<'_>, action: &mut u32, index: usize) {
        let key = self.key().map_or(Key::Generated(index as u64), Key::Number);
        match self {
            Self::Element(node) => {
                let ElementNode {
                    element,
                    label,
                    action: id,
                    style,
                    grid,
                    children,
                    ..
                } = node.as_ref();
                let (_, activated) = cx.element_with_grid(
                    key,
                    (*element).into(),
                    style.resolve(*element),
                    label,
                    grid.as_ref(),
                    |cx| {
                        for (index, child) in children.iter().enumerate() {
                            child.show_at(cx, action, index);
                        }
                    },
                );
                if activated && let Some(id) = id {
                    *action = *id;
                }
            }
            Self::Shader {
                shader,
                width,
                height,
                values,
                animated,
                ..
            } => {
                let style = Style {
                    width: Some(*width),
                    height: Some(*height),
                    ..Default::default()
                };
                let params = ShaderParams {
                    values: values.clone(),
                    animated: *animated,
                    ..shader.params()
                };
                cx.shader_element(key, style, &shader.source, &params);
            }
        }
    }
}
