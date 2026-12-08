//! Immediate modal declarations with portable presence state and host-owned motion.
use crate::ui::{ButtonAppearance, JoinedButtonFace, style_button, style_joined_menu_arrow};
use crate::{Align, Color, Justify, Key, Kind, Motion, Style, UiContext};
use std::borrow::Cow;

static POPUP_NECK: crate::ShaderAsset =
    crate::shader_asset!("../assets/materials/popup_neck.wgsl").read_backdrop();

// MyGO ui/widgets.go, chevron (MIT).
static SELECT_CHEVRON: crate::SvgAsset = crate::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10">
  <path d="M1 3 L5 7 L9 3" fill="none" stroke="currentColor" stroke-width="1.5"/>
</svg>"#,
);

#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ModalState {
    open: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    preview: bool,
    mounted: bool,
    closing_until_ms: Option<u64>,
}
impl ModalState {
    pub fn open(&mut self) {
        self.open = true;
        self.preview = false;
    }
    /// Show an anchored popup for a visual demonstration without an input scope.
    pub fn open_preview(&mut self) {
        self.open = true;
        self.preview = true;
    }
    /// Whether the anchored popup is in its visual-only presentation.
    pub fn is_preview(&self) -> bool {
        self.preview
    }
    pub fn close(&mut self) {
        self.open = false;
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
}
/// Identifies a widget that can anchor a portal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopoverAnchor(pub(crate) u64);

pub struct ModalResponse<R> {
    pub inner: Option<R>,
    dismissed: bool,
}
impl<R> ModalResponse<R> {
    pub const fn dismissed(&self) -> bool {
        self.dismissed
    }
}
pub struct Modal<'u, 'e, 's> {
    ui: &'u mut UiContext<'e>,
    state: &'s mut ModalState,
    key: Key,
    title: Cow<'s, str>,
    width: f32,
    fit_content: bool,
    motion: Motion,
    backdrop: bool,
    escape: bool,
    anchor: Option<u64>,
    keeps_focus: bool,
    panel_role: Option<crate::WidgetRole>,
    direction: Option<crate::Direction>,
    over_anchor: bool,
    attachment: Option<[crate::AttachmentPoint; 2]>,
    edge_margin: Option<f32>,
    attached_origin: bool,
    gap: Option<f32>,
    max_height: Option<f32>,
    panel_padding: Option<f32>,
    header: bool,
    material: Option<crate::LiquidGlass>,
    scrim_opacity: Option<f32>,
}

/// Configures an application-styled dialog or anchored popup.
pub struct ModalBase<'u, 'e, 's> {
    modal: Modal<'u, 'e, 's>,
    panel: Style,
    backdrop: Style,
    pass_through: bool,
    after_anchor: bool,
    context_point: Option<Option<[f32; 2]>>,
}
impl<'e> UiContext<'e> {
    pub(crate) fn modal<'u, 's>(&'u mut self, state: &'s mut ModalState) -> Modal<'u, 'e, 's> {
        let key = self.engine.auto_key(self.parent);
        Modal {
            ui: self,
            state,
            key,
            title: Cow::Borrowed("Dialog"),
            width: 440.,
            fit_content: false,
            motion: Motion::Quick,
            backdrop: true,
            escape: true,
            anchor: None,
            keeps_focus: false,
            panel_role: None,
            direction: None,
            over_anchor: false,
            attachment: None,
            edge_margin: None,
            attached_origin: false,
            gap: None,
            max_height: None,
            panel_padding: None,
            header: true,
            material: None,
            scrim_opacity: None,
        }
    }
    pub(crate) fn input_suggestions<'u, 's>(
        &'u mut self,
        state: &'s mut ModalState,
        anchor: u64,
        width: f32,
    ) -> Modal<'u, 'e, 's> {
        let mut popup = self.modal(state).width(width).motion(Motion::None);
        popup.anchor = Some(anchor);
        popup.keeps_focus = true;
        popup.panel_role = Some(crate::WidgetRole::ListBox);
        popup.max_height = Some(f32::from(popup.ui.theme().metrics.space(70)));
        popup
    }

    /// Create a stable anchor in the current UI scope.
    pub fn popover_anchor(&self, key: impl Into<Key>) -> PopoverAnchor {
        PopoverAnchor(self.anchor_token(key.into()))
    }

    pub(crate) fn anchor_token(&self, key: Key) -> u64 {
        let mut hash = crate::macro_support::StableHasher::new();
        hash.write(b"plico.popover.anchor");
        hash.write_u64(crate::macro_support::key_seed(key));
        hash.write_u64(self.scope);
        let mut ancestor = self.parent;
        while ancestor != self.engine.root {
            let identity = self.engine.nodes.get(ancestor).unwrap().identity;
            hash.write_u64(crate::macro_support::key_seed(identity.key));
            hash.write_u64(identity.scope);
            ancestor = identity.parent;
        }
        hash.finish()
    }
    /// Close the innermost popover containing this declaration.
    pub fn close_popover(&mut self) {
        let mut entity = self.parent;
        while entity != self.engine.root {
            let node = self.engine.nodes.get(entity).unwrap();
            if node.kind == Kind::Overlay {
                if node.style.popup_anchor.is_some() && node.style.modal_open {
                    self.engine.queue_click(entity);
                }
                return;
            }
            entity = node.identity.parent;
        }
    }
    /// Close a menu and its parent menus after command activation.
    pub(crate) fn close_menu(&mut self) {
        let mut entity = self.parent;
        while entity != self.engine.root {
            let node = self.engine.nodes.get(entity).unwrap();
            if node.kind == Kind::Overlay {
                let style = node.style;
                if !style.modal_open || style.popup_anchor.is_none() {
                    return;
                }
                self.engine.queue_click(entity);
                if !style.layout.popup_after_anchor {
                    return;
                }
                let Some(parent) = style
                    .popup_anchor
                    .and_then(|token| self.engine.declared_popup_anchor(token))
                    .and_then(|anchor| self.engine.nodes.get(anchor))
                    .filter(|anchor| anchor.style.layout.menu_on_press)
                    .map(|anchor| anchor.identity.parent)
                else {
                    return;
                };
                entity = parent;
            } else {
                entity = node.identity.parent;
            }
        }
    }

    /// Close the innermost modal containing this declaration.
    pub fn close_modal(&mut self) {
        let mut entity = self.parent;
        while entity != self.engine.root {
            let node = self.engine.nodes.get(entity).unwrap();
            if node.kind == Kind::Overlay {
                if node.style.modal_open {
                    self.engine.queue_click(entity);
                }
                return;
            }
            entity = node.identity.parent;
        }
    }
}
impl<'s> crate::ImplicitKey for Modal<'_, '_, 's> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}
impl<'u, 'e, 's> Modal<'u, 'e, 's> {
    pub fn title(mut self, title: impl Into<Cow<'s, str>>) -> Self {
        self.title = title.into();
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }
    pub(crate) fn bare(self) -> ModalBase<'u, 'e, 's> {
        ModalBase {
            modal: self.header(false).motion(Motion::None),
            panel: Style::default(),
            backdrop: Style::default(),
            pass_through: false,
            after_anchor: false,
            context_point: None,
        }
    }

    pub(crate) fn bare_anchored(
        mut self,
        anchor: PopoverAnchor,
        pass_through: bool,
    ) -> ModalBase<'u, 'e, 's> {
        self.gap = Some(0.);
        ModalBase {
            pass_through,
            ..self.anchored(anchor.0).bare()
        }
    }

    pub(crate) fn anchored(mut self, anchor: u64) -> Self {
        self.anchor = Some(anchor);
        self
    }
    pub(crate) fn panel_padding(mut self, padding: f32) -> Self {
        self.panel_padding = Some(padding);
        self
    }
    pub fn dismiss_on_backdrop(mut self, enabled: bool) -> Self {
        self.backdrop = enabled;
        self
    }
    pub fn dismiss_on_escape(mut self, enabled: bool) -> Self {
        self.escape = enabled;
        self
    }
    /// Show the title row and its close button. Alerts turn it off and put the
    /// title and message in their own content.
    pub fn header(mut self, enabled: bool) -> Self {
        self.header = enabled;
        self
    }
    /// The semantic role of the dialog panel, such as an alert dialog.
    pub(crate) fn panel_role(mut self, role: crate::WidgetRole) -> Self {
        self.panel_role = Some(role);
        self
    }
    /// Scene-backed glass with the dialog's own fixed background, rounded rim
    /// and overlay shadows. Scrolling affects content, not the glass surface.
    pub fn material(mut self, material: crate::LiquidGlass) -> Self {
        self.material = Some(material);
        self
    }
    /// Override the dimming behind a modal. Glass defaults to 18%, opaque to 38%.
    pub fn scrim_opacity(mut self, opacity: f32) -> Self {
        self.scrim_opacity = opacity.is_finite().then(|| opacity.clamp(0., 1.));
        self
    }
    pub fn children<R>(self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> ModalResponse<R> {
        self.show(None, build)
    }

    fn show<R>(
        self,
        bare: Option<BareOverlay>,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> ModalResponse<R> {
        let mut build = Some(build);
        let mut inner = None;
        let dismissed = self.show_erased(bare, &mut |cx| {
            inner = Some(build.take().expect("modal children run at most once")(cx));
        });
        ModalResponse { inner, dismissed }
    }

    // Share portal, focus, and animation setup across modal body closure types.
    #[inline(never)]
    fn show_erased(
        self,
        bare: Option<BareOverlay>,
        build: &mut dyn FnMut(&mut UiContext<'_>),
    ) -> bool {
        let Self {
            ui,
            state,
            key,
            title,
            width,
            fit_content,
            motion,
            backdrop,
            escape,
            anchor,
            keeps_focus,
            panel_role,
            direction,
            over_anchor,
            attachment,
            edge_margin,
            attached_origin,
            gap,
            max_height,
            panel_padding,
            header,
            material,
            scrim_opacity,
        } = self;
        let bare_panel = bare.as_ref().map(|bare| bare.panel);
        let bare_scrim = bare.as_ref().map(|bare| bare.backdrop);
        let direction = direction.unwrap_or_else(|| {
            if bare_panel.is_some_and(|panel| panel.layout.direction == crate::Direction::Rtl) {
                crate::Direction::Rtl
            } else {
                ui.inherited.layout.direction
            }
        });
        let preferences = ui.display_preferences();
        let material = material.map(|material| material.follow_preferences(preferences));
        let motion = if preferences.reduce_motion
            || material.is_some_and(|material| material.reduce_motion)
        {
            Motion::None
        } else {
            motion
        };
        let animate_list = anchor.is_some()
            && (over_anchor
                || matches!(
                    panel_role,
                    Some(crate::WidgetRole::Menu | crate::WidgetRole::ListBox)
                ))
            && material.is_some_and(|glass| glass.enabled)
            && motion != Motion::None;
        let animate_morph = animate_list && over_anchor;
        let now = ui.now().as_millis().min(u64::MAX as u128) as u64;
        if ui.inherited.disabled {
            state.close();
            state.mounted = false;
            state.closing_until_ms = None;
        }
        if state.open {
            state.mounted = true;
            state.closing_until_ms = None;
        } else if state.mounted {
            let until = *state.closing_until_ms.get_or_insert_with(|| {
                now.saturating_add(if animate_list {
                    if over_anchor { 700 } else { 348 }
                } else {
                    u64::from(motion.duration_ms())
                })
            });
            if now >= until {
                state.mounted = false;
                state.closing_until_ms = None;
            }
        }
        let glass_popup = anchor.is_some() && material.is_some_and(|glass| glass.enabled);
        let liquid_list = material.is_some()
            && (over_anchor
                || matches!(
                    panel_role,
                    Some(crate::WidgetRole::Menu | crate::WidgetRole::ListBox)
                ));
        let over_center = anchor.is_some() && over_anchor;
        let opening = if glass_popup && !animate_list && motion != Motion::None {
            ui.keyed(key, |cx| {
                cx.animate(
                    "glass-popup-opening",
                    f32::from(state.open),
                    std::time::Duration::from_millis(u64::from(motion.duration_ms())),
                )
            })
        } else {
            1.
        };
        if !state.mounted {
            state.preview = false;
            return false;
        }
        // Hash logical ancestry, never arena handles: identity survives replay/reload.
        let mut hash = crate::macro_support::StableHasher::new();
        hash.write(b"plico.modal.portal");
        hash.write_u64(ui.scope);
        let mut ancestor = ui.parent;
        while ancestor != ui.engine.root {
            let identity = ui.engine.nodes.get(ancestor).unwrap().identity;
            hash.write_u64(crate::macro_support::key_seed(identity.key));
            hash.write_u64(identity.scope);
            ancestor = identity.parent;
        }
        let scope = hash.finish();
        let style = Style {
            overlay: true,
            layout: crate::LayoutStyle {
                direction,
                popup_gap: gap,
                popup_attachment: attachment,
                popup_edge_margin: edge_margin,
                popup_attached_origin: attached_origin,
                popup_pass_through: bare.as_ref().is_some_and(|bare| bare.pass_through),
                popup_after_anchor: bare.as_ref().is_some_and(|bare| bare.after_anchor),
                drawn_context_panel: bare
                    .as_ref()
                    .is_some_and(|bare| bare.context_point.is_some()),
                popup_point: bare.as_ref().and_then(|bare| bare.context_point.flatten()),
                ..Default::default()
            },
            popup_anchor: anchor,
            popup_keeps_focus: keeps_focus,
            popup_preview: anchor.is_some() && state.preview,
            // Exit and preview frames paint without publishing interactive content.
            semantic_hidden: !state.open || (anchor.is_some() && state.preview),
            liquid_popup: liquid_list,
            popup_over_anchor: over_center,
            popup_motion: animate_list,
            modal_open: state.open,
            dismiss_on_backdrop: backdrop,
            dismiss_on_escape: escape,
            presence_until_ms: state.closing_until_ms,
            opacity: if state.open || animate_list { 1. } else { 0. },
            transition_ms: motion.duration_ms(),
            font_size: ui.theme().metrics.font_size,
            padding: if anchor.is_some() || bare_panel.is_some() {
                0.
            } else {
                20.
            },
            align: Some(Align::Center),
            justify: Some(Justify::Center),
            ..Default::default()
        };
        let root = ui.engine.root;
        let mut portal = UiContext {
            engine: ui.engine,
            localizer: ui.localizer,
            mobile_look: ui.mobile_look,
            parent: root,
            scope,
            next_hook: 0,
            inherited: Default::default(),
            in_button: false,
            button_context: crate::ui::ButtonContext::Ordinary,
            menu_columns: Default::default(),
            accordion_items: false,
            accordion_index: 0,
            form_columns: None,
            validation_field: None,
        };
        let entity = portal.engine.declare(
            portal.parent,
            key,
            scope,
            Kind::Overlay,
            style,
            Cow::Borrowed(""),
        );
        let mut dismissed = portal.engine.clicked(entity);
        portal.with_parent(entity, &style, false, |cx| {
            if anchor.is_none() {
                cx.element(
                    Key::Static("scrim"),
                    Kind::Column,
                    Style {
                        overlay: true,
                        ..bare_scrim.unwrap_or_else(|| Style {
                            background: Some(Color::Literal(0)),
                            opacity: scrim_opacity.unwrap_or(
                                if material.is_some_and(|glass| glass.enabled) {
                                    0.18
                                } else {
                                    0.4
                                },
                            ),
                            ..Default::default()
                        })
                    },
                    "",
                    |_| {},
                );
            }
            if glass_popup
                && attachment.is_none()
                && !over_center
                && !animate_list
                && opening > 0.
                && opening < 1.
            {
                crate::widgets::shader(cx, &POPUP_NECK)
                    .absolute(0., 0.)
                    .width(1.)
                    .height(1.)
                    .values(&[opening, -1.]);
            }
            let metrics = cx.theme().metrics;
            let plain_select = anchor.is_some()
                && material.is_none()
                && !keeps_focus
                && panel_role == Some(crate::WidgetRole::ListBox);
            let fixed_width = (!fit_content).then_some(width);
            let mut panel = Style {
                width_percent: anchor.is_none().then_some(100.),
                width: anchor.and(fixed_width),
                max_width: fixed_width,
                shrink: 1.,
                padding: panel_padding.unwrap_or(if anchor.is_some() { 4. } else { 24. }),
                gap: if anchor.is_some() { 4. } else { 16. },
                radius: if anchor.is_some() {
                    metrics.panel_radius() as f32
                } else {
                    metrics.surface_radius() as f32
                },
                enter_from: anchor.is_none().then(|| crate::Presentation {
                    translate: [0., 8.],
                    ..Default::default()
                }),
                translate: [
                    0.,
                    if state.open || anchor.is_some() {
                        0.
                    } else {
                        8.
                    },
                ],
                transition_ms: motion.duration_ms(),
                background: Some(Color::Panel),
                border_width: if anchor.is_some() { 1. } else { 0. },
                border_color: Color::Border,
                scroll_y: true,
                max_height,
                role: panel_role,
                disabled: false,
                font_size: cx.theme().metrics.font_size,
                ..Default::default()
            };
            panel.layout.direction = direction;
            if liquid_list {
                crate::Elevation::LIQUID_POPUP.apply(&mut panel);
            } else if anchor.is_some() {
                crate::Elevation::FLOATING.apply(&mut panel);
            } else {
                crate::Elevation::OVERLAY.apply(&mut panel);
            }
            if plain_select {
                panel.align = Some(Align::Stretch);
                panel.padding = f32::from(metrics.spacing);
                panel.gap = 0.;
                panel.radius = f32::from(metrics.radius) + 2.;
                panel.background = Some(Color::Surface);
                panel.ambient_shadow = None;
                panel.shadow = Some(crate::BoxShadow {
                    offset_x: 0.,
                    offset_y: 6.,
                    blur: 20.,
                    spread: 0.,
                    color: Color::Literal(0),
                    opacity: 0.18,
                });
            }
            if animate_morph {
                panel.shadow = None;
                panel.ambient_shadow = None;
            }
            if material.is_some() {
                if glass_popup && !animate_list {
                    // Scale the content uniformly so text and shadows keep their proportions.
                    panel.scale = [0.88 + 0.12 * opening; 2];
                }
                panel.padding = 0.;
                panel.gap = 0.;
                panel.radius = if over_anchor && panel_role.is_none() {
                    26.
                } else {
                    24.
                };
                panel.corner_smoothing = if liquid_list { 0. } else { 1. };
                panel.background = None;
                panel.border_width = 0.;
                panel.scroll_y = false;
                panel.layout.position = crate::Position::Relative;
            }
            if let Some(bare) = bare_panel {
                panel = Style {
                    role: panel_role.or(bare.role),
                    ..bare
                };
            }
            let content = |cx: &mut UiContext<'_>| {
                if anchor.is_none() && header && bare_panel.is_none() {
                    let _ = crate::widgets::row(cx)
                        .gap(12)
                        .align(Align::Center)
                        .children(|cx| {
                            crate::widgets::text(cx, title.as_ref())
                                .font_size(20)
                                .weight(650)
                                .grow(1.);
                            let close = cx.tr("dialog-close", "Close dialog");
                            let clicked = crate::widgets::tooltip(cx, close.clone())
                                .children(|cx| {
                                    crate::widgets::button(cx)
                                        .icon(&crate::icons::X)
                                        .aria_label(close)
                                        .ghost()
                                        .color(Color::Muted)
                                        .width(32.)
                                        .min_width(32.)
                                        .max_width(32.)
                                        .height(32.)
                                        .min_height(32.)
                                        .max_height(32.)
                                        .padding(7)
                                        .radius(6.)
                                        .clicked()
                                })
                                .inner;
                            if clicked {
                                cx.close_modal();
                            }
                        });
                }
                if panel_role == Some(crate::WidgetRole::Menu) {
                    crate::widgets::MenuColumns::panel(cx, build)
                } else {
                    build(cx)
                }
            };
            cx.element(Key::Static("dialog"), Kind::Dialog, panel, &title, |cx| {
                if !state.open && !animate_list {
                    cx.engine.retain_exiting_children(cx.parent);
                    return;
                }
                if let Some(material) = material {
                    if animate_morph {
                        material.show_face(
                            cx,
                            panel.radius,
                            crate::materials::GlassFace::MorphPanel,
                        );
                    } else if animate_list {
                        material.show_face(
                            cx,
                            panel.radius,
                            crate::materials::GlassFace::SelectPanel,
                        );
                    } else if liquid_list {
                        material.show_face(cx, panel.radius, crate::materials::GlassFace::Panel);
                    } else {
                        material.show(cx, panel.radius, panel.corner_smoothing);
                    }
                    let content_style = Style {
                        width_percent: Some(100.),
                        padding: if over_center && panel_role.is_none() {
                            16.
                        } else if liquid_list {
                            6.
                        } else if anchor.is_some() {
                            4.
                        } else {
                            20.
                        },
                        gap: if over_center && panel_role.is_none() {
                            8.
                        } else if liquid_list {
                            0.
                        } else if anchor.is_some() {
                            4.
                        } else {
                            12.
                        },
                        scroll_y: true,
                        max_height,
                        radius: if liquid_list { 18. } else { panel.radius },
                        corner_smoothing: panel.corner_smoothing,
                        font_size: cx.theme().metrics.font_size,
                        ..Default::default()
                    };
                    cx.element(
                        Key::Static("dialog-content"),
                        Kind::Column,
                        content_style,
                        "",
                        content,
                    );
                } else {
                    content(cx);
                }
            });
        });
        dismissed |= portal.engine.clicked(entity);
        if dismissed && state.open {
            state.close();
        }
        dismissed
    }
}

struct BareOverlay {
    panel: Style,
    backdrop: Style,
    pass_through: bool,
    after_anchor: bool,
    context_point: Option<Option<[f32; 2]>>,
}

impl crate::ImplicitKey for ModalBase<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.modal.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.modal = self.modal.set_key(key);
        self
    }
}

impl<'s> ModalBase<'_, '_, 's> {
    pub fn title(mut self, title: impl Into<Cow<'s, str>>) -> Self {
        self.modal = self.modal.title(title);
        self
    }

    /// Supply the appearance and layout of the panel.
    pub fn panel_style(mut self, style: Style) -> Self {
        self.panel = style;
        self
    }

    /// Supply the appearance of the dialog's full-window backdrop.
    pub fn backdrop_style(mut self, style: Style) -> Self {
        self.backdrop = style;
        self
    }

    /// Distance between a popup and its anchor, on either side.
    pub fn anchor_gap(mut self, gap: f32) -> Self {
        self.modal.gap = Some(gap);
        self
    }

    /// Join a point on the anchor to a point on the panel, flipping at viewport edges.
    pub fn attach_to(
        mut self,
        target: crate::AttachmentPoint,
        panel: crate::AttachmentPoint,
    ) -> Self {
        self.modal.attachment = Some([target, panel]);
        self.modal.over_anchor = false;
        self
    }

    /// Keep the attached panel this far from the viewport edges.
    pub fn attach_edge_margin(mut self, margin: f32) -> Self {
        self.modal.edge_margin = Some(margin);
        self
    }

    /// Use the resolved panel attachment point as its transform origin.
    pub fn attached_origin(mut self) -> Self {
        self.modal.attached_origin = true;
        self
    }

    pub(crate) fn context_position(mut self, point: Option<[f32; 2]>) -> Self {
        self.context_point = Some(point);
        self
    }

    /// Open beside the anchor, aligned to its top edge. Near a window edge,
    /// the panel flips to the other side if that side has more room.
    pub fn attach_after_anchor(mut self) -> Self {
        self.after_anchor = true;
        self
    }

    pub fn dismiss_on_backdrop(mut self, enabled: bool) -> Self {
        self.modal = self.modal.dismiss_on_backdrop(enabled);
        self
    }

    pub fn dismiss_on_escape(mut self, enabled: bool) -> Self {
        self.modal = self.modal.dismiss_on_escape(enabled);
        self
    }

    pub fn children<R>(self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> ModalResponse<R> {
        self.modal.show(
            Some(BareOverlay {
                panel: self.panel,
                backdrop: self.backdrop,
                pass_through: self.pass_through,
                after_anchor: self.after_anchor,
                context_point: self.context_point,
            }),
            build,
        )
    }
}

impl<F, R> std::ops::Add<F> for ModalBase<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = ModalResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}

/// Portable state for a dismissible anchored panel.
pub type PopoverState = ModalState;

/// A trigger and its anchored portal, declared together without retained callbacks.
pub struct Popover<'u, 'e, 's> {
    modal: Modal<'u, 'e, 's>,
    disabled: bool,
    ghost_trigger: bool,
    pointer_keeps_focus: bool,
    trigger_text: Option<Cow<'s, str>>,
    trigger_icon: Option<(crate::SvgAsset, bool)>,
    joined_trigger: Option<JoinedButtonFace>,
}
impl<'e> UiContext<'e> {
    pub(crate) fn popover<'u, 's>(
        &'u mut self,
        state: &'s mut PopoverState,
        label: impl Into<Cow<'s, str>>,
    ) -> Popover<'u, 'e, 's> {
        Popover {
            modal: self.modal(state).title(label).width(240.),
            disabled: false,
            ghost_trigger: false,
            pointer_keeps_focus: false,
            trigger_text: None,
            trigger_icon: None,
            joined_trigger: None,
        }
    }
}
impl<'s> crate::ImplicitKey for Popover<'_, '_, 's> {
    fn key_of(&self) -> Key {
        self.modal.key_of()
    }
    fn set_key(self, key: Key) -> Self {
        Self {
            modal: self.modal.set_key(key),
            ..self
        }
    }
}
impl<'s> Popover<'_, '_, 's> {
    /// Leave the current focus in place on a pointer press and restore it
    /// when the panel closes. Useful for tools acting on an editor selection.
    pub fn keep_pointer_focus(mut self) -> Self {
        self.pointer_keeps_focus = true;
        self
    }

    pub fn trigger_icon(mut self, icon: &crate::SvgAsset, icon_only: bool) -> Self {
        self.trigger_icon = Some((*icon, icon_only));
        self
    }
    pub(crate) fn joined_trigger(mut self, face: JoinedButtonFace) -> Self {
        self.joined_trigger = Some(face);
        self.trigger_icon(&crate::icons::CHEVRON_DOWN, true)
    }

    /// Set the trigger's inline direction and anchor the panel at its leading edge.
    pub fn direction(mut self, direction: crate::Direction) -> Self {
        self.modal.direction = Some(direction);
        self
    }
    /// Use a toolbar-style trigger with a fill only on hover or press.
    /// An attached material still paints the panel and its opening animation.
    pub fn ghost_trigger(mut self) -> Self {
        self.ghost_trigger = true;
        self
    }
    /// Center the popup over its trigger, clamping the result to the viewport.
    pub fn over_anchor(mut self, enabled: bool) -> Self {
        self.modal.over_anchor = enabled;
        if enabled {
            self.modal.attachment = None;
        }
        self
    }
    /// Join a point on the anchor to a point on the panel, flipping at viewport edges.
    pub fn attach_to(
        mut self,
        target: crate::AttachmentPoint,
        panel: crate::AttachmentPoint,
    ) -> Self {
        self.modal.attachment = Some([target, panel]);
        self.modal.over_anchor = false;
        self
    }

    /// Keep the attached panel this far from the viewport edges.
    pub fn attach_edge_margin(mut self, margin: f32) -> Self {
        self.modal.edge_margin = Some(margin);
        self
    }

    /// Use the resolved panel attachment point as its transform origin.
    pub fn attached_origin(mut self) -> Self {
        self.modal.attached_origin = true;
        self
    }

    /// Distance between the panel and anchor when attached on opposite edges.
    pub fn anchor_gap(mut self, gap: f32) -> Self {
        self.modal.gap = Some(gap);
        self
    }

    /// Render the anchor and its popup with the same scene-backed glass.
    pub fn material(mut self, glass: crate::LiquidGlass) -> Self {
        self.modal.material = Some(glass);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.modal = self.modal.width(width);
        self
    }
    pub fn max_height(mut self, height: f32) -> Self {
        self.modal.max_height = Some(height);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn motion(mut self, motion: Motion) -> Self {
        self.modal = self.modal.motion(motion);
        self
    }
    pub(crate) fn display_text(mut self, text: impl Into<Cow<'s, str>>) -> Self {
        self.trigger_text = Some(text.into());
        self
    }
    pub(crate) fn role(mut self, role: crate::WidgetRole) -> Self {
        self.modal.panel_role = Some(role);
        self
    }
    pub(crate) fn fit_content(mut self) -> Self {
        self.modal.fit_content = true;
        self
    }
    pub fn children<R>(mut self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> ModalResponse<R> {
        let anchor = self.modal.ui.anchor_token(self.modal.key);
        let ui = &mut self.modal.ui;
        let disabled = self.disabled || ui.inherited.disabled;
        if disabled {
            self.modal.state.close();
        }
        let metrics = ui.theme().metrics;
        let trigger_text = self.trigger_text.take();
        let glass = self.modal.material;
        let trigger_icon = self.trigger_icon;
        let icon_only = trigger_icon.is_some_and(|(_, only)| only);
        let toolbar_more = self.modal.key == crate::Engine::TOOLBAR_MORE_KEY;
        let menu_trigger = self.modal.panel_role == Some(crate::WidgetRole::Menu);
        let plain_select =
            glass.is_none() && self.modal.panel_role == Some(crate::WidgetRole::ListBox);
        let custom_trigger =
            glass.is_some() || trigger_icon.is_some() || self.ghost_trigger || menu_trigger;
        let tinted_icon_trigger = !self.ghost_trigger
            && icon_only
            && glass.is_some_and(|material| material.tint_opacity > 0.);
        let mut style = Style {
            anchor_id: Some(anchor),
            pointer_keeps_focus: self.pointer_keeps_focus,
            width: (!self.modal.fit_content && trigger_text.is_some()).then_some(self.modal.width),
            role: match self.modal.panel_role {
                Some(crate::WidgetRole::ListBox) => Some(crate::WidgetRole::ComboBox),
                Some(crate::WidgetRole::Menu) => Some(crate::WidgetRole::MenuButton),
                _ => None,
            },
            expanded: Some(self.modal.state.is_open() && !self.modal.state.is_preview()),
            disabled,
            styled_button: trigger_text.is_some()
                || self.ghost_trigger
                || (glass.is_none() && custom_trigger),
            font_size: metrics.font_size,
            ..Default::default()
        };
        style.layout.direction = self
            .modal
            .direction
            .unwrap_or(ui.inherited.layout.direction);
        let appearance = if self.ghost_trigger {
            ButtonAppearance::Toolbar
        } else {
            ButtonAppearance::Ordinary
        };
        style_button(&mut style, ui.theme(), appearance);
        if plain_select {
            style.justify = Some(Justify::SpaceBetween);
        }
        if self.modal.fit_content {
            style.min_width = Some(f32::from(metrics.space(35)));
            style.set_dimension("max_width", crate::percent(100.));
        }
        let liquid_list = glass.is_some()
            && (self.modal.over_anchor
                || matches!(
                    self.modal.panel_role,
                    Some(crate::WidgetRole::Menu | crate::WidgetRole::ListBox)
                ));
        let covered = self.modal.over_anchor
            && liquid_list
            && (self.modal.state.open || self.modal.state.mounted);
        let preferences = ui.display_preferences();
        let animate_morph = self.modal.over_anchor
            && glass.is_some_and(|glass| glass.enabled && !glass.reduce_motion)
            && !preferences.reduce_transparency
            && !preferences.reduce_motion
            && self.modal.motion != Motion::None;
        let label_opacity = f32::from(animate_morph || !covered);
        let trigger_glass = animate_morph || !covered;
        if liquid_list && !self.ghost_trigger {
            style.gap = 8.;
            style.height = Some(48.);
            style.min_height = None;
            style.radius = 24.;
            style.corner_smoothing = 0.;
            style.font_size = 15;
            style.align = Some(Align::Center);
            style.justify = Some(Justify::Center);
            style.padding_x = Some(if trigger_text.is_some() { 20. } else { 24. });
            style.padding_y = Some(0.);
        }
        if icon_only && !toolbar_more {
            let height = if glass.is_some() && !self.ghost_trigger {
                style.min_height = None;
                40.
            } else {
                f32::from(metrics.control_height)
            };
            style.width = Some(height);
            style.height = Some(height);
            style.radius = if glass.is_some() || self.ghost_trigger {
                height / 2.
            } else {
                f32::from(metrics.radius)
            };
            style.padding_x = Some(0.);
        }
        if glass.is_some() {
            style.background = None;
            style.border_width = 0.;
            style.layout.position = crate::Position::Relative;
        }
        if custom_trigger {
            style.align = Some(Align::Center);
            if icon_only {
                style.justify = Some(Justify::Center);
                if !toolbar_more {
                    style.padding_y = Some(0.);
                }
            }
        }
        if self.ghost_trigger {
            style.justify = Some(if icon_only {
                Justify::Center
            } else {
                Justify::Start
            });
        }
        if let Some(face) = self.joined_trigger {
            style_joined_menu_arrow(&mut style, metrics, face);
        }
        let icon_size = if toolbar_more {
            f32::from(metrics.space(3))
        } else if glass.is_some() && !self.ghost_trigger {
            16.
        } else {
            f32::from(metrics.control_icon())
        };
        let chevron_color = if glass.is_some() {
            Color::Foreground
        } else {
            Color::Muted
        };
        let (_, clicked) = ui.element(
            self.modal.key,
            if trigger_text.is_some() || custom_trigger {
                Kind::ButtonBase
            } else {
                Kind::Button
            },
            style,
            self.modal.title.as_ref(),
            |cx| {
                if let Some(glass) = glass.filter(|_| !self.ghost_trigger) {
                    if trigger_glass && liquid_list {
                        let face = if tinted_icon_trigger {
                            crate::materials::GlassFace::Group(false)
                        } else {
                            crate::materials::GlassFace::Trigger
                        };
                        glass.show_face(cx, style.radius, face);
                    } else if !covered {
                        glass.show_interactive(
                            cx,
                            style.radius,
                            style.corner_smoothing,
                            cx.hovered(),
                            cx.pressed(),
                        );
                    }
                }
                if custom_trigger && trigger_text.is_none() {
                    if let Some((icon, _)) = trigger_icon {
                        crate::widgets::svg(cx, &icon)
                            .size(icon_size, icon_size)
                            .color(if tinted_icon_trigger {
                                Color::Literal(0x171717)
                            } else if let Some(face) = self.joined_trigger {
                                if face.accented {
                                    Color::OnAccent
                                } else {
                                    Color::Muted
                                }
                            } else {
                                Color::Foreground
                            })
                            .opacity(label_opacity);
                    }
                    if !icon_only {
                        crate::widgets::text(cx, self.modal.title.as_ref())
                            .opacity(label_opacity)
                            .ellipsis(true)
                            .weight(if liquid_list && menu_trigger {
                                600
                            } else if liquid_list {
                                500
                            } else {
                                400
                            });
                    }
                    if (liquid_list || menu_trigger) && trigger_icon.is_none() {
                        crate::widgets::svg(cx, &crate::icons::CHEVRON_DOWN)
                            .size(icon_size, icon_size)
                            .color(chevron_color)
                            .opacity(label_opacity * if liquid_list { 0.6 } else { 1. });
                    }
                }
                if let Some(shown) = trigger_text.as_deref() {
                    crate::widgets::text(cx, shown).grow(1.).ellipsis(true);
                    let (asset, side) = if plain_select {
                        (&SELECT_CHEVRON, f32::from(metrics.spacing) * 2.5)
                    } else {
                        (&crate::icons::CHEVRON_DOWN, icon_size)
                    };
                    crate::widgets::svg(cx, asset)
                        .size(side, side)
                        .color(chevron_color);
                }
            },
        );
        if clicked && !disabled {
            if self.modal.state.is_open() && !self.modal.state.is_preview() {
                self.modal.state.close();
            } else {
                self.modal.state.open();
            }
        }
        self.modal.anchor = Some(anchor);
        self.modal.children(build)
    }
}

/// Native addition spelling for the consuming children operation.
impl<F, R> std::ops::Add<F> for Modal<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = ModalResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}

impl<F, R> std::ops::Add<F> for Popover<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = ModalResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}
