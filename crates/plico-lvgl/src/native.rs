//! Native LVGL objects shared by the retained tree adapter.
use crate::ffi::{self, Obj, color, pct, with_cstr};
use crate::projection::{self, NativeClass};
use lightvgl_sys as sys;
use plico::{Kind, Style, Theme};
use snafu::Snafu;

#[path = "style_diff.rs"]
pub(crate) mod style_diff;
#[path = "svg.rs"]
mod svg;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("LVGL display must be initialized before attaching Plico"))]
    NoScreen,
    #[snafu(display("LVGL widget creation returned NULL"))]
    Widget,
    #[snafu(display("LVGL text cannot contain an embedded NUL"))]
    TextNul,
    #[snafu(display("LVGL SVG raster allocation or size is invalid"))]
    SvgRaster,
    #[snafu(display("LVGL does not implement node kind {kind:?}"))]
    UnsupportedKind { kind: Kind },
    #[snafu(display("LVGL cannot project retained widget {node}"))]
    UnsupportedTreeWidget { node: u64 },
}
#[derive(Debug, Default, Clone, Copy)]
pub struct Stats {
    /// Retained nodes scanned, including the root.
    pub visited_nodes: usize,
    /// Nodes processed in the native update pass, including resources that must be checked.
    pub applied_nodes: usize,
    pub created: usize,
    pub removed: usize,
    pub reused: usize,
    pub style_updates: usize,
    pub text_updates: usize,
    /// Incremental native property setter calls (excludes initial binding).
    pub property_writes: usize,
    /// Complete native style resets, needed only at first binding.
    pub style_resets: usize,
    /// SVGs rasterized this sync; unchanged icons retain their pixels.
    pub svg_rasterizations: usize,
}

/// A mounted LVGL object; `label` holds a composite button's child label.
pub(super) struct Widget {
    obj: *mut Obj,
    /// Child label of a composite button. For a pure Text widget, `obj`
    /// itself is the label and `owns_text` is set instead.
    pub(super) label: *mut Obj,
    owns_text: bool,
    svg: Option<svg::Raster>,
    is_svg: bool,
    icon: Option<(*mut Obj, svg::Raster)>,
}
// The adapter is single-threaded; every handle outlives its Mounted entry.
impl Widget {
    pub(super) fn object(&self) -> *mut Obj {
        self.obj
    }

    pub(super) fn has_icon(&self) -> bool {
        self.icon.is_some()
    }

    pub(super) fn svg_cache_bytes(&self) -> usize {
        self.svg.as_ref().map_or(0, svg::Raster::bytes)
            + self.icon.as_ref().map_or(0, |(_, raster)| raster.bytes())
    }

    pub(super) fn sync_icon(
        &mut self,
        icon: Option<(&str, f32)>,
        foreground: plico::Color,
        theme: Theme,
    ) -> Result<usize, Error> {
        let Some((markup, size)) = icon else {
            if let Some((object, _raster)) = self.icon.take() {
                unsafe { sys::lv_obj_delete(object) };
            }
            return Ok(0);
        };
        let style = Style {
            width: Some(size),
            height: Some(size),
            foreground,
            ..Style::default()
        };
        if self
            .icon
            .as_ref()
            .is_some_and(|(_, raster)| raster.matches(markup, &style, theme))
        {
            return Ok(0);
        }
        let raster = svg::Raster::new(markup, &style, theme)?;
        let object = if let Some((object, _)) = &self.icon {
            *object
        } else {
            let object = unsafe { sys::lv_image_create(self.obj) };
            snafu::ensure!(!object.is_null(), WidgetSnafu);
            unsafe {
                sys::lv_obj_remove_flag(object, sys::lv_obj_flag_t_LV_OBJ_FLAG_CLICKABLE);
                sys::lv_obj_move_to_index(object, 0);
            }
            object
        };
        unsafe { sys::lv_image_set_src(object, raster.image() as *const _) };
        self.icon = Some((object, raster));
        Ok(1)
    }
}

pub(super) fn create_widget(kind: Kind, parent: *mut Obj) -> Result<Widget, Error> {
    let native_class = projection::class(kind).ok_or(Error::UnsupportedKind { kind })?;
    let (obj, label, owns_text) = match native_class {
        NativeClass::Image => (
            unsafe { sys::lv_image_create(parent) },
            std::ptr::null_mut(),
            false,
        ),
        NativeClass::Editor => {
            let obj = unsafe { sys::lv_textarea_create(parent) };
            if !obj.is_null() {
                unsafe { sys::lv_textarea_set_one_line(obj, true) };
            }
            (obj, std::ptr::null_mut(), false)
        }
        NativeClass::Label => (
            unsafe { sys::lv_label_create(parent) },
            std::ptr::null_mut(),
            true,
        ),
        NativeClass::LabeledButton => {
            let button = unsafe { sys::lv_button_create(parent) };
            snafu::ensure!(!button.is_null(), WidgetSnafu);
            let label = unsafe { sys::lv_label_create(button) };
            if label.is_null() {
                unsafe { sys::lv_obj_delete(button) };
                return Err(Error::Widget);
            }
            unsafe { sys::lv_obj_center(label) };
            (button, label, false)
        }
        NativeClass::Button => (
            unsafe { sys::lv_button_create(parent) },
            std::ptr::null_mut(),
            false,
        ),
        NativeClass::Container => (
            unsafe { sys::lv_obj_create(parent) },
            std::ptr::null_mut(),
            false,
        ),
    };
    snafu::ensure!(!obj.is_null(), WidgetSnafu);
    Ok(Widget {
        obj,
        label,
        owns_text,
        is_svg: kind == Kind::Svg,
        svg: None,
        icon: None,
    })
}

pub(super) fn sync_svg(
    widget: &mut Widget,
    markup: &str,
    style: &Style,
    theme: Theme,
) -> Result<usize, Error> {
    if !widget.is_svg
        || widget
            .svg
            .as_ref()
            .is_some_and(|r| r.matches(markup, style, theme))
    {
        return Ok(0);
    }
    let raster = svg::Raster::new(markup, style, theme)?;
    unsafe { sys::lv_image_set_src(widget.obj, raster.image() as *const _) };
    widget.svg = Some(raster);
    Ok(1)
}

pub(super) fn delete_widget(obj: *mut Obj) {
    unsafe {
        // LVGL stores this pointer; unlink it before freeing it.
        let style = style_of(obj);
        if !style.is_null() {
            sys::lv_obj_remove_style(obj, style, 0);
            sys::lv_obj_set_user_data(obj, std::ptr::null_mut());
            sys::lv_style_reset(style);
            drop(Box::from_raw(style));
        }
        sys::lv_obj_delete(obj);
    }
}

/// The per-object heap style, or null before the first bind.
fn style_of(obj: *mut Obj) -> *mut sys::lv_style_t {
    unsafe { sys::lv_obj_get_user_data(obj) as *mut sys::lv_style_t }
}
/// The label API applies only to text-bearing widgets.
pub(super) fn text_target(widget: &Widget) -> Option<*mut Obj> {
    if !widget.label.is_null() {
        Some(widget.label)
    } else if widget.owns_text {
        Some(widget.obj)
    } else {
        None
    }
}
pub(super) fn set_text(target: Option<*mut Obj>, text: &str) {
    debug_assert!(!text.contains('\0'));
    // Containers ignore text: calling the label API on them corrupts their
    // user data through translation-tag cleanup.
    let Some(target) = target else {
        return;
    };
    with_cstr(text, |p| unsafe { sys::lv_label_set_text(target, p) });
}

fn apply_scroll(obj: *mut Obj, horizontal: bool, vertical: bool) {
    unsafe {
        if horizontal || vertical {
            sys::lv_obj_add_flag(
                obj,
                sys::lv_obj_flag_t_LV_OBJ_FLAG_SCROLLABLE
                    | sys::lv_obj_flag_t_LV_OBJ_FLAG_CLICKABLE,
            );
            let direction = match (horizontal, vertical) {
                (true, true) => sys::lv_dir_t_LV_DIR_ALL,
                (true, false) => sys::lv_dir_t_LV_DIR_HOR,
                _ => sys::lv_dir_t_LV_DIR_VER,
            };
            sys::lv_obj_set_scroll_dir(obj, direction as _);
            sys::lv_obj_set_scrollbar_mode(obj, sys::lv_scrollbar_mode_t_LV_SCROLLBAR_MODE_AUTO);
        } else {
            // Generic layout boxes must not steal presses from their enclosing
            // button. Scroll containers remain clickable to start gestures on
            // empty space; buttons and editors retain their native click flags.
            let mut flags = sys::lv_obj_flag_t_LV_OBJ_FLAG_SCROLLABLE;
            if sys::lv_obj_check_type(obj, &sys::lv_obj_class) {
                flags |= sys::lv_obj_flag_t_LV_OBJ_FLAG_CLICKABLE;
            }
            sys::lv_obj_remove_flag(obj, flags);
            sys::lv_obj_scroll_to(obj, 0, 0, false);
        }
    }
}

pub(super) fn flex_flow(kind: Kind, reverse: bool) -> sys::lv_flex_flow_t {
    match (
        matches!(kind, Kind::Row | Kind::Button | Kind::ButtonBase),
        reverse,
    ) {
        (true, false) => sys::lv_flex_flow_t_LV_FLEX_FLOW_ROW,
        (true, true) => sys::lv_flex_flow_t_LV_FLEX_FLOW_ROW_REVERSE,
        (false, false) => sys::lv_flex_flow_t_LV_FLEX_FLOW_COLUMN,
        (false, true) => sys::lv_flex_flow_t_LV_FLEX_FLOW_COLUMN_REVERSE,
    }
}

pub(super) fn apply_style(obj: *mut Obj, kind: Kind, s: Style, theme: Theme, reverse: bool) {
    let container_like = projection::uses_flex(kind);
    unsafe {
        sys::lv_obj_remove_style_all(obj);
        // LVGL links the style by pointer, not copy: it must outlive the
        // object. One leaked box per mounted widget; rebinding replaces the
        // properties in place through the same leaked allocation.
        if style_of(obj).is_null() {
            let style = Box::into_raw(Box::new(std::mem::zeroed::<sys::lv_style_t>()));
            sys::lv_obj_set_user_data(obj, style as *mut std::ffi::c_void);
            sys::lv_style_init(style);
        }
        let style = style_of(obj);
        let width = s
            .width
            .map(|v| v as i32)
            .or_else(|| s.width_percent.map(|v| pct(v as i32)))
            .unwrap_or(if kind == Kind::Root {
                pct(100)
            } else {
                ffi::SIZE_CONTENT
            });
        let height = s
            .height
            .map(|v| v as i32)
            .or_else(|| s.height_percent.map(|v| pct(v as i32)))
            .unwrap_or(if kind == Kind::Root {
                pct(100)
            } else {
                ffi::SIZE_CONTENT
            });
        sys::lv_style_set_width(style, width);
        sys::lv_style_set_height(style, height);
        let pad_y = s.vertical_padding() as i32;
        sys::lv_style_set_pad_top(style, pad_y);
        sys::lv_style_set_pad_bottom(style, pad_y);
        sys::lv_style_set_pad_left(style, s.horizontal_padding() as i32);
        sys::lv_style_set_pad_right(style, s.horizontal_padding() as i32);
        sys::lv_style_set_pad_row(style, s.gap as i32);
        sys::lv_style_set_pad_column(style, s.gap as i32);
        sys::lv_style_set_radius(style, s.radius as i32);
        sys::lv_style_set_border_width(style, s.border_width as i32);
        sys::lv_style_set_border_color(style, color(theme.resolve(s.border_color)));
        sys::lv_style_set_text_color(style, color(theme.resolve(s.foreground)));
        let font = if s.font_size >= 24 {
            &sys::lv_font_montserrat_24
        } else {
            &sys::lv_font_montserrat_16
        };
        sys::lv_style_set_text_font(style, font as *const sys::lv_font_t);
        if let Some(bg) = s.background {
            sys::lv_style_set_bg_color(style, color(theme.resolve(bg)));
            sys::lv_style_set_bg_opa(style, style_diff::opacity(s.background_alpha));
        } else {
            sys::lv_style_set_bg_opa(style, 0);
        }
        sys::lv_style_set_opa(style, style_diff::opacity(s.opacity));
        sys::lv_style_set_translate_x(style, s.translate[0].round() as i32);
        sys::lv_style_set_translate_y(style, s.translate[1].round() as i32);
        if container_like {
            sys::lv_style_set_layout(style, sys::lv_layout_t_LV_LAYOUT_FLEX as u16);
        }
        // add_style copies the style's property storage into the object's own
        // style list; the stack struct is not retained.
        sys::lv_obj_add_style(obj, style, 0);
        if container_like {
            sys::lv_obj_set_flex_flow(obj, flex_flow(kind, reverse));
            let main = match s.justify.unwrap_or(plico::Justify::Start) {
                plico::Justify::Center => sys::lv_flex_align_t_LV_FLEX_ALIGN_CENTER,
                plico::Justify::End => sys::lv_flex_align_t_LV_FLEX_ALIGN_END,
                plico::Justify::SpaceBetween => sys::lv_flex_align_t_LV_FLEX_ALIGN_SPACE_BETWEEN,
                plico::Justify::SpaceAround => sys::lv_flex_align_t_LV_FLEX_ALIGN_SPACE_AROUND,
                plico::Justify::SpaceEvenly => sys::lv_flex_align_t_LV_FLEX_ALIGN_SPACE_EVENLY,
                plico::Justify::Start | plico::Justify::Stretch => {
                    sys::lv_flex_align_t_LV_FLEX_ALIGN_START
                }
            };
            // LVGL has no flex baseline/stretch alignment; retain its start fallback.
            let cross = match s.align.unwrap_or(plico::Align::Start) {
                plico::Align::Center => sys::lv_flex_align_t_LV_FLEX_ALIGN_CENTER,
                plico::Align::End => sys::lv_flex_align_t_LV_FLEX_ALIGN_END,
                plico::Align::Start | plico::Align::Stretch | plico::Align::Baseline => {
                    sys::lv_flex_align_t_LV_FLEX_ALIGN_START
                }
            };
            // LVGL aligns each flex track separately from the items inside it.
            sys::lv_obj_set_flex_align(obj, main, cross, cross);
        }
        if s.disabled {
            sys::lv_obj_add_state(obj, sys::lv_state_t_LV_STATE_DISABLED);
        } else {
            sys::lv_obj_remove_state(obj, sys::lv_state_t_LV_STATE_DISABLED);
        }
        apply_scroll(obj, s.scroll_x, s.scroll_y);
    }
}
