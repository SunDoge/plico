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
    widgets::{ButtonVariant, ButtonWidget, FlexWidget, TextWidget},
};

use crate::{
    Driver, Error, Stats,
    ffi::Obj,
    native::{
        Widget, apply_style, create_widget, delete_widget, set_text, style_diff, text_target,
    },
};

type Queue = RefCell<Vec<NodeId>>;
thread_local! {
    static ROUTES: RefCell<HashMap<usize, (NodeId, Weak<Queue>)>> = RefCell::new(HashMap::new());
}

unsafe extern "C" fn clicked(event: *mut sys::lv_event_t) {
    let target = unsafe { sys::lv_event_get_current_target(event) } as usize;
    ROUTES.with(|routes| {
        if let Some((id, queue)) = routes.borrow().get(&target)
            && let Some(queue) = queue.upgrade()
        {
            queue.borrow_mut().push(*id);
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Entry {
    id: NodeId,
    parent: Option<NodeId>,
    index: usize,
    depth: usize,
}

struct Mounted {
    widget: Widget,
    kind: Kind,
    depth: usize,
    theme: Theme,
    style: Style,
    text: String,
}

pub struct TreeAdapter {
    screen: *mut Obj,
    nodes: HashMap<NodeId, Mounted>,
    events: Rc<Queue>,
    order: Vec<Entry>,
    next_order: Vec<Entry>,
    stats: Stats,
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
            stats: Stats::default(),
        })
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Project one declaration. Validate all nodes before making native edits.
    pub fn sync(&mut self, tree: &Tree) -> Result<(), Error> {
        self.next_order.clear();
        let root = tree.root();
        collect(
            tree,
            Entry {
                id: root,
                parent: None,
                index: 0,
                depth: 0,
            },
            &mut self.next_order,
        )?;
        self.stats = Stats::default();
        let structural = self.order != self.next_order || self.nodes.len() != self.next_order.len();
        if structural {
            let current: HashSet<_> = self.next_order.iter().map(|entry| entry.id).collect();
            let mut removed = self
                .nodes
                .keys()
                .filter(|id| !current.contains(id))
                .copied()
                .collect::<Vec<_>>();
            removed.sort_by_cached_key(|id| std::cmp::Reverse(self.nodes[id].depth));
            for id in removed {
                remove(&mut self.nodes, id);
                self.stats.removed += 1;
            }
            self.events.borrow_mut().retain(|id| current.contains(id));
        }

        let theme = *tree.theme();
        for &entry in &self.next_order {
            let (kind, style, text) = project(tree, entry.id)?;
            let parent = entry
                .parent
                .map_or(self.screen, |id| self.nodes[&id].widget.object());
            match self.nodes.entry(entry.id) {
                std::collections::hash_map::Entry::Occupied(mut slot) => {
                    let node = slot.get_mut();
                    self.stats.reused += usize::from(structural);
                    let mut properties = style.diff(node.style).properties;
                    if kind != node.kind {
                        properties = StyleProperties::all();
                    }
                    if node.theme != theme {
                        properties |= StyleProperties::BACKGROUND
                            | StyleProperties::FOREGROUND
                            | StyleProperties::BORDER_COLOR;
                    }
                    if !properties.is_empty() {
                        let count = style_diff::apply(
                            node.widget.object(),
                            (node.kind, node.style, node.theme),
                            (kind, style, theme),
                            properties,
                        );
                        self.stats.property_writes += count;
                        self.stats.style_updates += usize::from(count != 0);
                    }
                    node.kind = kind;
                    node.depth = entry.depth;
                    node.theme = theme;
                    node.style = style;
                    if node.text != text {
                        set_text(text_target(&node.widget), text)?;
                        text.clone_into(&mut node.text);
                        self.stats.text_updates += 1;
                    }
                }
                std::collections::hash_map::Entry::Vacant(slot) => {
                    let widget = create_widget(kind, parent)?;
                    let object = widget.object();
                    apply_style(object, kind, style, theme);
                    set_text(text_target(&widget), text)?;
                    if matches!(kind, Kind::Button | Kind::ButtonBase) {
                        ROUTES.with(|routes| {
                            routes
                                .borrow_mut()
                                .insert(object as usize, (entry.id, Rc::downgrade(&self.events)));
                        });
                        unsafe {
                            sys::lv_obj_add_event_cb(
                                object,
                                Some(clicked),
                                sys::lv_event_code_t_LV_EVENT_CLICKED,
                                std::ptr::null_mut(),
                            );
                        }
                    }
                    slot.insert(Mounted {
                        widget,
                        kind,
                        depth: entry.depth,
                        theme,
                        style,
                        text: text.into(),
                    });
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
        if structural || self.stats.style_updates != 0 || self.stats.text_updates != 0 {
            unsafe { sys::lv_obj_update_layout(self.nodes[&root].widget.object()) };
        }
        std::mem::swap(&mut self.order, &mut self.next_order);
        Ok(())
    }

    /// Drain callbacks while the GUI task owns the LVGL lock.
    pub fn dispatch(&mut self, tree: &mut Tree) -> usize {
        self.events
            .borrow_mut()
            .drain(..)
            .filter(|&id| tree.activate(id))
            .count()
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
}

impl Drop for TreeAdapter {
    fn drop(&mut self) {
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

fn collect(tree: &Tree, entry: Entry, order: &mut Vec<Entry>) -> Result<(), Error> {
    let (_, _, text) = project(tree, entry.id)?;
    if text.contains('\0') {
        return Err(Error::TextNul);
    }
    order.push(entry);
    for (index, id) in tree.mounted_children(entry.id).enumerate() {
        collect(
            tree,
            Entry {
                id,
                parent: Some(entry.id),
                index,
                depth: entry.depth + 1,
            },
            order,
        )?;
    }
    Ok(())
}

fn project(tree: &Tree, id: NodeId) -> Result<(Kind, Style, &str), Error> {
    if id == tree.root() {
        return Ok((Kind::Root, Style::default(), ""));
    }
    let widget = tree
        .mounted_widget(id)
        .ok_or(Error::UnsupportedTreeWidget { node: id.raw() })?
        .as_any();
    if let Some(widget) = widget.downcast_ref::<FlexWidget>() {
        let kind = match widget.direction() {
            FlexDirection::Column => Kind::Column,
            FlexDirection::Row => Kind::Row,
        };
        return Ok((kind, box_style(widget.box_style()), ""));
    }
    if let Some(widget) = widget.downcast_ref::<TextWidget>() {
        let style = Style {
            font_size: widget.font_size as u16,
            font_weight: widget.weight,
            foreground: widget.color,
            opacity: widget.opacity,
            grow: widget.grow,
            ..Style::default()
        };
        return Ok((Kind::Text, style, &widget.content));
    }
    if let Some(widget) = widget.downcast_ref::<ButtonWidget>()
        && widget.icon_source.is_none()
    {
        let mut style = box_style(&widget.style);
        style.font_size = widget.font_size as u16;
        style.font_weight = widget.weight;
        style.align.get_or_insert(plico::Align::Center);
        style.justify.get_or_insert(plico::Justify::Center);
        let kind = match widget.variant {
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
            ButtonVariant::CustomBase => {
                return Err(Error::UnsupportedTreeWidget { node: id.raw() });
            }
        };
        return Ok((kind, style, &widget.label));
    }
    Err(Error::UnsupportedTreeWidget { node: id.raw() })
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
