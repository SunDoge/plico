use plico_tree::widgets::{Text, text};
use std::borrow::Cow;

/// Logical line boxes, independent of display scale. Leave tracking and
/// fallback fonts to the platform, especially for mixed Latin and CJK text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leading {
    Tight,
    #[default]
    Standard,
    Loose,
}

impl TypeStyle {
    pub fn text<'a>(self, content: impl Into<Cow<'a, str>>) -> Text<'a> {
        text(content)
            .font_size(self.size)
            .line_height(self.line_height)
            .weight(self.weight)
    }
}

/// macOS text styles plus Label (emphasized body) and Section (emphasized callout).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    Caption2,
    Caption,
    Footnote,
    Subheadline,
    Callout,
    Section,
    Body,
    Label,
    Headline,
    Title3,
    Title2,
    Title1,
    LargeTitle,
}

impl TextRole {
    pub const fn style(self) -> TypeStyle {
        self.leading(Leading::Standard)
    }

    pub const fn leading(self, leading: Leading) -> TypeStyle {
        let (size, line_height, weight) = match self {
            Self::Caption | Self::Footnote => (10., 13., 400),
            Self::Caption2 => (10., 13., 500),
            Self::Subheadline => (11., 14., 400),
            Self::Callout => (12., 15., 400),
            Self::Section => (12., 15., 600),
            Self::Body => (13., 16., 400),
            Self::Label => (13., 16., 600),
            Self::Headline => (13., 16., 700),
            Self::Title3 => (15., 20., 400),
            Self::Title2 => (17., 22., 400),
            Self::Title1 => (22., 26., 400),
            Self::LargeTitle => (26., 32., 400),
        };
        let adjustment = match leading {
            Leading::Tight => -2.,
            Leading::Standard => 0.,
            Leading::Loose => 2.,
        };
        TypeStyle {
            size,
            line_height: line_height + adjustment,
            weight,
        }
    }

    pub const fn emphasized(self) -> TypeStyle {
        let weight = match self {
            Self::LargeTitle | Self::Title1 | Self::Title2 => 700,
            Self::Headline => 800,
            Self::Caption => 500,
            _ => 600,
        };
        TypeStyle {
            weight,
            ..self.style()
        }
    }

    pub fn text<'a>(self, content: impl Into<Cow<'a, str>>) -> Text<'a> {
        self.style().text(content)
    }
}
