//! Opt-in compact controls based on shadcn/ui b37b8de86,
//! apps/v4/registry/styles/style-nova.css (MIT, see LICENSE-shadcn.md).
//! Nova defines geometry independently of color. This preset uses neutral
//! surfaces and primary actions. Override Theme colors for brand accents.
use crate::{ControlSize, TypeStyle};
use plico::Theme;
use plico_tree::{
    prelude::*,
    widgets::{Button, Flex, TextInput},
};
use std::borrow::Cow;

mod toast;
pub use toast::toast_region;

pub const CONTROL: f32 = 32.;
pub const COMPACT: f32 = 24.;
pub const ICON_SIZE: f32 = 16.;
pub const RADIUS: f32 = 8.;
pub const CARD_RADIUS: f32 = 12.;
pub const INSET: f32 = 16.;

pub fn theme(dark: bool) -> Theme {
    let base = crate::desktop_theme(dark);
    let mut theme = if dark {
        Theme {
            foreground: 0xfafafa,
            muted: 0xa3a3a3,
            surface: 0x0a0a0a,
            panel: 0x171717,
            control: 0x202020,
            control_hover: 0x292929,
            control_pressed: 0x383838,
            border: 0x353535,
            selection: 0x303030,
            accent: 0xe5e5e5,
            on_accent: 0x171717,
            accent_hover: 0xbdbdbd,
            accent_pressed: 0xa3a3a3,
            focus: 0x737373,
            ..base
        }
    } else {
        Theme {
            foreground: 0x0a0a0a,
            muted: 0x737373,
            surface: 0xfafafa,
            panel: 0xffffff,
            control: 0xf5f5f5,
            control_hover: 0xededed,
            control_pressed: 0xe0e0e0,
            border: 0xe5e5e5,
            selection: 0xeaeaea,
            accent: 0x171717,
            on_accent: 0xfafafa,
            accent_hover: 0x454545,
            accent_pressed: 0x303030,
            focus: 0xa3a3a3,
            ..base
        }
    };
    let m = &mut theme.metrics;
    m.desktop_chrome = false;
    m.radius = RADIUS as u16;
    m.control_height = CONTROL as u16;
    m.font_size = 14;
    m.label_size = 12;
    m.title_size = 20;
    m.interaction_ms = 150;
    m.field_focus_ms = 150;
    m.overlay_start_scale = 0.95;
    m.popup_slide = 8.;
    m.focus_ring_width = 3.;
    m.focus_ring_offset = 0.;
    theme
}

/// Standard outline button. Use the native .primary() and .ghost() variants.
pub fn button<'a>(label: impl Into<Cow<'a, str>>) -> Button<'a> {
    plico_tree::widgets::button(label)
        .press_feedback()
        .height(CONTROL)
        .padding_y(0.)
        .padding_x(10.)
        .radius(RADIUS)
        .gap(6.)
        .font_size(14.)
        .weight(500)
        .icon_size(ICON_SIZE)
}

pub fn field(input: TextInput<'_>) -> TextInput<'_> {
    input
        .height(CONTROL)
        .font_size(14.)
        .radius(RADIUS)
        .padding_x(10.)
        .padding_y(0.)
        .background(Color::Panel)
}

pub fn toolbar_button<'a>(ui: &Ui, label: impl Into<Cow<'a, str>>) -> Button<'a> {
    let size = ControlSize::Large;
    crate::action_style(ui, crate::toolbar_button(label, size), size)
        .press_feedback()
        .height(CONTROL)
        .min_height(CONTROL)
        .max_height(CONTROL)
        .radius(RADIUS)
        .gap(6.)
}

pub fn icon_button<'a>(label: impl Into<Cow<'a, str>>) -> Button<'a> {
    crate::icon_button(label, ControlSize::Large)
        .press_feedback()
        .size(CONTROL, CONTROL)
        .min_height(CONTROL)
        .max_height(CONTROL)
        .min_width(CONTROL)
        .max_width(CONTROL)
        .radius(RADIUS)
}

pub fn sidebar_item<'a>(
    label: impl Into<Cow<'a, str>>,
    state: crate::SelectionState,
    depth: usize,
) -> Button<'a> {
    crate::sidebar_item(label, state, depth)
        .height(CONTROL)
        .min_height(CONTROL)
        .max_height(CONTROL)
        .font_size(14.)
        .weight(if state != crate::SelectionState::Idle {
            500
        } else {
            400
        })
        .focus_ring_offset(-3.)
}

pub fn card() -> Flex {
    crate::group().radius(CARD_RADIUS).padding(INSET).gap(INSET)
}
#[derive(Clone, Copy)]
pub enum TextRole {
    Caption,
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
        let (size, line_height, weight) = match self {
            Self::Caption | Self::Subheadline | Self::Callout => (12., 16., 400),
            Self::Section => (12., 16., 600),
            Self::Body => (14., 20., 400),
            Self::Label => (14., 20., 500),
            Self::Headline => (14., 20., 600),
            Self::Title3 => (16., 24., 400),
            Self::Title2 => (18., 26., 400),
            Self::Title1 => (20., 28., 400),
            Self::LargeTitle => (24., 30., 400),
        };
        TypeStyle {
            size,
            line_height,
            weight,
        }
    }

    pub const fn emphasized(self) -> TypeStyle {
        TypeStyle {
            weight: if matches!(self, Self::Title1 | Self::LargeTitle) {
                700
            } else {
                600
            },
            ..self.style()
        }
    }

    pub fn text<'a>(self, value: impl Into<Cow<'a, str>>) -> plico_tree::widgets::Text<'a> {
        self.style().text(value)
    }
}

/// The native modal owns focus trapping, clipping and reduced motion.
pub fn dialog<'a>(title: impl Into<Cow<'a, str>>, open: bool) -> plico_tree::widgets::Modal<'a> {
    modal(title, open)
        .radius(CARD_RADIUS)
        .padding(INSET)
        .gap(INSET)
        .backdrop_alpha(26)
        .tween(std::time::Duration::from_millis(100), Easing::EaseOut)
}

/// Use inside switch_base for a custom label, or use switch for a simple row.
pub fn switch_track(checked: bool) -> impl Component<Response = ()> {
    component_view(move |ui| draw_track(ui, checked))
}

#[rustfmt::skip]
#[component]
fn draw_track(ui: &mut Ui, checked: bool) {
    use plico_tree::widgets::SwitchMotion;
    let motion = SwitchMotion::sample(ui, checked, false,
        plico::Animation::tween(std::time::Duration::from_millis(150), Easing::EaseOut));
    let (width, height) = (32., 18.4);
    let diameter = height - 4.;
    let x = motion.center_x(width, height) - diameter * 0.5;
    let background = ui.theme().blend(Color::Border, Color::Accent, motion.position);
    let thumb = ui.theme().blend(Color::Panel, Color::OnAccent, motion.position);
    row().size(width, height).shrink(0.).radius(height / 2.).align(Align::Center).background(background).show(ui, |ui| {
        column().size(diameter, diameter).radius(diameter / 2.).translate(x, 0.).background(thumb).show(ui, |_| {});
    });
}

pub fn switch<'a>(label: &'a str, checked: &'a mut bool) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let clicked = switch_base(label, *checked)
            .align(Align::Center)
            .gap(8.)
            .min_height(CONTROL)
            .radius(6.)
            .show_children(ui, |ui| {
                switch_track(*checked).show(ui);
                TextRole::Label.text(label).semantic_hidden().show(ui);
            })
            .clicked();
        if clicked {
            *checked = !*checked;
            ui.request_rebuild();
        }
        clicked
    })
}
