use plico_tree::{
    prelude::*,
    widgets::{Button, TextInput},
};
use std::borrow::Cow;

/// Content control sizes from the macOS 27 UI Kit. Never derive hit target
/// size or virtual row pitch from these visual heights.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ControlSize {
    Mini,
    Small,
    #[default]
    Regular,
    Large,
    ExtraLarge,
}

impl ControlSize {
    pub const fn height(self) -> f32 {
        match self {
            Self::Mini => 16.,
            Self::Small => 20.,
            Self::Regular => 24.,
            Self::Large => 28.,
            Self::ExtraLarge => 36.,
        }
    }

    pub const fn icon(self) -> f32 {
        match self {
            Self::Mini => 10.,
            Self::Small => 12.,
            Self::Regular => 14.,
            Self::Large => 16.,
            Self::ExtraLarge => 18.,
        }
    }

    pub const fn font(self) -> f32 {
        match self {
            Self::Mini => 10.,
            Self::Small => 11.,
            Self::Regular | Self::Large => 13.,
            Self::ExtraLarge => 15.,
        }
    }

    pub const fn radius(self) -> f32 {
        match self {
            Self::Mini => 4.,
            Self::Small => 5.,
            Self::Regular => 6.,
            Self::Large => 7.,
            Self::ExtraLarge => 9.,
        }
    }

    pub fn button<'a>(self, label: impl Into<Cow<'a, str>>) -> Button<'a> {
        button(label)
            .font_size(self.font())
            .icon_size(self.icon())
            .height(self.height())
            .padding_x(self.radius() * 2.)
            .padding_y(0.)
            .radius(self.radius())
    }

    /// Keep vertical room for the native caret and marked text. The input
    /// renderer centers the line inside this frame.
    pub fn field<'a>(self, input: TextInput<'a>) -> TextInput<'a> {
        input
            .height(self.height())
            .font_size(self.font())
            .radius(self.radius())
            .padding_x(self.radius())
            .padding_y(0.)
            .background(Color::Panel)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SidebarSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl SidebarSize {
    pub const fn row_height(self) -> f32 {
        match self {
            Self::Small => 24.,
            Self::Medium => 32.,
            Self::Large => 40.,
        }
    }
    pub const fn header_height(self) -> f32 {
        match self {
            Self::Small | Self::Medium => 18.,
            Self::Large => 20.,
        }
    }
    pub const fn icon(self) -> f32 {
        match self {
            Self::Small => 14.,
            Self::Medium => 16.,
            Self::Large => 20.,
        }
    }
}
