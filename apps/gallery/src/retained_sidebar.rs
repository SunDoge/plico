//! The Gallery's source list, built with the retained sidebar widget.

use std::time::Duration;

use plico::{Localizer, Route, Router, SvgAsset};
use plico_tree::prelude::*;

use crate::{LOGO, Page, i18n, icons};

pub(crate) const SECTIONS: &[(&str, &str, &[Page])] = &[
    (
        "sidebar-workspace",
        "Workspace",
        &[
            Page::Workspace,
            Page::ComponentBrowser,
            Page::InteractionStudio,
        ],
    ),
    (
        "sidebar-experiments",
        "Experiments",
        &[
            Page::LiquidGlass,
            Page::LiquidGlassShowcase,
            Page::MotionWall,
            Page::SakugaVfx,
            Page::Effects,
            Page::Glass,
            Page::ShaderPlayground,
        ],
    ),
    (
        "sidebar-components",
        "Components",
        &[
            Page::Layout,
            Page::Controls,
            Page::ComponentKit,
            Page::CuiShowcase,
            Page::Lists,
            Page::DataTable,
            Page::Charts,
            Page::TreeView,
            Page::Calendar,
            Page::Localization,
            Page::Patterns,
            Page::NodeEditor,
            #[cfg(not(target_arch = "wasm32"))]
            Page::DiffViewer,
        ],
    ),
    (
        "sidebar-demos",
        "Demos",
        &[
            Page::Motion,
            Page::BlackHole,
            Page::Images,
            Page::Markdown,
            Page::Game2048,
            Page::Mines,
        ],
    ),
];

/// State shared by the Gallery shell and its navigation.
#[derive(Default)]
pub struct Navigation {
    router: Router<Page>,
    announced_page: Option<Page>,
    pub language: i18n::Language,
    pub compact: bool,
    pub collapsed: bool,
}

impl Navigation {
    pub fn page(&self) -> Page {
        self.router.current()
    }

    pub fn go(&mut self, page: Page) {
        self.router.go(page);
    }

    pub(crate) fn history_snapshot(&self) -> Router<Page> {
        self.router.clone()
    }

    pub(crate) fn restore_history(&mut self, history: Router<Page>) {
        self.router.restore(history);
    }

    pub(crate) fn history_available(&self) -> [bool; 2] {
        [self.router.can_back(), self.router.can_forward()]
    }

    pub(crate) fn back(&mut self) {
        self.router.back();
    }

    pub(crate) fn forward(&mut self) {
        self.router.forward();
    }

    pub(crate) fn handle_key(&mut self, event: &plico::KeyEvent) -> bool {
        self.router.handle_key_event(event)
    }

    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>) {
        let catalog = i18n::catalog(self.language);
        let width = ui.animate_to(if self.collapsed { 64. } else { 224. },
            Animation::tween(Duration::from_millis(240), Easing::EaseOut));
        let reveal = ((width - 100.) / 50.).clamp(0., 1.);
        let title_reveal = ((width - 150.) / 30.).clamp(0., 1.);
        let before = (self.page(), self.language, self.compact, self.collapsed);
        column().width(width).height_full().shrink(0.).clip(true).background(Color::Panel).show(ui, |ui| {
            // Keep the expanded contents laid out at a fixed width and move the clipped edge.
            column().width(224.).height_full().shrink(0.).gap(12.).padding_y(10.).show(ui, |ui| {
                row().height(36.).shrink(0.).padding_x(10.).align(Align::Center).gap(8.).show(ui, |ui| {
                    if reveal > 0. {
                        svg(&LOGO).size(24., 24.).show(ui);
                    }
                    text("plico").font_size(20.).weight(650).opacity(title_reveal).semantic_hidden()
                        .show(ui);
                });
                sidebar().aria_label(catalog.text("sidebar-navigation", "Navigation")).width_full().height(0.)
                    .min_height(0.).grow(1.).background(Color::Panel).show(ui, |ui| {
                        for &(section, title, routes) in SECTIONS {
                            ui.keyed(section, |ui| {
                                column().show(ui, |ui| {
                                    text(catalog.text(section, title).as_ref())
                                        .font_size(f32::from(ui.theme().metrics.label_size)).weight(600)
                                        .color(Color::Muted).opacity(reveal).show(ui);
                                    for &page in routes {
                                        let name = catalog.text(page.id(), page.label());
                                        if sidebar_entry(name, self.page() == page).key(page.id())
                                            .icon(route_icon(page)).label_opacity(reveal).show(ui).clicked()
                                        {
                                            self.go(page);
                                        }
                                    }
                                });
                            });
                        }
                    });
                if reveal > 0. {
                    column().padding_x(10.).gap(6.).show(ui, |ui| {
                        divider().show(ui);
                        row().gap(4.).show(ui, |ui| {
                            for (language, label) in [
                                (i18n::Language::English, "English"),
                                (i18n::Language::Chinese, "中文"),
                            ] {
                                if button(label).key(label).ghost().selected(self.language == language).show(ui)
                                    .clicked()
                                {
                                    self.language = language;
                                }
                            }
                        });
                        checkbox(catalog.text("compact", "Compact"), &mut self.compact).show(ui);
                    });
                }
            });
            row().absolute_right(10., 10.).height(36.).align(Align::Center).show(ui, |ui| {
                let glyph = if self.collapsed {
                    &plico::icons::CHEVRON_RIGHT
                } else {
                    &plico::icons::CHEVRON_LEFT
                };
                if button("").aria_label("Toggle navigation").icon(glyph).ghost().show(ui).clicked() {
                    self.collapsed = !self.collapsed;
                }
            });
        });
        let page = self.page();
        if let Some(previous) = self.announced_page.replace(page)
            && previous != page
        {
            ui.announce(i18n::catalog(self.language).text(page.id(), page.label()));
        }
        if (page, self.language, self.compact, self.collapsed) != before {
            ui.request_rebuild();
        }
    }
}

pub(crate) fn route_icon(page: Page) -> &'static SvgAsset {
    match page {
        Page::Workspace => &icons::FOLDER,
        Page::ComponentBrowser => &icons::LAYOUT_GRID,
        Page::Layout | Page::Game2048 | Page::Mines => &icons::LAYOUT_GRID,
        Page::Controls | Page::Localization => &icons::SLIDERS_HORIZONTAL,
        Page::Lists | Page::DataTable | Page::TreeView => &icons::LIST,
        Page::Charts => &icons::LAYERS,
        Page::Calendar => &icons::LAYOUT_GRID,
        Page::Patterns
        | Page::InteractionStudio
        | Page::ComponentKit
        | Page::CuiShowcase
        | Page::NodeEditor => &icons::LAYERS,
        Page::LiquidGlass
        | Page::LiquidGlassShowcase
        | Page::MotionWall
        | Page::SakugaVfx
        | Page::Effects
        | Page::ShaderPlayground => &icons::SPARKLES,
        Page::Motion | Page::Glass | Page::BlackHole => &icons::SPARKLES,
        Page::Images => &icons::LAYERS,
        Page::Markdown | Page::DiffViewer => &icons::MESSAGE_SQUARE,
    }
}
