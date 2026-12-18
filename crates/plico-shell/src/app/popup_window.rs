//! Window-backed command menu for hosts using the custom desktop presentation.
use super::*;
use crate::ContextMenuItem;
use crate::effect::MenuMark;
use kurbo::{Affine, BezPath, Rect, Stroke};
use peniko::{Color, Fill};
use plico_renderer::GesturePhase;

use std::time::Duration;
use winit::{
    dpi::LogicalPosition,
    keyboard::{Key, NamedKey},
    window::{
        Window, WindowAnchor, WindowConstraintAdjustment as Adjust, WindowGravity,
        WindowPositioner, WindowType,
    },
};

#[cfg(all(target_os = "linux", feature = "wgpu"))]
pub(super) mod linux;
mod semantics;

const PANEL_RADIUS: u32 = 8;
const ROW: u32 = 32;
const SUBTITLE_HEIGHT: u32 = 16;
const SHORTCUT_GAP: f64 = 20.;
const PAD: u32 = 2;
const SEPARATOR: u32 = 9;
const TEXT_INSET: f64 = 15.;
const MARK_COLUMN: f64 = 28.;
const LIMIT: usize = 16;

pub(super) struct Popup {
    shell: Shell,
    #[cfg(target_os = "linux")]
    x11_shape: Option<x11_shape::PopupShape>,
    owner: Arc<dyn Window>,
    requester: WindowResourceKey,
    id: crate::EffectId,
    first_frame: bool,
    focused: bool,
    focus_loss_deadline: Option<Instant>,
    model: Menu,
}

pub(super) struct Menu {
    levels: Vec<Vec<ContextMenuItem>>,
    parent_cursors: Vec<(usize, usize)>,
    semantic_level: u32,
    semantic_snapshot: Option<Arc<crate::SemanticSnapshot>>,
    selected: Option<usize>,
    pointer_selection: bool,
    first: usize,
    scroll_remainder: f64,
    width: u32,
    height: u32,
    right_to_left: bool,
}
fn height_of(item: Option<&ContextMenuItem>) -> u32 {
    if matches!(item, Some(ContextMenuItem::Separator)) {
        SEPARATOR
    } else if item
        .and_then(ContextMenuItem::as_command)
        .and_then(|item| item.details)
        .is_some_and(|item| item.subtitle.is_some())
    {
        ROW + SUBTITLE_HEIGHT
    } else {
        ROW
    }
}

fn has_mark_column(items: &[ContextMenuItem]) -> bool {
    items
        .iter()
        .filter_map(ContextMenuItem::as_command)
        .any(|item| item.mark != MenuMark::None)
}

fn label_layout(
    text: &mut plico_renderer::TextContext,
    label: &str,
    size: f32,
    shade: u8,
    max_width: Option<f64>,
) -> plico_renderer::text::ShapedParagraph {
    text.layout_label(
        Arc::from(label),
        size,
        400.,
        [shade, shade, shade, 255],
        max_width.map(|w| w.max(0.) as f32),
        max_width.is_some(),
    )
}

fn dimensions(
    text: &mut plico_renderer::TextContext,
    items: &[ContextMenuItem],
    nested: bool,
) -> (u32, u32) {
    let mut heights = Vec::new();
    let mut width = 0.;
    let mut height = 0;
    let marks = has_mark_column(items);
    let left = TEXT_INSET + if marks { MARK_COLUMN } else { 0. };
    if nested {
        heights.push(ROW);
        width = left + label_layout(text, "Back", 14., 0, None).width() as f64 + TEXT_INSET + 20.;
    }
    for item in items {
        heights.push(height_of(Some(item)));
        let (label_width, extra) = match item {
            ContextMenuItem::Separator => continue,
            ContextMenuItem::Submenu { label, items } => {
                let (w, h) = dimensions(text, items, true);
                width = width.max(f64::from(w));
                height = height.max(h);
                (
                    f64::from(label_layout(text, label, 14., 0, None).width()),
                    36.,
                )
            }
            entry => {
                let item = entry.as_command().expect("menu command");
                let label = label_layout(text, item.label, 14., 0, None).width();
                let details = item.details;
                let subtitle = details
                    .and_then(|item| item.subtitle.as_deref())
                    .map_or(0., |label| label_layout(text, label, 13., 0, None).width());
                let shortcut =
                    details
                        .and_then(|item| item.shortcut.as_ref())
                        .map_or(0., |shortcut| {
                            SHORTCUT_GAP
                                + f64::from(
                                    label_layout(text, &shortcut.label, 13., 0, None).width(),
                                )
                        });
                (f64::from(label.max(subtitle)), shortcut)
            }
        };
        width = width.max(left + label_width + extra + TEXT_INSET);
    }
    let count = heights.len().clamp(1, LIMIT);
    height = height.max(
        heights
            .windows(count)
            .map(|rows| rows.iter().sum::<u32>() + 2 * PAD)
            .max()
            .unwrap_or(2 * PAD),
    );
    ((width.ceil() as u32).clamp(160, 560), height)
}

#[cfg(target_os = "linux")]
fn fit_axis(anchor: i32, size: i32, start: i32, end: i32) -> i32 {
    if anchor.saturating_add(size) <= end {
        anchor
    } else {
        anchor.saturating_sub(size).max(start)
    }
}
impl Popup {
    pub(super) fn owner_id(&self) -> WindowId {
        self.owner.id()
    }
    pub(super) fn open(
        events: &dyn ActiveEventLoop,
        parent: &mut Shell,
        menu: &crate::ContextMenuRequest,
        requester: WindowResourceKey,
        id: crate::EffectId,
        x: f64,
        y: f64,
    ) -> Result<Self, String> {
        let (width, height) = dimensions(parent.tcx_mut(), &menu.items, false);
        let owner = parent.window().clone();
        let raw = parent.raw_window_handle().map_err(|e| e.to_string())?;
        let options = WindowOptions::new()
            .title("Menu")
            .initial_inner_size(width, height)
            .decorations(false)
            .linux_csd(false)
            .centered(false)
            .resizable(false)
            .corner_radius(PANEL_RADIUS);
        // Wayland composes the submitted alpha channel. X11 uses a bounding
        // shape, which also works on desktops without a compositor.
        #[cfg(target_os = "linux")]
        let options = if matches!(raw, RawWindowHandle::Wayland(_)) {
            options.background(plico_renderer::platform::WindowBackground::Transparent)
        } else {
            options
        };
        let mut shell = Shell::create_with_attributes(events, &options, |attrs| {
            #[cfg(target_os = "linux")]
            if matches!(raw, RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)) {
                use winit::platform::x11::{WindowAttributesX11, WindowType as XType};
                let origin = owner.outer_position().unwrap_or_default();
                let inset = owner.surface_position();
                let scale = owner.scale_factor();
                let mut position = PhysicalPosition::new(
                    origin.x + inset.x + (x * scale) as i32,
                    origin.y + inset.y + (y * scale) as i32,
                );
                for monitor in owner.available_monitors() {
                    let (Some(origin), Some(mode)) =
                        (monitor.position(), monitor.current_video_mode())
                    else {
                        continue;
                    };
                    let right = origin.x + mode.size().width as i32;
                    let bottom = origin.y + mode.size().height as i32;
                    if (origin.x..right).contains(&position.x)
                        && (origin.y..bottom).contains(&position.y)
                    {
                        let menu_width = (f64::from(width) * scale).ceil() as i32;
                        position.x = if menu.right_to_left {
                            position.x.saturating_sub(menu_width).max(origin.x)
                        } else {
                            fit_axis(position.x, menu_width, origin.x, right)
                        };
                        position.y = fit_axis(
                            position.y,
                            (f64::from(height) * scale).ceil() as i32,
                            origin.y,
                            bottom,
                        );
                        break;
                    }
                }
                return attrs
                    .with_position(position)
                    .with_platform_attributes(Box::new(
                        WindowAttributesX11::default().with_x11_window_type(vec![XType::PopupMenu]),
                    ));
            }
            let positioner = WindowPositioner::new(
                WindowAnchor::TopLeft,
                (
                    LogicalPosition::new(x, y).into(),
                    LogicalSize::new(1, 1).into(),
                ),
                LogicalPosition::new(0, 0).into(),
                if menu.right_to_left {
                    WindowGravity::BottomLeft
                } else {
                    WindowGravity::BottomRight
                },
                Adjust::FLIP_X | Adjust::FLIP_Y | Adjust::SLIDE_X | Adjust::SLIDE_Y,
            );
            // Popup keeps its parent alive until after the child Shell drops.
            unsafe { attrs.with_parent_window(Some(raw)) }
                .with_window_type(WindowType::Popup)
                .with_positioner(positioner)
        })
        .map_err(|e| e.to_string())?;

        #[cfg(target_os = "linux")]
        let x11_shape = x11_shape::PopupShape::new(shell.window().as_ref())?;
        let has_keyboard = owner.has_focus() || shell.window().has_focus();
        if has_keyboard {
            parent.accessibility.set_focus(false);
        }
        shell.accessibility.set_focus(has_keyboard);
        shell.window().request_redraw();
        Ok(Self {
            shell,
            #[cfg(target_os = "linux")]
            x11_shape,
            owner,
            requester,
            id,
            first_frame: true,
            focused: false,
            focus_loss_deadline: None,
            model: Menu::new(menu, width, height),
        })
    }
    fn point(&mut self, position: PhysicalPosition<f64>) {
        self.model
            .point(position.to_logical(self.shell.scale_factor()));
    }
}
impl std::ops::Deref for Popup {
    type Target = Menu;
    fn deref(&self) -> &Menu {
        &self.model
    }
}
impl std::ops::DerefMut for Popup {
    fn deref_mut(&mut self) -> &mut Menu {
        &mut self.model
    }
}
impl Menu {
    fn new(menu: &crate::ContextMenuRequest, width: u32, height: u32) -> Self {
        let mut popup = Self {
            levels: vec![menu.items.clone()],
            parent_cursors: Vec::new(),
            semantic_level: 1,
            semantic_snapshot: None,
            selected: None,
            pointer_selection: false,
            first: 0,
            scroll_remainder: 0.,
            width,
            height,
            right_to_left: menu.right_to_left,
        };
        if let Some(focus) = menu.keyboard_focus {
            popup.step(focus == crate::effect::MenuKeyboardFocus::First);
        }
        popup
    }
    fn back(&self) -> usize {
        usize::from(self.levels.len() > 1)
    }
    fn len(&self) -> usize {
        self.levels.last().unwrap().len() + self.back()
    }
    fn item(&self, row: usize) -> Option<&ContextMenuItem> {
        self.levels.last()?.get(row.checked_sub(self.back())?)
    }
    fn enabled(&self, row: usize) -> bool {
        row < self.len()
            && self.item(row).is_none_or(|item| {
                !matches!(item, ContextMenuItem::Separator)
                    && item.as_command().is_none_or(|command| command.enabled)
            })
    }
    fn reachable(&self, row: usize) -> bool {
        self.enabled(row)
            || (cfg!(target_os = "windows")
                && self
                    .item(row)
                    .and_then(ContextMenuItem::as_command)
                    .is_some())
    }
    fn point(&mut self, p: LogicalPosition<f64>) {
        self.pointer_selection = true;
        let mut top = f64::from(PAD);
        self.selected = self.visible_rows().find(|&row| {
            let bottom = top + f64::from(height_of(self.item(row)));
            let hit = p.x >= 4.
                && p.x < self.width as f64 - 4.
                && p.y >= top
                && p.y < bottom
                && p.y < f64::from(self.height)
                && self.reachable(row);
            top = bottom;
            hit
        });
    }
    /// Positive values move toward entries farther down the menu.
    fn scroll(&mut self, rows: f64, phase: GesturePhase) -> bool {
        if matches!(phase, GesturePhase::Started | GesturePhase::Cancelled) {
            self.scroll_remainder = 0.;
        }
        if !rows.is_finite() || rows == 0. || phase == GesturePhase::Cancelled {
            if phase == GesturePhase::Ended {
                self.scroll_remainder = 0.;
            }
            return false;
        }
        let pending = self.scroll_remainder + rows;
        let last = self.last_page_start();
        let first = self.first.saturating_add_signed(pending as isize).min(last);
        self.scroll_remainder = if phase == GesturePhase::Ended
            || (first == 0 && pending < 0.)
            || (first == last && pending > 0.)
        {
            0.
        } else {
            pending.fract()
        };
        if first == self.first {
            return false;
        }
        self.first = first;
        self.selected = None;
        true
    }

    fn fitting_rows(&self, rows: impl Iterator<Item = usize>) -> usize {
        let budget = self.height.saturating_sub(2 * PAD);
        let mut used = 0;
        let mut count = 0;
        for row in rows.take(LIMIT) {
            used += height_of(self.item(row));
            if used > budget && count > 0 {
                break;
            }
            count += 1;
        }
        count
    }

    fn visible_rows(&self) -> std::ops::Range<usize> {
        let count = self.fitting_rows(self.first..self.len());
        self.first..self.first + count
    }

    fn page_start_through(&self, row: usize) -> usize {
        row + 1 - self.fitting_rows((0..=row).rev())
    }

    fn last_page_start(&self) -> usize {
        self.len()
            .checked_sub(1)
            .map_or(0, |last| self.page_start_through(last))
    }

    fn set_viewport(&mut self, width: u32, height: u32) {
        self.width = width;
        if self.height == height {
            return;
        }
        self.height = height;
        self.first = self.first.min(self.last_page_start());
        if let Some(row) = self.selected {
            if !self.pointer_selection {
                self.reveal(row);
            } else if !self.visible_rows().contains(&row) {
                self.selected = None;
            }
        }
    }
    fn step(&mut self, forward: bool) {
        self.pointer_selection = false;
        let n = self.len();
        let start = self
            .selected
            .unwrap_or(if forward { n.saturating_sub(1) } else { 0 });
        self.selected = (1..=n)
            .map(|i| {
                if forward {
                    (start + i) % n
                } else {
                    (start + n - i) % n
                }
            })
            .find(|&i| i >= self.back() && self.reachable(i));
        if let Some(i) = self.selected {
            self.reveal(i);
        }
    }
    fn reveal(&mut self, row: usize) {
        if row < self.first {
            self.first = row;
        } else if !self.visible_rows().contains(&row) {
            self.first = self.page_start_through(row);
        }
    }
    fn ascend(&mut self) {
        if let Some((first, selected)) = self.parent_cursors.pop() {
            self.scroll_remainder = 0.;
            self.levels.pop();
            self.semantic_level = self.semantic_level.wrapping_add(1);
            self.first = first.min(self.last_page_start());
            self.selected = Some(selected);
            self.reveal(selected);
            self.pointer_selection = false;
        }
    }
    fn activate(&mut self, keyboard: bool) -> Option<String> {
        let i = self.selected?;
        if let Some(command) = self.item(i).and_then(ContextMenuItem::as_command) {
            return command.enabled.then(|| command.id.to_owned());
        }
        match self.item(i) {
            Some(ContextMenuItem::Submenu { items, .. }) => {
                let children = items.clone();
                self.scroll_remainder = 0.;
                self.parent_cursors.push((self.first, i));
                self.levels.push(children);
                self.semantic_level = self.semantic_level.wrapping_add(1);
                self.first = 0;
                self.selected = None;
                if keyboard {
                    self.step(true);
                }
            }
            None => self.ascend(),
            _ => {}
        }
        None
    }

    fn key(&mut self, key: &Key, repeat: bool) -> PopupKeyResult {
        self.scroll_remainder = 0.;
        match key {
            Key::Named(NamedKey::Escape) if !repeat => {
                if self.back() == 0 {
                    return PopupKeyResult::Dismiss;
                }
                self.ascend();
            }
            Key::Named(NamedKey::ArrowUp) => self.step(false),
            Key::Named(NamedKey::ArrowDown) => self.step(true),
            Key::Named(edge @ (NamedKey::Home | NamedKey::End)) => {
                self.selected = None;
                self.step(*edge == NamedKey::Home);
            }
            Key::Named(horizontal @ (NamedKey::ArrowRight | NamedKey::ArrowLeft)) if !repeat => {
                let inward = (*horizontal == NamedKey::ArrowRight) != self.right_to_left;
                if inward {
                    if self.selected.is_some_and(|i| {
                        matches!(self.item(i), Some(ContextMenuItem::Submenu { .. }))
                    }) {
                        self.activate(true);
                    }
                } else {
                    self.ascend();
                }
            }
            key if !repeat
                && (key == &Key::Named(NamedKey::Enter)
                    || matches!(key, Key::Character(value) if value.as_str() == " ")) =>
            {
                if let Some(command) = self.activate(true) {
                    return PopupKeyResult::Select(command);
                }
            }
            _ => {}
        }
        PopupKeyResult::KeepOpen
    }
    fn draw(
        &self,
        scene: &mut plico_renderer::Scene,
        text: &mut plico_renderer::TextContext,
        scale: f64,
        height: f64,
        dark: bool,
    ) -> Color {
        let transform = Affine::scale(scale);
        // MyGO internal/windows/menudraw.go, fluentPalette and MenuFlyoutItem metrics.

        let (back, plate, ink, muted, line, border) = if dark {
            (44, 56, 255, 120, 61, 65)
        } else {
            (249, 240, 26, 159, 234, 224)
        };
        let gray = |v| Color::from_rgb8(v, v, v);
        let width = f64::from(self.width);

        let panel = Rect::new(
            0.5 / scale,
            0.5 / scale,
            width - 0.5 / scale,
            height - 0.5 / scale,
        )
        .to_rounded_rect(f64::from(PANEL_RADIUS));
        scene.stroke(
            &Stroke::new(1. / scale),
            transform,
            gray(border),
            None,
            &panel,
        );
        let marks = has_mark_column(self.levels.last().unwrap());
        let mut bottom = f64::from(PAD);
        for row in self.visible_rows() {
            let top = bottom;
            bottom += f64::from(height_of(self.item(row)));
            let center = (top + bottom) * 0.5;
            let enabled = self.enabled(row);
            let (label, mark_state, submenu, back_row, subtitle, shortcut) = match self.item(row) {
                Some(ContextMenuItem::Separator) => {
                    scene.fill(
                        Fill::NonZero,
                        transform,
                        gray(line),
                        None,
                        &Rect::new(4., center.floor(), width - 4., center.floor() + 1. / scale),
                    );
                    continue;
                }
                Some(ContextMenuItem::Submenu { label, .. }) => {
                    (label.clone(), MenuMark::None, true, false, None, None)
                }
                Some(item) => {
                    let command = item.as_command().expect("menu command");
                    let subtitle = command.details.and_then(|details| details.subtitle.clone());
                    let shortcut = command
                        .details
                        .and_then(|details| details.shortcut.as_ref())
                        .map(|shortcut| shortcut.label.clone());
                    (
                        command.label.to_owned(),
                        command.mark,
                        false,
                        false,
                        subtitle,
                        shortcut,
                    )
                }
                None => ("Back".into(), MenuMark::None, false, true, None, None),
            };
            if self.selected == Some(row) {
                scene.fill(
                    Fill::NonZero,
                    transform,
                    gray(plate),
                    None,
                    &Rect::new(4., top + 2., width - 4., bottom - 2.).to_rounded_rect(4.),
                );
            }
            let mut mark = BezPath::new();
            let inline = |x| if self.right_to_left { width - x } else { x };
            if mark_state == MenuMark::Radio(true) {
                scene.fill(
                    Fill::NonZero,
                    transform,
                    gray(if enabled { ink } else { muted }),
                    None,
                    &kurbo::Circle::new((inline(TEXT_INSET + 6.), center), 2.),
                );
            } else if mark_state.checked() {
                let x = if self.right_to_left {
                    width - TEXT_INSET - 12.
                } else {
                    TEXT_INSET
                };
                mark.move_to((x + 1., center));
                mark.line_to((x + 4., center + 3.));
                mark.line_to((x + 11., center - 4.));
            } else if submenu || back_row {
                let x = if submenu {
                    width - TEXT_INSET - 7.
                } else {
                    TEXT_INSET + 7.
                };
                let dx = if submenu { 4. } else { -4. };
                mark.move_to((inline(x), center - 4.));
                mark.line_to((inline(x + dx), center));
                mark.line_to((inline(x), center + 4.));
            }
            scene.stroke(&Stroke::new(1.5), transform, gray(ink), None, &mark);
            let start = TEXT_INSET + if marks || back_row { MARK_COLUMN } else { 0. };
            let room = width - start - TEXT_INSET - if submenu { 20. } else { 0. };

            let shortcut = shortcut
                .as_deref()
                .map(|label| label_layout(text, label, 13., muted, Some(room * 0.5)));
            let title_room = room
                - shortcut
                    .as_ref()
                    .map_or(0., |layout| SHORTCUT_GAP + f64::from(layout.width()));
            let title = label_layout(
                text,
                &label,
                14.,
                if enabled { ink } else { muted },
                Some(title_room),
            );
            let subtitle = subtitle
                .as_deref()
                .map(|label| label_layout(text, label, 13., muted, Some(title_room)));
            let subtitle_height = subtitle
                .as_ref()
                .map_or(0., |layout| f64::from(layout.height()));
            let title_top = center - (f64::from(title.height()) + subtitle_height) * 0.5;
            for (layout, x, y) in std::iter::once((title.clone(), start, title_top))
                .chain(
                    subtitle
                        .into_iter()
                        .map(|layout| (layout, start, title_top + f64::from(title.height()))),
                )
                .chain(shortcut.into_iter().map(|layout| {
                    let x = width - TEXT_INSET - f64::from(layout.width());
                    let y = center - f64::from(layout.height()) * 0.5;
                    (layout, x, y)
                }))
            {
                let x = if self.right_to_left {
                    inline(x) - f64::from(layout.width())
                } else {
                    x
                };
                let glyphs = layout.scene(text);
                scene.append_scene((*glyphs).clone(), transform * Affine::translate((x, y)));
            }
        }
        gray(back)
    }
}
impl Popup {
    fn paint(&mut self) {
        self.shell.sync_surface_size();
        self.shell.scene_mut().reset();
        let scale = self.shell.scale_factor();

        #[cfg(target_os = "linux")]
        if let Some(shape) = &mut self.x11_shape {
            shape.update(self.shell.window().surface_size(), scale);
        }
        let dark = self.owner.theme() == Some(winit::window::Theme::Dark);
        let size = self.shell.window().surface_size();
        let logical = size.to_logical::<u32>(scale);
        self.model.set_viewport(logical.width, logical.height);
        let height = f64::from(size.height) / scale;
        let back = self.model.draw(
            &mut self.shell.scene,
            &mut self.shell.tcx,
            scale,
            height,
            dark,
        );
        #[cfg(target_os = "linux")]
        let clear = if self.x11_shape.is_none() {
            crate::window_frame::clip_window_frame(
                self.shell.scene_mut(),
                [size.width, size.height],
                f64::from(PANEL_RADIUS) * scale,
                back,
            )
        } else {
            back
        };
        #[cfg(target_os = "windows")]
        let clear = self.shell.prepare_window_frame(back);
        self.shell.present(clear);
        if std::mem::take(&mut self.first_frame) {
            self.shell.window().focus_window();
        }
    }
}

enum PopupKeyResult {
    KeepOpen,
    Select(String),
    Dismiss,
}

impl MultiWindowApp {
    pub(super) fn poll_popup_focus(&mut self, now: Instant) -> Option<Instant> {
        let popup = self.popup.as_mut()?;
        let deadline = popup.focus_loss_deadline?;
        if now < deadline {
            return Some(deadline);
        }
        popup.focus_loss_deadline = None;
        if !popup.owner.has_focus() && !popup.shell.window().has_focus() {
            self.dismiss_popup(None, false);
        }
        None
    }

    pub(super) fn dismiss_popup(&mut self, value: Option<String>, focus: bool) {
        let Some(popup) = self.popup.take() else {
            return;
        };
        let Popup {
            requester,
            id,
            owner,
            mut shell,
            ..
        } = popup;
        shell.accessibility.set_focus(false);
        drop(shell);
        if focus && !owner.has_focus() {
            owner.focus_window();
        }
        if let Some(shell) = self
            .windows
            .get_mut(&owner.id())
            .and_then(|app| app.state.as_mut())
        {
            shell.accessibility.set_focus(owner.has_focus());
        }
        if let Some(app) = find_window_by_key(self.windows.values_mut(), requester)
            .or_else(|| self.hidden_windows.get_mut(&requester))
        {
            app.complete_menu(id, crate::EffectResult::ContextMenuSelection(value));
        }
    }
    pub(super) fn popup_event(&mut self, id: WindowId, event: &WindowEvent) -> bool {
        let Some(p) = &mut self.popup else {
            return false;
        };
        let is_popup = id == p.shell.window().id();
        let is_owner = id == p.owner.id();
        if is_popup || is_owner {
            match event {
                // Some compositors retain keyboard focus in the owner. Both
                // delivery paths must take part in the same menu tracking.
                WindowEvent::KeyboardInput {
                    event,
                    is_synthetic,
                    ..
                } => {
                    if event.state == ElementState::Pressed && !is_synthetic {
                        match p.key(&event.logical_key, event.repeat) {
                            PopupKeyResult::Dismiss => self.dismiss_popup(None, true),
                            PopupKeyResult::Select(value) => self.dismiss_popup(Some(value), true),
                            _ => p.shell.window().request_redraw(),
                        }
                    }
                    return true;
                }
                WindowEvent::Ime(_) => return true,
                _ => {}
            }
        }
        if !is_popup {
            if is_owner {
                match event {
                    // The owner can blur before the popup receives its focus
                    // event. Check both windows once the transfer has settled.
                    WindowEvent::Focused(false) if !p.focused => {
                        p.focus_loss_deadline = Some(Instant::now() + Duration::from_millis(40));
                    }
                    WindowEvent::Focused(true) => {
                        p.focus_loss_deadline = None;
                        p.shell.accessibility.set_focus(true);
                    }
                    _ => {}
                }
            }
            if matches!(
                event,
                WindowEvent::PointerButton {
                    state: ElementState::Pressed,
                    ..
                }
            ) {
                self.dismiss_popup(None, false);
                return true;
            }
            if matches!(event, WindowEvent::Focused(true)) && !is_owner
                || is_owner && matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed)
            {
                self.dismiss_popup(None, false);
            }
            return false;
        }
        let mut selection = None;
        match event {
            WindowEvent::RedrawRequested => {
                if let Some(command) = p.accessibility_actions() {
                    self.dismiss_popup(Some(command), true);
                    return true;
                }
                p.paint();
                p.publish_accessibility();
                return true;
            }
            WindowEvent::Focused(true) => {
                p.focused = true;
                p.focus_loss_deadline = None;
                p.shell.accessibility.set_focus(true);
                return true;
            }
            WindowEvent::Focused(false) if !p.focused => return true,
            WindowEvent::Focused(false) | WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.dismiss_popup(None, false);
                return true;
            }
            WindowEvent::PointerMoved { position, .. } => p.point(*position),
            WindowEvent::PointerLeft { .. } if p.pointer_selection => p.selected = None,
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button,
                position,
                ..
            } if pointer_button(button) == PointerButton::Primary => {
                p.point(*position);
                selection = p.activate(false);
            }
            WindowEvent::MouseWheel { delta, phase, .. } => {
                let rows = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -f64::from(*y),
                    MouseScrollDelta::PixelDelta(d) => {
                        -d.y / p.shell.scale_factor() / f64::from(ROW)
                    }
                    _ => return true,
                };
                if !p.scroll(rows, gesture_phase(*phase)) {
                    return true;
                }
            }
            WindowEvent::Moved(_)
            | WindowEvent::SurfaceResized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {}
            _ => return true,
        }
        if selection.is_some() {
            self.dismiss_popup(selection, true);
        } else {
            p.shell.window().request_redraw();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{ContextMenuCommand, MenuShortcut};

    #[test]
    fn annotated_items_reserve_room_for_subtitles_and_shortcuts() {
        let mut text = plico_renderer::TextContext::new();
        let command = ContextMenuCommand::new("render", "Render")
            .subtitle("Preserve editable text and vector drawings")
            .shortcut(MenuShortcut {
                label: "Ctrl+Shift+R".into(),
                key: Some("r".into()),
                control: true,
                shift: true,
                alt: false,
                meta: false,
            });
        let width_without_shortcut = dimensions(
            &mut text,
            &[ContextMenuCommand::new("render", "Render")
                .subtitle("Preserve editable text and vector drawings")
                .into()],
            false,
        )
        .0;
        let (width, height) = dimensions(&mut text, &[command.into()], false);
        assert!(width > width_without_shortcut);
        assert_eq!(height, ROW + SUBTITLE_HEIGHT + 2 * PAD);

        let layout = label_layout(
            &mut text,
            "Preserve editable text and vector drawings",
            13.,
            0,
            Some(90.),
        );
        assert!(layout.width() <= 90.);
        assert!(layout.is_single_line());
    }

    #[test]
    fn flyout_measures_compact_rules_and_the_largest_level() {
        let mut text = plico_renderer::TextContext::new();
        let action = ContextMenuItem::Item {
            label: "Copy".into(),
            id: "copy".into(),
            checked: false,
            enabled: true,
        };
        let level = vec![action.clone(), ContextMenuItem::Separator, action];
        assert_eq!(dimensions(&mut text, &level, false), (160, 77));
        let submenu = ContextMenuItem::Submenu {
            label: "View".into(),
            items: level,
        };
        assert_eq!(dimensions(&mut text, &[submenu], false), (160, 109));
    }

    #[test]
    fn constrained_menu_scrolls_and_reveals_rows_using_the_available_height() {
        let item = |id: &str| ContextMenuItem::Item {
            label: id.into(),
            id: id.into(),
            checked: false,
            enabled: true,
        };
        let request = crate::ContextMenuRequest {
            window_id: crate::initial_window_resource_key(0),
            position: None,
            right_to_left: false,
            keyboard_focus: None,
            items: vec![
                item("First"),
                ContextMenuItem::Separator,
                item("Second"),
                item("Last"),
            ],
        };
        let mut menu = Menu::new(&request, 180, 120);
        menu.set_viewport(160, 48);
        assert_eq!(menu.visible_rows(), 0..2);
        assert!(!menu.scroll(0.5, GesturePhase::Changed));
        assert_eq!(menu.visible_rows(), 0..2);
        assert!(menu.scroll(0.5, GesturePhase::Changed));
        assert_eq!(menu.visible_rows(), 1..3);
        assert!(menu.scroll(1., GesturePhase::Changed));
        assert_eq!(menu.visible_rows(), 2..3);
        assert!(!menu.scroll(0.75, GesturePhase::Started));
        assert!(!menu.scroll(0., GesturePhase::Cancelled));
        assert!(!menu.scroll(0.5, GesturePhase::Started));
        assert_eq!(menu.visible_rows(), 2..3);
        menu.point(LogicalPosition::new(30., 40.));
        assert_eq!(menu.selected, None, "incomplete rows have no hit target");
        menu.key(&Key::Named(NamedKey::End), false);
        assert_eq!(menu.selected, Some(3));
        assert_eq!(menu.visible_rows(), 3..4);
        let snapshot = menu.snapshot([160., 48.]);
        let bounds = |label| {
            snapshot
                .nodes
                .iter()
                .find(|node| node.label.as_deref() == Some(label))
                .unwrap()
                .bounds
        };
        assert_eq!(bounds("Second"), [0.; 4]);
        assert_ne!(bounds("Last"), [0.; 4]);
        assert!(matches!(
            menu.key(&Key::Named(NamedKey::Enter), false),
            PopupKeyResult::Select(id) if id == "Last"
        ));
    }
}

#[cfg(target_os = "linux")]
mod x11_shape {
    use super::*;
    use x11rb::{
        protocol::{
            shape::{ConnectionExt, SK, SO},
            xproto::{ClipOrdering, Rectangle},
        },
        rust_connection::RustConnection,
    };

    pub(super) struct PopupShape {
        connection: RustConnection,
        window: u32,
        applied: Option<(PhysicalSize<u32>, u32)>,
    }
    impl PopupShape {
        pub(super) fn new(window: &dyn Window) -> Result<Option<Self>, String> {
            let id = match window.window_handle().map_err(|e| e.to_string())?.as_raw() {
                RawWindowHandle::Xlib(h) => h.window as u32,
                RawWindowHandle::Xcb(h) => h.window.get(),
                _ => return Ok(None),
            };
            let (connection, _) = x11rb::connect(None).map_err(|e| e.to_string())?;
            let mut shape = Self {
                connection,
                window: id,
                applied: None,
            };
            shape.update(window.surface_size(), window.scale_factor());
            Ok(Some(shape))
        }
        pub(super) fn update(&mut self, size: PhysicalSize<u32>, scale: f64) {
            let radius = (f64::from(PANEL_RADIUS) * scale).round() as u32;
            if self.applied == Some((size, radius)) {
                return;
            }
            let rects = rounded_region(size, radius);
            match self.connection.shape_rectangles(
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::Y_SORTED,
                self.window,
                0,
                0,
                &rects,
            ) {
                Ok(cookie) => match cookie.check() {
                    Ok(()) => self.applied = Some((size, radius)),
                    Err(e) => tracing::warn!("could not set popup bounds: {e}"),
                },
                Err(e) => tracing::warn!("could not send popup bounds: {e}"),
            }
        }
    }
    fn rounded_region(size: PhysicalSize<u32>, radius: u32) -> Vec<Rectangle> {
        let w = size.width.min(i16::MAX as u32) as u16;
        let h = size.height.min(i16::MAX as u32) as u16;
        let r = radius.min(u32::from(w.min(h) / 2)) as u16;
        let mut bands = Vec::<Rectangle>::new();
        for y in 0..h {
            let edge = y.min(h - 1 - y);
            let inset = if edge < r {
                let r = f64::from(r);
                let dy = r - f64::from(edge) - 0.5;
                (r - (r * r - dy * dy).sqrt()).round() as u16
            } else {
                0
            };
            if let Some(last) = bands.last_mut()
                && last.x == inset as i16
            {
                last.height += 1;
            } else {
                bands.push(Rectangle {
                    x: inset as i16,
                    y: y as i16,
                    width: w - 2 * inset,
                    height: 1,
                });
            }
        }
        bands
    }
}
