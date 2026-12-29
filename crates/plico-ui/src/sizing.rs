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
    // Height, icon size and type size use one platform scale.
    const fn metrics(self) -> (f32, f32, f32) {
        match self {
            Self::Mini => (16., 10., 10.),
            Self::Small => (20., 12., 11.),
            Self::Regular => (24., 14., 13.),
            Self::Large => (28., 16., 13.),
            Self::ExtraLarge => (36., 18., 15.),
        }
    }

    plico::field_getters! {
        const (self);
        height: f32 => self.metrics().0,
        icon: f32 => self.metrics().1,
        font: f32 => self.metrics().2,
        radius: f32 => self.height() * 0.25,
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
