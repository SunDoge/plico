//! Composed controls use the same public API as application components.
use crate::{Key, Layout, WidgetRole, icons, prelude::*};

/// A noninteractive status label. Color follows the current theme.
#[component]
pub fn badge(cx: &mut UiContext, label: &str) {
    let m = cx.theme().metrics;
    let vertical = cx.inherited.layout.flex_direction.map_or_else(
        || {
            cx.engine.node(cx.parent).is_none_or(|parent| {
                !matches!(parent.kind, crate::Kind::Row | crate::Kind::ButtonBase)
            })
        },
        |direction| {
            matches!(
                direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        },
    );
    let badge = text(cx, label)
        .font_size(m.font_size.saturating_sub(2))
        .padding_x(m.spacing as f32 * 1.5)
        .padding_y(0)
        .no_wrap()
        .radius(999.)
        .shrink(0.)
        .background(Color::Foreground)
        .background_alpha(0.1);
    if vertical {
        badge.align_self(Align::Start);
    }
}

/// A titled content panel: the card container repeated across applications
/// (sidebar sections, metric groups, inspector cards). Padding, gap, radius
/// and colors derive from the current theme metrics.
pub struct Panel<'u, 'e> {
    layout: Layout<'u, 'e>,
    title: Option<&'u str>,
    description: Option<&'u str>,
    font_size: u16,
}
/// Start a panel with an optional title row above the content.
pub fn panel<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    title: impl Into<Option<&'u str>>,
) -> Panel<'u, 'e> {
    let m = cx.theme().metrics;
    Panel {
        layout: column(cx)
            .padding(m.space(4))
            .gap(m.space(3))
            .radius(f32::from(m.panel_radius()))
            .background(Color::Panel)
            .border(1., Color::Border),
        title: title.into(),
        description: None,
        font_size: m.font_size,
    }
}
impl<'u> Panel<'u, '_> {
    /// Supporting text below the title, using the current theme's body size.
    pub fn description(mut self, description: &'u str) -> Self {
        self.description = Some(description);
        self
    }
}
impl crate::ImplicitKey for Panel<'_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}
impl Panel<'_, '_> {
    /// Override the derived inner padding, in theme space steps.
    pub fn padding(mut self, padding: u16) -> Self {
        self.layout = self.layout.padding(padding);
        self
    }
    /// Panel content under the optional title. The closure's return value is
    /// preserved.
    pub fn children<R>(self, content: impl FnOnce(&mut UiContext) -> R) -> InnerResponse<R> {
        let title = self.title;
        let font_size = self.font_size;
        let description = self.description;
        self.layout.children(|cx| {
            if let Some(title) = title {
                text(cx, title).font_size(font_size).weight(650);
            }
            if let Some(description) = description {
                text(cx, description)
                    .font_size(font_size)
                    .color(Color::Muted);
            }
            content(cx)
        })
    }
}
/// Native `+ |cx| { ... }` children spelling for panels.
impl<F, R> std::ops::Add<F> for Panel<'_, '_>
where
    F: FnOnce(&mut UiContext) -> R,
{
    type Output = InnerResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}

/// A labeled statistic: small muted label, large value, optional muted
/// caption. The card shape repeated across dashboards.
#[component]
pub fn stat(cx: &mut UiContext, label: &str, value: &str, caption: Option<&str>) {
    let m = cx.theme().metrics;
    let _ = panel(cx, None).padding(m.space(3)).children(|cx| {
        text(cx, label)
            .font_size(m.label_size)
            .weight(600)
            .color(Color::Muted);
        text(cx, value).font_size(m.font_size + 12).weight(700);
        if let Some(caption) = caption {
            text(cx, caption)
                .font_size(m.label_size)
                .color(Color::Muted);
        }
    });
}

/// A navigation entry with framework-owned selection, hover and press motion.
/// Add custom children (icons, counts or badges) and disable it like a button.
pub fn nav_entry<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<std::borrow::Cow<'t, str>>,
    selected: bool,
) -> crate::ButtonBase<'u, 'e, 't> {
    nav_entry_with_appearance(cx, label, selected, NavEntryAppearance::Accent)
}

/// Complete color recipes for navigation entries. Prefer one of these over
/// overriding only the background or foreground of [`nav_entry`], which can
/// break the selected-state contrast contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavEntryAppearance {
    /// Strong selection using the theme accent and its paired foreground.
    #[default]
    Accent,
    /// Subtle tinted selection for dense source lists and sidebars.
    Quiet,
}

/// A navigation entry using one coherent appearance recipe for every state.
pub fn nav_entry_with_appearance<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<std::borrow::Cow<'t, str>>,
    selected: bool,
    appearance: NavEntryAppearance,
) -> crate::ButtonBase<'u, 'e, 't> {
    let m = cx.theme().metrics;
    // Sections are composition containers, not separate sidebar focus scopes.
    let mut owner = cx.parent;
    let mut cursor = cx.parent;
    while let Some(node) = cx.engine.nodes.get(cursor) {
        if node.style.role == Some(crate::WidgetRole::Tree) {
            owner = cursor;
            break;
        }
        if cursor == cx.engine.root {
            break;
        }
        cursor = node.identity.parent;
    }
    let focused = cx
        .engine
        .nodes
        .get(owner)
        .is_some_and(|node| cx.engine.visible_focus_within(node.identity));
    let control = button_base(cx, label)
        .width_percent(100.)
        .padding_x(m.space(2))
        .padding_y(m.spacing as f32 * 1.5)
        .min_height(m.control_height as f32)
        .radius(m.radius as f32)
        .selected(selected)
        .transition(m.interaction_ms)
        .gap(m.space(2));
    if selected && appearance == NavEntryAppearance::Accent {
        let face = if focused {
            Color::Accent
        } else {
            Color::ControlPressed
        };
        control
            .background(face)
            .hover_background(face)
            .pressed_background(face)
            .color(if focused {
                Color::OnAccent
            } else {
                Color::Foreground
            })
    } else if selected {
        control
            .background(Color::Selection)
            .hover_background(Color::Selection)
            .pressed_background(Color::ControlPressed)
            .color(Color::Accent)
    } else {
        control
            .hover_background(Color::ControlHover)
            .pressed_background(Color::ControlPressed)
            .color(Color::Foreground)
    }
}

/// A sidebar navigation entry bound to a [`crate::Router`]-owned route.
/// Selected state colors follow the theme; the icon is optional. The
/// declaration site owns the navigation call on [`Response::clicked`].
#[component]
pub fn nav_item(
    cx: &mut UiContext,
    label: &str,
    selected: bool,
    icon: Option<&crate::SvgAsset>,
) -> Response {
    let m = cx.theme().metrics;
    nav_entry(cx, label, selected)
        .children(|cx| {
            if let Some(icon) = icon {
                crate::widgets::icon(cx, icon);
            }
            text(cx, label)
                .width(0.)
                .grow(1.)
                .min_width(0.)
                .weight(if selected { 600 } else { 400 })
                .font_size(m.font_size)
                .ellipsis(true);
        })
        .response
}

/// Render one sidebar entry per route, in declaration order. Each entry is
/// keyed by the route's stable ID, shows its label and optional icon, and
/// navigates on click; the current route renders selected. Routes enumerate
/// themselves via `#[derive(Route)]`'s `ALL`, so adding a variant updates the
/// menu, the IDs and the labels in one place.
///
/// ```ignore
/// #[derive(Clone, Copy, Route)]
/// enum Page { Workspace, Settings }
/// nav_menu(ui, &mut self.router);
/// ```
#[component]
pub fn nav_menu<Route: crate::Route + Copy + Eq>(
    cx: &mut UiContext,
    router: &mut crate::Router<Route>,
) {
    let current = router.current();
    let mut next = current;
    for &route in router.targets() {
        cx.keyed(route.id(), |cx| {
            let label = cx.tr(route.id(), route.label());
            if nav_item(cx, &label, current == route, route.icon()).clicked() {
                next = route;
            }
        });
    }
    router.go(next);
}

/// A bordered box of collapsible sections (MyGO `Accordion`): each item opens
/// and closes on its own, and `collapsible` is the item (MyGO `AccordionItem`).
///
/// Headers retain ordinary Tab/Enter/Space behavior. While one is focused,
/// Up/Down/Home/End traverse the accordion's visible headers and clamp at its
/// ends, matching MyGO's group keyboard handling.
///
/// ```text
/// accordion(cx, |cx| {
///     collapsible(cx, "General", general_open, |cx| general(cx));
///     collapsible(cx, "Privacy", privacy_open, |cx| privacy(cx));
/// });
/// ```
pub fn accordion(cx: &mut UiContext, content: impl FnOnce(&mut UiContext)) {
    let m = cx.theme().metrics;
    column(cx)
        .width_percent(100.)
        .focus_group(FocusAxis::Vertical)
        .accordion_items()
        .radius(m.radius as f32)
        .clip(true)
        .border(1., Color::Border)
        .children(|cx| content(cx));
}

/// A horizontal divider that stretches to the available width.
#[component]
pub fn separator(cx: &mut UiContext) {
    let _ = column(cx)
        .height(1.)
        .width_percent(100.)
        .shrink(0.)
        .background(Color::Border)
        .children(|_cx| {});
}

/// A selectable button bound to application-owned state. Repeat in a keyed list
/// for dynamic choices. This is a button with selected state, not a radio role.
#[component]
pub fn choice<T: PartialEq>(
    cx: &mut UiContext,
    label: &str,
    selected: &mut T,
    value: T,
) -> Response {
    let m = cx.theme().metrics;
    let on = *selected == value;
    let response = button_base(cx, label)
        .selected(on)
        .min_height(m.control_height as f32)
        .padding_x(m.space(3))
        .padding_y(m.space(1))
        .radius(m.radius as f32)
        .background(if on { Color::Selection } else { Color::Control })
        .color(if on { Color::Accent } else { Color::Foreground })
        .motion(Motion::Quick)
        .align(Align::Center)
        .justify(Justify::Center)
        .children(|cx| {
            text(cx, label).weight(if on { 600 } else { 400 });
        })
        .response;
    if response.clicked() {
        *selected = value;
    }
    response
}

#[derive(Clone, Copy, Default, PartialEq)]
struct CollapsibleMeasure {
    height: f32,
}

fn disclosure_icon(cx: &mut UiContext, progress: f32, accordion: bool) {
    let progress = progress.clamp(0., 1.);
    let (closed, opened) = if accordion {
        (&icons::CHEVRON_DOWN, &super::indicators::CHEVRON_UP)
    } else {
        (&icons::CHEVRON_RIGHT, &icons::CHEVRON_DOWN)
    };
    column(cx)
        .position(crate::Position::Relative)
        .width(14.)
        .height(14.)
        .shrink(0.)
        .semantic_hidden(true)
        .children(|cx| {
            column(cx)
                .absolute(0., 0.)
                .width(14.)
                .height(14.)
                .align(Align::Center)
                .justify(Justify::Center)
                .opacity(1. - progress)
                .scale(1. - progress * 0.15, 1. - progress * 0.15)
                .children(|cx| {
                    icon(cx, closed).size(14., 14.);
                });
            column(cx)
                .absolute(0., 0.)
                .width(14.)
                .height(14.)
                .align(Align::Center)
                .justify(Justify::Center)
                .opacity(progress)
                .scale(0.85 + progress * 0.15, 0.85 + progress * 0.15)
                .children(|cx| {
                    icon(cx, opened).size(14., 14.);
                });
        });
}

/// A disclosure with application-owned open state. Like MyGO, the indicator
/// crossfades and the clipped panel grows or shrinks over 200ms. Closing keeps
/// the content mounted (but disabled and hidden from semantics) until the exit
/// reaches zero; reduced motion mounts or unmounts it immediately.
#[component]
pub fn collapsible<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> Option<R> {
    let m = cx.theme().metrics;
    let accordion = cx.accordion_items;
    let separated = accordion && cx.accordion_index > 0;
    if accordion {
        cx.accordion_index += 1;
    }
    let reduced_motion = cx.display_preferences().reduce_motion;
    let progress = cx.animate(
        "collapsible.open",
        f32::from(*open),
        std::time::Duration::from_millis(200),
    );
    let measured = cx.state(CollapsibleMeasure::default);
    column(cx)
        .children(|cx| {
            if separated {
                column(cx)
                    .width_percent(100.)
                    .height(1.)
                    .background(Color::Border)
                    .children(|_cx| {});
            }
            let trigger = button_base(cx, label)
                .expanded(*open)
                .min_height(0.)
                .gap(m.space(if accordion { 2 } else { 1 }))
                .padding_y(m.spacing as f32 * if accordion { 2.5 } else { 1. })
                .padding_left(m.spacing as f32 * if accordion { 3. } else { 0.5 })
                .padding_right(m.space(if accordion { 3 } else { 2 }))
                .align_self(if accordion {
                    Align::Stretch
                } else {
                    Align::Start
                })
                .radius(if accordion { 0. } else { m.radius as f32 })
                .hover_background(Color::ControlHover)
                .pressed_background(Color::ControlPressed)
                .align(Align::Center)
                .motion(Motion::Quick);
            let response = trigger
                .children(|cx| {
                    if !accordion {
                        disclosure_icon(cx, progress, false);
                    }
                    let title = text(cx, label).weight(if accordion { 500 } else { 400 });
                    if accordion {
                        title.grow(1.);
                        disclosure_icon(cx, progress, true);
                    }
                })
                .response;
            if response.clicked() {
                *open = !*open;
                cx.request_rebuild();
            }
            if *open || (!reduced_motion && progress > 0.) {
                let measured_height = measured.get().height;
                // Plico receives intrinsic geometry after the host layout pass.
                // Mount one transparent, unconstrained measurement declaration
                // before starting from zero; Source settles that feedback before
                // presenting. Later frames can keep the inner column in flow and
                // clip it to the animated outer height.
                let measuring = !reduced_motion && *open && measured_height == 0.;
                let panel = column(cx)
                    .position(crate::Position::Relative)
                    .width_percent(100.)
                    .shrink(0.)
                    .clip(true)
                    .opacity(if measuring { 0. } else { 1. });
                let panel = if reduced_motion || measuring {
                    panel
                } else {
                    panel.height(measured_height * progress)
                };
                Some(
                    panel
                        .children(|cx| {
                            column(cx)
                                .width_percent(100.)
                                .shrink(0.)
                                .disabled(!*open)
                                .semantic_hidden(!*open)
                                .padding_top(if accordion { 0. } else { m.space(1) as f32 })
                                .padding_bottom(m.space(if accordion { 3 } else { 1 }))
                                .padding_left(m.spacing as f32 * if accordion { 3. } else { 5.5 })
                                .padding_right(if accordion { m.space(3) as f32 } else { 0. })
                                .gap(m.space(2))
                                .children(|cx| {
                                    if !reduced_motion
                                        && let Some([_, height]) = cx.layout_size()
                                        && height.is_finite()
                                        && height >= 0.
                                    {
                                        measured.set(CollapsibleMeasure { height });
                                    }
                                    content(cx)
                                })
                                .inner
                        })
                        .inner,
                )
            } else {
                None
            }
        })
        .inner
}

/// Styling for a labeled progress bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressOptions {
    /// Fill from the logical end instead of the start.
    pub reverse: bool,
    pub fill: Color,
    pub track: Color,
}

impl Default for ProgressOptions {
    fn default() -> Self {
        Self {
            reverse: false,
            fill: Color::Accent,
            track: Color::Border,
        }
    }
}

/// A labeled progress bar. Finite negative values indicate indeterminate
/// activity. Other values are clamped to 0..=1; non-finite values become zero.
pub fn progress(cx: &mut UiContext, label: &str, fraction: f32) {
    progress_with(cx, label, fraction, ProgressOptions::default());
}

/// A labeled progress bar with explicit colors and fill direction.
pub fn progress_with(cx: &mut UiContext, label: &str, fraction: f32, options: ProgressOptions) {
    progress_impl(cx, label, fraction, options, true);
}

/// A progress track with an accessible name and no visible heading.
pub fn progress_bar(cx: &mut UiContext, label: &str, fraction: f32, options: ProgressOptions) {
    progress_impl(cx, label, fraction, options, false);
}

fn progress_impl(
    cx: &mut UiContext,
    label: &str,
    fraction: f32,
    options: ProgressOptions,
    heading: bool,
) {
    let fraction = if fraction.is_finite() { fraction } else { 0. };
    let fraction = (fraction >= 0.).then_some(fraction.min(1.));
    let direction = cx.inherited.layout.direction;
    let from_right = bar_from_right(direction, options.reverse);
    let metrics = cx.theme().metrics;
    let height = f32::from(metrics.spacing.max(1)) * 1.5;
    let control = column(cx).gap(metrics.space(1));
    let control = if let Some(fraction) = fraction {
        control.semantic_range(WidgetRole::ProgressBar, label, 0., 1., f64::from(fraction))
    } else {
        control
            .semantic_role(WidgetRole::ProgressBar)
            .aria_label(label)
    };
    control.children(|cx| {
        if heading {
            bar_heading(cx, label, fraction.map(f64::from), direction);
        }
        bar_track(cx, height, 0., options.track, from_right).children(|cx| {
            if let Some(fraction) = fraction {
                bar_fill(cx, height, fraction, options.fill);
            } else {
                super::indicators::progress_sweep(cx, options.fill, from_right, height);
            }
        });
    });
}

pub(super) fn bar_from_right(direction: Direction, reverse: bool) -> bool {
    (direction == Direction::Rtl) ^ reverse
}

pub(super) fn bar_track<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    height: f32,
    min_width: f32,
    track: Color,
    from_right: bool,
) -> Layout<'u, 'e> {
    row(cx)
        .height(height)
        .min_width(min_width)
        .width_percent(100.)
        .radius(height * 0.5)
        .background(track)
        .clip(true)
        .semantic_hidden(true)
        .justify(if from_right {
            Justify::End
        } else {
            Justify::Start
        })
}

pub(super) fn bar_fill(cx: &mut UiContext, height: f32, fraction: f32, fill: Color) {
    column(cx)
        .width_percent(fraction * 100.)
        .height_percent(100.)
        .radius(height * 0.5)
        .background(fill)
        .end();
}

pub(super) fn bar_heading(
    cx: &mut UiContext,
    label: &str,
    fraction: Option<f64>,
    direction: Direction,
) {
    let metrics = cx.theme().metrics;
    row(cx)
        .gap(metrics.space(2))
        .wrap(true)
        .direction(direction)
        .semantic_hidden(true)
        .children(|cx| {
            text(cx, label)
                .font_size(metrics.label_size)
                .direction(direction)
                .grow(1.);
            if let Some(fraction) = fraction {
                text!(cx, "{:.0}%", fraction * 100.)
                    .font_size(metrics.label_size)
                    .color(Color::Muted);
            }
        });
}
