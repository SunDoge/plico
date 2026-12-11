//! Direct LVGL mounting from the owned-builder tree. LVGL performs layout
//! and painting, and retains its objects between declarations.
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
};

use lightvgl_sys as sys;
use plico::{Color, Kind, Length, Style, StyleProperties, Theme};
use plico_tree::{
    BoxStyle, FlexDirection, NodeId, Tree,
    widgets::{
        ButtonVariant, ButtonWidget, FlexWidget, ScrollAxis, ScrollWidget, SvgWidget,
        TextInputWidget, TextWidget,
    },
};

use crate::{
    Driver, Error, Stats,
    ffi::{Obj, pct, with_cstr},
    native::{
        Widget, apply_style, create_widget, delete_widget, set_text, style_diff, sync_svg,
        text_target,
    },
    projection::class,
    text_field::NativeTextField,
};

type Queue = RefCell<Vec<(NodeId, sys::lv_event_code_t)>>;
thread_local! {
    static ROUTES: RefCell<HashMap<usize, (NodeId, Weak<Queue>)>> = RefCell::new(HashMap::new());
}

unsafe extern "C" fn queue_event(event: *mut sys::lv_event_t) {
    let target = unsafe { sys::lv_event_get_current_target(event) } as usize;
    let code = unsafe { sys::lv_event_get_code(event) };
    if !matches!(
        code,
        sys::lv_event_code_t_LV_EVENT_CLICKED
            | sys::lv_event_code_t_LV_EVENT_VALUE_CHANGED
            | sys::lv_event_code_t_LV_EVENT_FOCUSED
            | sys::lv_event_code_t_LV_EVENT_READY
            | sys::lv_event_code_t_LV_EVENT_CANCEL
            | sys::lv_event_code_t_LV_EVENT_DEFOCUSED
    ) {
        return;
    }
    ROUTES.with(|routes| {
        if let Some((id, queue)) = routes.borrow().get(&target)
            && let Some(queue) = queue.upgrade()
        {
            queue.borrow_mut().push((*id, code));
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Entry {
    id: NodeId,
    parent: Option<NodeId>,
    index: usize,
    depth: usize,
    kind: Kind,
}

struct Mounted {
    widget: Widget,
    kind: Kind,
    depth: usize,
    theme: Theme,
    style: Style,
    reverse: bool,
    text: String,
    editor_options: Option<(bool, bool)>,
    editor_padding: Option<i32>,
}

pub struct TreeAdapter {
    screen: *mut Obj,
    nodes: HashMap<NodeId, Mounted>,
    events: Rc<Queue>,
    order: Vec<Entry>,
    next_order: Vec<Entry>,
    updates: Vec<usize>,
    stats: Stats,
    keyboard: *mut Obj,
    editing: Option<NodeId>,
    requested_focus: Option<NodeId>,
    layout_pending: bool,
}

impl TreeAdapter {
    pub fn new(_driver: &Driver) -> Result<Self, Error> {
        let screen = unsafe { sys::lv_screen_active() };
        if screen.is_null() {
            return Err(Error::NoScreen);
        }
        Ok(Self {
            screen,
            nodes: HashMap::new(),
            events: Rc::default(),
            order: Vec::new(),
            next_order: Vec::new(),
            updates: Vec::new(),
            stats: Stats::default(),
            keyboard: std::ptr::null_mut(),
            editing: None,
            requested_focus: None,
            layout_pending: false,
        })
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    pub fn svg_cache_bytes(&self) -> usize {
        self.nodes
            .values()
            .map(|node| node.widget.svg_cache_bytes())
            .sum()
    }

    /// Project one declaration and make geometry available immediately.
    pub fn sync(&mut self, tree: &Tree) -> Result<(), Error> {
        self.sync_deferred(tree)?;
        if std::mem::take(&mut self.layout_pending) {
            unsafe { sys::lv_obj_update_layout(self.nodes[&tree.root()].widget.object()) };
        }
        Ok(())
    }

    /// Project one declaration and let LVGL lay it out on its next refresh.
    /// Use `sync` before reading geometry if the display has yet to refresh.
    /// Validate all nodes before making native edits.
    pub fn sync_deferred(&mut self, tree: &Tree) -> Result<(), Error> {
        self.next_order.clear();
        self.updates.clear();
        let root = tree.root();
        let theme = *tree.theme();
        self.collect(
            tree,
            Entry {
                id: root,
                parent: None,
                index: 0,
                depth: 0,
                kind: Kind::Root,
            },
            theme,
        )?;
        self.stats = Stats {
            visited_nodes: self.next_order.len(),
            ..Stats::default()
        };
        let structural = self.order != self.next_order || self.nodes.len() != self.next_order.len();
        if structural {
            self.updates.clear();
            self.updates.extend(0..self.next_order.len());
            let mut remount = HashSet::new();
            let mut current = HashSet::new();
            for entry in &self.next_order {
                if entry.parent.is_some_and(|parent| remount.contains(&parent))
                    || self
                        .nodes
                        .get(&entry.id)
                        .is_some_and(|node| class(node.kind) != class(entry.kind))
                {
                    remount.insert(entry.id);
                }
                current.insert(entry.id);
            }
            let mut removed = self
                .nodes
                .keys()
                .filter(|id| !current.contains(id) || remount.contains(id))
                .copied()
                .collect::<Vec<_>>();
            removed.sort_by_cached_key(|id| std::cmp::Reverse(self.nodes[id].depth));
            for id in removed {
                if self.editing == Some(id) {
                    self.close_keyboard();
                }
                remove(&mut self.nodes, id);
                self.stats.removed += 1;
            }
            self.events
                .borrow_mut()
                .retain(|(id, _)| current.contains(id) && !remount.contains(id));
        }

        self.stats.applied_nodes = self.updates.len();
        for &index in &self.updates {
            let entry = self.next_order[index];
            let Projected {
                kind,
                style,
                reverse,
                text,
                editor,
                icon,
            } = project(tree, entry.id)?;
            let parent = if structural {
                entry
                    .parent
                    .map_or(self.screen, |id| self.nodes[&id].widget.object())
            } else {
                self.screen
            };
            match self.nodes.entry(entry.id) {
                std::collections::hash_map::Entry::Occupied(mut slot) => {
                    let node = slot.get_mut();
                    self.stats.reused += usize::from(structural);
                    let mut properties = style.diff(node.style).properties;
                    if kind != node.kind {
                        properties = StyleProperties::all();
                    }
                    if reverse != node.reverse {
                        properties |= StyleProperties::LAYOUT;
                    }
                    if node.theme != theme {
                        properties |= StyleProperties::BACKGROUND
                            | StyleProperties::FOREGROUND
                            | StyleProperties::BORDER_COLOR;
                    }
                    if !properties.is_empty() {
                        let count = style_diff::apply(
                            node.widget.object(),
                            (node.kind, node.style, node.theme, node.reverse),
                            (kind, style, theme, reverse),
                            properties,
                        );
                        self.stats.property_writes += count;
                        self.stats.style_updates += usize::from(count != 0);
                    }
                    node.kind = kind;
                    node.depth = entry.depth;
                    node.theme = theme;
                    node.style = style;
                    node.reverse = reverse;
                    self.stats.svg_rasterizations +=
                        sync_svg(&mut node.widget, text, &style, theme)?;
                    self.stats.svg_rasterizations +=
                        node.widget.sync_icon(icon, style.foreground, theme)?;
                    self.stats.text_updates += usize::from(update_text(node, text, editor));
                }
                std::collections::hash_map::Entry::Vacant(slot) => {
                    let mut widget = create_widget(kind, parent)?;
                    let object = widget.object();
                    apply_style(object, kind, style, theme, reverse);
                    match sync_svg(&mut widget, text, &style, theme).and_then(|count| {
                        widget
                            .sync_icon(icon, style.foreground, theme)
                            .map(|icon_count| count + icon_count)
                    }) {
                        Ok(count) => self.stats.svg_rasterizations += count,
                        Err(error) => {
                            delete_widget(object);
                            return Err(error);
                        }
                    }
                    if matches!(kind, Kind::Button | Kind::ButtonBase | Kind::TextInput) {
                        ROUTES.with(|routes| {
                            routes
                                .borrow_mut()
                                .insert(object as usize, (entry.id, Rc::downgrade(&self.events)));
                        });
                        unsafe {
                            sys::lv_obj_add_event_cb(
                                object,
                                Some(queue_event),
                                if editor.is_some() {
                                    sys::lv_event_code_t_LV_EVENT_ALL
                                } else {
                                    sys::lv_event_code_t_LV_EVENT_CLICKED
                                },
                                std::ptr::null_mut(),
                            );
                        }
                    }
                    let node = slot.insert(Mounted {
                        widget,
                        kind,
                        depth: entry.depth,
                        theme,
                        style,
                        reverse,
                        text: String::new(),
                        editor_options: None,
                        editor_padding: None,
                    });
                    self.stats.text_updates += usize::from(update_text(node, text, editor));
                    self.stats.created += 1;
                    self.stats.style_resets += 1;
                    self.stats.style_updates += 1;
                }
            }
        }
        if structural {
            for entry in &self.next_order {
                if entry.parent.is_some() {
                    let object = self.nodes[&entry.id].widget.object();
                    unsafe {
                        if sys::lv_obj_get_index(object) != entry.index as i32 {
                            sys::lv_obj_move_to_index(object, entry.index as i32);
                        }
                    }
                }
            }
        }
        self.layout_pending |=
            structural || self.stats.style_updates != 0 || self.stats.text_updates != 0;
        std::mem::swap(&mut self.order, &mut self.next_order);
        if self
            .editing
            .is_some_and(|id| self.nodes[&id].style.disabled)
        {
            self.close_keyboard();
        }
        if self.requested_focus != tree.focused() {
            self.requested_focus = tree.focused();
            if let Some(id) = self.requested_focus
                && self
                    .nodes
                    .get(&id)
                    .is_some_and(|node| node.kind == Kind::TextInput && !node.style.disabled)
            {
                self.open_keyboard(id);
            }
        }
        Ok(())
    }

    /// Drain callbacks while the GUI task owns the LVGL lock.
    pub fn dispatch(&mut self, tree: &mut Tree) -> usize {
        let events = std::mem::take(&mut *self.events.borrow_mut());
        let mut handled = 0;
        for (id, event) in events {
            let Some(node) = self.nodes.get(&id).filter(|node| !node.style.disabled) else {
                continue;
            };
            if node.kind != Kind::TextInput {
                if tree.activate(id) {
                    handled += 1;
                }
                continue;
            }
            match event {
                sys::lv_event_code_t_LV_EVENT_VALUE_CHANGED => {
                    let value = unsafe {
                        std::ffi::CStr::from_ptr(sys::lv_textarea_get_text(node.widget.object()))
                    }
                    .to_string_lossy();
                    if tree.replace_native_text(id, &value) {
                        handled += 1;
                    }
                }
                sys::lv_event_code_t_LV_EVENT_FOCUSED | sys::lv_event_code_t_LV_EVENT_CLICKED => {
                    self.open_keyboard(id);
                }
                sys::lv_event_code_t_LV_EVENT_READY => {
                    if tree.submit_native_text(id) {
                        handled += 1;
                    }
                    self.close_keyboard();
                }
                sys::lv_event_code_t_LV_EVENT_CANCEL | sys::lv_event_code_t_LV_EVENT_DEFOCUSED
                    if self.editing == Some(id) =>
                {
                    self.close_keyboard();
                }
                _ => {}
            }
        }
        handled
    }

    fn open_keyboard(&mut self, id: NodeId) {
        if self.editing == Some(id) {
            return;
        }
        unsafe {
            if self.keyboard.is_null() {
                self.keyboard = sys::lv_keyboard_create(self.screen);
                if self.keyboard.is_null() {
                    return;
                }
                sys::lv_obj_set_size(self.keyboard, pct(100), pct(42));
                sys::lv_obj_set_style_text_font(
                    self.keyboard,
                    &sys::lv_font_montserrat_24,
                    sys::lv_part_t_LV_PART_ITEMS,
                );
                sys::lv_obj_align(self.keyboard, sys::lv_align_t_LV_ALIGN_BOTTOM_MID, 0, 0);
            }
            sys::lv_keyboard_set_textarea(self.keyboard, self.nodes[&id].widget.object());
            sys::lv_obj_remove_flag(self.keyboard, sys::lv_obj_flag_t_LV_OBJ_FLAG_HIDDEN);
            sys::lv_obj_move_to_index(self.keyboard, -1);
            self.editing = Some(id);
        }
    }

    fn close_keyboard(&mut self) {
        if !self.keyboard.is_null() {
            unsafe {
                sys::lv_keyboard_set_textarea(self.keyboard, std::ptr::null_mut());
                sys::lv_obj_add_flag(self.keyboard, sys::lv_obj_flag_t_LV_OBJ_FLAG_HIDDEN);
            }
        }
        self.editing = None;
    }

    pub fn send_click(&self, id: NodeId) -> bool {
        let Some(node) = self.nodes.get(&id) else {
            return false;
        };
        if !ROUTES.with(|routes| {
            routes
                .borrow()
                .contains_key(&(node.widget.object() as usize))
        }) {
            return false;
        }
        unsafe {
            sys::lv_obj_send_event(
                node.widget.object(),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                std::ptr::null_mut(),
            );
        }
        true
    }

    pub fn object_id(&self, id: NodeId) -> Option<usize> {
        self.nodes
            .get(&id)
            .map(|node| node.widget.object() as usize)
    }

    pub fn bounds(&self, id: NodeId) -> Option<[i32; 4]> {
        self.nodes.get(&id).map(|node| bounds(node.widget.object()))
    }

    pub fn button_label_bounds(&self, id: NodeId) -> Option<[i32; 4]> {
        let label = self.nodes.get(&id)?.widget.label;
        (!label.is_null()).then(|| bounds(label))
    }

    fn collect(&mut self, tree: &Tree, entry: Entry, theme: Theme) -> Result<(), Error> {
        let node = project(tree, entry.id)?;
        if node.text.contains('\0')
            || node
                .editor
                .is_some_and(|editor| editor.with_value(|text| text.contains('\0')))
        {
            return Err(Error::TextNul);
        }
        if self.nodes.get(&entry.id).is_none_or(|mounted| {
            mounted.kind != node.kind
                || mounted.style != node.style
                || mounted.reverse != node.reverse
                || mounted.text != node.text
                || mounted.theme != theme
                // Native editors can mutate independently of a declaration.
                || node.editor.is_some()
                || node.kind == Kind::Svg
                || node.icon.is_some()
                || mounted.widget.has_icon()
        }) {
            self.updates.push(self.next_order.len());
        }
        self.next_order.push(Entry {
            kind: node.kind,
            ..entry
        });
        for (index, id) in tree.mounted_children(entry.id).enumerate() {
            self.collect(
                tree,
                Entry {
                    id,
                    parent: Some(entry.id),
                    index,
                    depth: entry.depth + 1,
                    kind: Kind::Root,
                },
                theme,
            )?;
        }
        Ok(())
    }
}

impl Drop for TreeAdapter {
    fn drop(&mut self) {
        if !self.keyboard.is_null() {
            self.close_keyboard();
            unsafe { sys::lv_obj_delete(self.keyboard) };
        }
        let mut ids = self.nodes.keys().copied().collect::<Vec<_>>();
        ids.sort_by_cached_key(|id| std::cmp::Reverse(self.nodes[id].depth));
        for id in ids {
            remove(&mut self.nodes, id);
        }
    }
}

fn remove(nodes: &mut HashMap<NodeId, Mounted>, id: NodeId) {
    if let Some(node) = nodes.remove(&id) {
        let object = node.widget.object();
        ROUTES.with(|routes| routes.borrow_mut().remove(&(object as usize)));
        delete_widget(object);
    }
}

fn bounds(object: *mut Obj) -> [i32; 4] {
    let mut area = sys::lv_area_t {
        x1: 0,
        y1: 0,
        x2: 0,
        y2: 0,
    };
    unsafe { sys::lv_obj_get_coords(object, &mut area) };
    [area.x1, area.y1, area.x2, area.y2]
}

#[derive(Clone, Copy)]
enum EditorValue<'a> {
    Plain(&'a str),
    Buffered(&'a plico::TextBuffer),
}

#[derive(Clone, Copy)]
struct Editor<'a> {
    value: EditorValue<'a>,
    multiline: bool,
    masked: bool,
}

impl Editor<'_> {
    fn with_value<R>(self, f: impl FnOnce(&str) -> R) -> R {
        match self.value {
            EditorValue::Plain(value) => f(value),
            EditorValue::Buffered(buffer) => buffer.with_value(f),
        }
    }
}

fn update_text(node: &mut Mounted, text: &str, editor: Option<Editor<'_>>) -> bool {
    let changed = node.text != text;
    let object = node.widget.object();
    if changed {
        text.clone_into(&mut node.text);
    }
    if let Some(editor) = editor {
        let flags = (editor.multiline, editor.masked);
        unsafe {
            if node.editor_options != Some(flags) {
                sys::lv_textarea_set_one_line(object, !editor.multiline);
                sys::lv_textarea_set_password_mode(object, editor.masked);
                sys::lv_textarea_set_password_show_time(object, 0);
                node.editor_options = Some(flags);
            }
            let padding = style_diff::editor_padding(node.style, editor.multiline);
            let padding_changed = node.editor_padding != Some(padding);
            if padding_changed {
                node.editor_padding = Some(padding);
                sys::lv_obj_set_style_pad_top(object, padding, 0);
                sys::lv_obj_set_style_pad_bottom(object, padding, 0);
            }
            if changed {
                with_cstr(text, |value| {
                    sys::lv_textarea_set_placeholder_text(object, value)
                });
            }
            let updated = editor.with_value(|value| {
                let current =
                    std::ffi::CStr::from_ptr(sys::lv_textarea_get_text(object)).to_bytes();
                if current == value.as_bytes() {
                    return false;
                }
                with_cstr(value, |value| sys::lv_textarea_set_text(object, value));
                true
            });
            return updated || changed || padding_changed;
        }
    }
    if changed {
        set_text(text_target(&node.widget), text);
    }
    changed
}

struct Projected<'a> {
    kind: Kind,
    style: Style,
    reverse: bool,
    text: &'a str,
    editor: Option<Editor<'a>>,
    icon: Option<(&'static str, f32)>,
}

fn project(tree: &Tree, id: NodeId) -> Result<Projected<'_>, Error> {
    let node = |kind, style, text| Projected {
        kind,
        style,
        reverse: false,
        text,
        editor: None,
        icon: None,
    };
    if id == tree.root() {
        return Ok(node(Kind::Root, Style::default(), ""));
    }
    let error = || Error::UnsupportedTreeWidget { node: id.raw() };
    let widget = tree.mounted_widget(id).ok_or_else(error)?.as_any();
    if let Some(flex) = widget.downcast_ref::<FlexWidget>() {
        let (kind, reverse) = match flex.direction() {
            FlexDirection::Column => (Kind::Column, false),
            FlexDirection::ColumnReverse => (Kind::Column, true),
            FlexDirection::Row => (Kind::Row, false),
            FlexDirection::RowReverse => (Kind::Row, true),
        };
        return Ok(Projected {
            reverse,
            ..node(kind, box_style(flex.box_style()), "")
        });
    }
    if let Some(scroll) = widget.downcast_ref::<ScrollWidget>() {
        let mut style = box_style(&scroll.style);
        let kind = match scroll.axis() {
            ScrollAxis::Vertical => {
                style.scroll_y = true;
                Kind::Column
            }
            ScrollAxis::Horizontal => {
                style.scroll_x = true;
                Kind::Row
            }
        };
        return Ok(node(kind, style, ""));
    }
    if let Some(text) = widget.downcast_ref::<TextWidget>() {
        let style = Style {
            font_size: text.font_size as u16,
            font_weight: text.weight,
            foreground: text.color,
            opacity: text.opacity,
            grow: text.grow,
            ..Style::default()
        };
        return Ok(node(Kind::Text, style, &text.content));
    }
    if let Some(svg) = widget.downcast_ref::<SvgWidget>() {
        let [width, height] = svg.fixed_size().ok_or_else(error)?;
        if !((1. ..=2048.).contains(&width) && (1. ..=2048.).contains(&height)) {
            return Err(Error::SvgRaster);
        }
        let style = Style {
            width: Some(width),
            height: Some(height),
            foreground: svg.foreground(),
            ..Style::default()
        };
        return Ok(node(Kind::Svg, style, svg.markup()));
    }
    if let Some(input) = widget.downcast_ref::<TextInputWidget>() {
        let mut style = box_style(&input.style);
        style.font_size = input.font_size() as u16;
        style.background.get_or_insert(Color::Panel);
        return Ok(Projected {
            kind: Kind::TextInput,
            style,
            reverse: false,
            text: &input.placeholder,
            icon: None,
            editor: Some(Editor {
                value: EditorValue::Plain(&input.value),
                multiline: input.is_multiline(),
                masked: false,
            }),
        });
    }
    if let Some(input) = widget.downcast_ref::<NativeTextField>() {
        let mut style = box_style(&input.style);
        style.font_size = input.font_size;
        style.background.get_or_insert(Color::Panel);
        return Ok(Projected {
            kind: Kind::TextInput,
            style,
            reverse: false,
            text: &input.placeholder,
            icon: None,
            editor: Some(Editor {
                value: EditorValue::Buffered(&input.buffer),
                multiline: input.buffer.is_multiline(),
                masked: input.buffer.is_secret() && !input.revealed,
            }),
        });
    }
    if let Some(button) = widget.downcast_ref::<ButtonWidget>() {
        let mut style = box_style(&button.style);
        style.font_size = button.font_size as u16;
        style.font_weight = button.weight;
        style.align.get_or_insert(plico::Align::Center);
        style.justify.get_or_insert(plico::Justify::Center);
        let kind = match button.variant {
            ButtonVariant::Primary => {
                style.foreground = Color::OnAccent;
                style.background.get_or_insert(Color::Accent);
                Kind::Button
            }
            ButtonVariant::Standard => {
                style.background.get_or_insert(Color::Control);
                Kind::Button
            }
            ButtonVariant::Ghost => Kind::Button,
            ButtonVariant::CustomBase => Kind::ButtonBase,
        };
        let icon = button.icon_source.map(|markup| (markup, button.icon_size));
        if icon.is_some_and(|(_, size)| !(1. ..=2048.).contains(&size)) {
            return Err(Error::SvgRaster);
        }
        return Ok(Projected {
            icon,
            ..node(kind, style, &button.label)
        });
    }
    Err(error())
}
fn box_style(style: &BoxStyle) -> Style {
    let dimension = |length| match length {
        Length::Auto => (None, None),
        Length::Px(value) => (Some(value), None),
        Length::Percent(value) => (None, Some(value)),
    };
    let (width, width_percent) = dimension(style.width);
    let (height, height_percent) = dimension(style.height);
    Style {
        width,
        height,
        width_percent,
        height_percent,
        gap: style.gap,
        align: style.align,
        justify: style.justify,
        padding_x: Some(style.padding.left),
        padding_y: Some(style.padding.top),
        background: style.background,
        radius: style.radius,
        border_width: style.border_width,
        border_color: style.border_color.unwrap_or(Color::Border),
        disabled: style.disabled,
        opacity: style.opacity,
        ..Style::default()
    }
}

#[cfg(test)]
mod tests;
