//! Compare resolved native values, including explicit defaults. Local setters
//! override the initial owned style without detaching it or invalidating every
//! property. Unchanged pixel-quantized values produce no native calls.
use crate::ffi::{self, Obj, color, pct};
use crate::projection::{Kind, Style};
use lightvgl_sys as sys;
use plico::{Align, Justify, Length, Theme};

#[derive(Clone, Copy)]
struct Values {
    width: i32,
    height: i32,
    pad_x: i32,
    pad_y: i32,
    gap: i32,
    radius: i32,
    border_width: i32,
    border_color: u32,
    text_color: u32,
    font24: bool,
    bg: u32,
    bg_opa: u8,
    opa: u8,
    layout: u16,
    flow: u32,
    main: u32,
    cross: u32,
    disabled: bool,
}
impl Values {
    fn new(kind: Kind, style: Style, theme: Theme, reverse: bool) -> Self {
        Self {
            width: dimension(kind, style.width),
            height: dimension(kind, style.height),
            pad_x: style.padding_x as i32,
            pad_y: style.padding_y as i32,
            gap: style.gap as i32,
            radius: style.radius as i32,
            border_width: style.border_width as i32,
            border_color: theme.resolve(style.border_color),
            text_color: theme.resolve(style.foreground),
            font24: style.font_size >= 24,
            bg: style.background.map(|c| theme.resolve(c)).unwrap_or(0),
            bg_opa: if style.background.is_some() { 255 } else { 0 },
            opa: opacity(style.opacity),
            layout: if kind.uses_flex() {
                sys::lv_layout_t_LV_LAYOUT_FLEX as u16
            } else {
                0
            },
            flow: super::flex_flow(kind, reverse),
            main: match style.justify.unwrap_or(Justify::Start) {
                Justify::Center => sys::lv_flex_align_t_LV_FLEX_ALIGN_CENTER,
                Justify::End => sys::lv_flex_align_t_LV_FLEX_ALIGN_END,
                Justify::SpaceBetween => sys::lv_flex_align_t_LV_FLEX_ALIGN_SPACE_BETWEEN,
                Justify::SpaceAround => sys::lv_flex_align_t_LV_FLEX_ALIGN_SPACE_AROUND,
                Justify::SpaceEvenly => sys::lv_flex_align_t_LV_FLEX_ALIGN_SPACE_EVENLY,
                _ => sys::lv_flex_align_t_LV_FLEX_ALIGN_START,
            },
            cross: match style.align.unwrap_or(Align::Start) {
                Align::Center => sys::lv_flex_align_t_LV_FLEX_ALIGN_CENTER,
                Align::End => sys::lv_flex_align_t_LV_FLEX_ALIGN_END,
                _ => sys::lv_flex_align_t_LV_FLEX_ALIGN_START,
            },
            disabled: style.disabled,
        }
    }
}
pub(super) fn dimension(kind: Kind, length: Length) -> i32 {
    match length {
        Length::Px(value) => value as i32,
        Length::Percent(value) => pct(value as i32),
        Length::Auto if kind == Kind::Root => pct(100),
        Length::Auto => ffi::SIZE_CONTENT,
    }
}

/// A fixed-height single-line editor centers its line box. Using the actual
/// native font metrics also keeps the placeholder and cursor on the same line.
/// Content-sized editors retain their requested padding.
pub(crate) fn editor_padding(style: Style, multiline: bool) -> i32 {
    if !multiline && let Length::Px(height) = style.height {
        let line_height = unsafe {
            if style.font_size >= 24 {
                sys::lv_font_montserrat_24.line_height
            } else {
                sys::lv_font_montserrat_16.line_height
            }
        };
        return ((height as i32 - 2 * style.border_width as i32 - line_height) / 2).max(0);
    }
    style.padding_y as i32
}

pub(super) fn opacity(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

pub(crate) fn apply(
    obj: *mut Obj,
    before: (Kind, Style, Theme, bool),
    after: (Kind, Style, Theme, bool),
) -> usize {
    let old = Values::new(before.0, before.1, before.2, before.3);
    let new = Values::new(after.0, after.1, after.2, after.3);
    let mut writes = 0;
    if (before.1.scroll_x, before.1.scroll_y) != (after.1.scroll_x, after.1.scroll_y) {
        super::apply_scroll(obj, after.1.scroll_x, after.1.scroll_y);
        writes += if after.1.scroll_x || after.1.scroll_y {
            3
        } else {
            2
        };
    }
    unsafe {
        macro_rules! set {
            ($field:ident, $count:expr, $body:expr) => {
                if old.$field != new.$field {
                    $body;
                    writes += $count;
                }
            };
        }
        set!(width, 1, sys::lv_obj_set_width(obj, new.width));
        set!(height, 1, sys::lv_obj_set_height(obj, new.height));
        set!(pad_x, 2, {
            sys::lv_obj_set_style_pad_left(obj, new.pad_x, 0);
            sys::lv_obj_set_style_pad_right(obj, new.pad_x, 0);
        });
        if after.0 != Kind::TextInput {
            set!(pad_y, 2, {
                sys::lv_obj_set_style_pad_top(obj, new.pad_y, 0);
                sys::lv_obj_set_style_pad_bottom(obj, new.pad_y, 0);
            });
        }
        set!(gap, 2, {
            sys::lv_obj_set_style_pad_row(obj, new.gap, 0);
            sys::lv_obj_set_style_pad_column(obj, new.gap, 0);
        });
        set!(radius, 1, sys::lv_obj_set_style_radius(obj, new.radius, 0));
        set!(
            border_width,
            1,
            sys::lv_obj_set_style_border_width(obj, new.border_width, 0)
        );
        set!(
            border_color,
            1,
            sys::lv_obj_set_style_border_color(obj, color(new.border_color), 0)
        );
        set!(
            text_color,
            1,
            sys::lv_obj_set_style_text_color(obj, color(new.text_color), 0)
        );
        set!(
            font24,
            1,
            sys::lv_obj_set_style_text_font(
                obj,
                if new.font24 {
                    &sys::lv_font_montserrat_24
                } else {
                    &sys::lv_font_montserrat_16
                },
                0
            )
        );
        set!(bg, 1, sys::lv_obj_set_style_bg_color(obj, color(new.bg), 0));
        set!(bg_opa, 1, sys::lv_obj_set_style_bg_opa(obj, new.bg_opa, 0));
        set!(opa, 1, sys::lv_obj_set_style_opa(obj, new.opa, 0));
        set!(layout, 1, sys::lv_obj_set_style_layout(obj, new.layout, 0));
        set!(
            flow,
            1,
            sys::lv_obj_set_style_flex_flow(obj, new.flow as _, 0)
        );
        set!(
            main,
            1,
            sys::lv_obj_set_style_flex_main_place(obj, new.main as _, 0)
        );
        set!(cross, 2, {
            sys::lv_obj_set_style_flex_cross_place(obj, new.cross as _, 0);
            sys::lv_obj_set_style_flex_track_place(obj, new.cross as _, 0);
        });
        set!(disabled, 1, {
            if new.disabled {
                sys::lv_obj_add_state(obj, sys::lv_state_t_LV_STATE_DISABLED);
            } else {
                sys::lv_obj_remove_state(obj, sys::lv_state_t_LV_STATE_DISABLED);
            }
        });
    }
    writes
}
