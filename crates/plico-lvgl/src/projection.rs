//! Properties the LVGL adapter projects from mounted Tree widgets.
use plico::{Align, Color, Justify, Length};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Root,
    Column,
    Row,
    Text,
    TextInput,
    Button,
    ButtonBase,
    Svg,
}

impl Kind {
    pub(crate) const fn is_container(self) -> bool {
        matches!(self, Self::Root | Self::Column | Self::Row)
    }

    pub(crate) const fn uses_flex(self) -> bool {
        self.is_container() || matches!(self, Self::Button | Self::ButtonBase)
    }

    pub(crate) fn shares_native_type(self, other: Self) -> bool {
        self == other || (self.is_container() && other.is_container())
    }
}

#[derive(Clone, Copy, PartialEq, plico::Defaults)]
pub(crate) struct Style {
    pub width: Length,
    pub height: Length,
    pub padding_x: f32,
    pub padding_y: f32,
    pub gap: f32,
    pub radius: f32,
    pub border_width: f32,
    #[initial(Color::Border)]
    pub border_color: Color,
    #[initial(Color::Foreground)]
    pub foreground: Color,
    #[initial(16)]
    pub font_size: u16,
    pub background: Option<Color>,
    #[initial(1.)]
    pub opacity: f32,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
    pub disabled: bool,
    pub scroll_x: bool,
    pub scroll_y: bool,
}
