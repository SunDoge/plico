//! Focused examples shared by the Gallery browser host and component documentation.
use plico::prelude::*;

mod badge;
mod button;
mod checkbox;
mod liquid_glass;
mod select;
mod slider;
mod switch;
mod table;
mod tabs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentPreview {
    Badge,
    Button,
    Checkbox,
    LiquidGlass,
    Select,
    Slider,
    Switch,
    Table,
    Tabs,
}

impl ComponentPreview {
    pub fn from_slug(slug: &str) -> Option<Self> {
        Some(match slug {
            "badge" => Self::Badge,
            "button" => Self::Button,
            "checkbox" => Self::Checkbox,
            "liquid-glass" => Self::LiquidGlass,
            "select" => Self::Select,
            "slider" => Self::Slider,
            "switch" => Self::Switch,
            "table" => Self::Table,
            "tabs" => Self::Tabs,
            _ => return None,
        })
    }

    #[component]
    pub fn show(self, cx: &mut UiContext) {
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .padding(16)
            .align(Align::Center)
            .justify(Justify::Center)
            .background(Color::Surface)
            .children(|cx| match self {
                Self::Badge => badge::preview(cx),
                Self::Button => button::preview(cx),
                Self::Checkbox => checkbox::preview(cx),
                Self::LiquidGlass => liquid_glass::preview(cx),
                Self::Select => select::preview(cx),
                Self::Slider => slider::preview(cx),
                Self::Switch => switch::preview(cx),
                Self::Table => table::preview(cx),
                Self::Tabs => tabs::preview(cx),
            });
    }
}
