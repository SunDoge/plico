//! Retained Gallery window and its migrated pages.

mod scenario;
pub use scenario::ScenarioState;

use plico::Localizer;
use plico_renderer::platform::{EffectPayload, EffectQueue};
use plico_tree::{Theme, TreeView, Ui, component};

use crate::{
    Page, calendar::CalendarPage, charts::ChartPage, data_table::TableState, glass::Glass,
    i18n::LocalizationPage, retained_browser::ComponentBrowser, retained_controls::ControlsPage,
    retained_layout::LayoutPage, retained_lists::ListsPage, retained_shell::Shell,
    shader_playground::retained::PlaygroundPage, tree_view::TreePage, workspace::Workspace,
};

#[derive(Default)]
pub struct RetainedGallery {
    #[cfg(feature = "inspector")]
    inspector: plico_tree::widgets::InspectorControls,
    pub shell: Shell,
    pub workspace: Workspace,
    browser: ComponentBrowser,
    calendar: CalendarPage,
    controls: ControlsPage,
    layout: LayoutPage,
    lists: ListsPage,
    tree: TreePage,
    table: TableState,
    charts: ChartPage,
    localization: LocalizationPage,
    glass: Glass,
    black_hole: bool,
    shaders: PlaygroundPage,
    motion: crate::retained_motion::MotionPage,
    pub effects: crate::effects::Effects,
    component_kit: crate::component_kit::ComponentKit,
    cui_showcase: crate::cui_showcase::CuiShowcase,
    #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
    images: crate::images::retained::ImagesPage,
    pub game2048: crate::game2048::Game,
    pub mines: crate::mines::Mines,
    pub markdown_chat: crate::markdown_chat::Chat,
    effects_queue: EffectQueue,
    pub liquid_showcase: crate::liquid_showcase::Showcase,
    pub patterns: crate::patterns::Patterns,
    interaction_studio: crate::interaction_studio::Studio,
    pub motion_wall: crate::motion_wall::MotionWall,
    pub node_editor: crate::node_editor_demo::NodeEditorDemo,
    #[cfg(not(target_arch = "wasm32"))]
    diff_viewer: crate::diff_viewer::DiffViewer,
    mines_key: Option<String>,
}

impl RetainedGallery {
    /// Configure the material laboratory for a capture or comparison.
    pub fn set_glass_enabled(&mut self, enabled: bool) {
        self.glass.enabled = enabled;
    }
}

#[cfg(all(feature = "host", not(target_arch = "wasm32")))]
impl RetainedGallery {
    #[cfg(test)]
    pub(crate) fn use_image_loader(&mut self, loader: crate::images::AnimationLoader) {
        self.images.use_loader(loader);
    }

    /// Shared image resource handle for the host and offline capture fixtures.
    pub fn images(&self) -> &crate::images::Images {
        &self.images.images
    }
}

impl TreeView for RetainedGallery {
    fn theme(&self) -> Theme {
        self.shell.theme()
    }

    fn theme_transition_duration(&self) -> std::time::Duration {
        std::time::Duration::from_millis(200)
    }

    #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
    fn set_wake_callback(&mut self, wake: plico_renderer::WakeCallback) {
        self.images.set_wake_callback(wake);
    }

    #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
    fn poll_updates(&mut self) -> bool {
        self.shell.navigation.page() == Page::Images && self.images.poll_updates()
    }

    #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
    fn on_app_lifecycle(&mut self, event: plico::AppLifecycleEvent) -> bool {
        if event == plico::AppLifecycleEvent::MemoryWarning {
            self.images.drop_memory();
        }
        false
    }

    fn take_effect(&mut self) -> Option<plico_renderer::EffectRequest> {
        #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
        if let Some(url) = self.liquid_showcase.card_link.take() {
            self.effects_queue
                .push(EffectPayload::OpenUrl { url: url.into() });
        }
        if let Some(text) = self.interaction_studio.copy.take() {
            self.effects_queue
                .push(EffectPayload::ClipboardWrite { text });
        }
        self.effects_queue.pop()
    }

    fn on_unhandled_key(&mut self, event: &plico::KeyEvent, now: std::time::Duration) -> bool {
        #[cfg(feature = "inspector")]
        if self.inspector.handle_key(event) {
            return true;
        }
        if self.interaction_studio.presentation
            && event.phase == plico::KeyPhase::Down
            && event.key == "Escape"
        {
            self.interaction_studio.leave_presentation();
            return true;
        }
        if self.shell.navigation.handle_key(event) {
            return true;
        }
        if self.shell.navigation.page() == Page::Mines
            && event.is_plain_press()
            && self.mines.playing
            && matches!(
                event.key.as_str(),
                "Escape"
                    | "r"
                    | "R"
                    | "f"
                    | "F"
                    | "ArrowLeft"
                    | "ArrowRight"
                    | "ArrowUp"
                    | "ArrowDown"
                    | "Enter"
                    | " "
            )
        {
            self.mines_key = Some(event.key.as_str().to_owned());
            return true;
        }
        if self.shell.navigation.page() == Page::Game2048 && event.is_plain_press() {
            self.game2048.time = now;
            return self.game2048.key(event.key.as_str());
        }
        false
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        #[cfg(feature = "inspector")]
        {
            let mut inspector = std::mem::take(&mut self.inspector);
            inspector.show(ui, |ui| self.show_content(ui));
            self.inspector = inspector;
        }
        #[cfg(not(feature = "inspector"))]
        self.show_content(ui);
    }
}

impl RetainedGallery {
    #[component]
    #[rustfmt::skip]
    fn show_content(&mut self, ui: &mut Ui<'_>) {
        if self.interaction_studio.presentation
            && self.shell.navigation.page() == Page::InteractionStudio
        {
            self.interaction_studio.show(ui);
            return;
        }
        if self.motion_wall.presentation && self.shell.navigation.page() == Page::MotionWall {
            self.motion_wall.show_retained(ui, ui.viewport_width());
            return;
        }
        let collapsed = self.shell.navigation.collapsed;
        let history = self.shell.navigation.history_available();
        let mut pattern_action = None;
        self.shell.show(ui, |ui, page, language| match page {
            Page::Workspace => self.workspace.show_retained(ui, language),
            Page::ComponentBrowser => self.browser.show(ui, language),
            Page::Calendar => self.calendar.show(ui, language),
            Page::Controls => self.controls.show(ui, language),
            Page::Layout => self.layout.show(ui, language),
            Page::Lists => self.lists.show(ui, language),
            Page::TreeView => self.tree.show(ui, language),
            Page::Markdown => self.markdown_chat.show_retained(ui, language),
            Page::DiffViewer => {
                #[cfg(not(target_arch = "wasm32"))]
                self.diff_viewer.show_retained(ui);
                #[cfg(target_arch = "wasm32")]
                plico_tree::widgets::text("The diff viewer is available in the desktop gallery.").show(ui);
            }
            Page::NodeEditor => self.node_editor.show_retained(ui),
            Page::DataTable => self.table.show_retained(ui, language),
            Page::Charts => self.charts.show(ui),
            Page::Localization => self.localization.show(ui, language),
            Page::Glass => self.glass.show_retained(ui, language),
            Page::BlackHole => crate::black_hole::retained::page(ui, &mut self.black_hole),
            Page::Game2048 => self.game2048.show_retained(ui, language),
            Page::Mines => {
                self.mines.show_retained(ui, collapsed, self.mines_key.take().as_deref())
            }
            Page::ShaderPlayground => self.shaders.show(ui),
            Page::Motion => self.motion.show(ui, language),
            Page::InteractionStudio => self.interaction_studio.show(ui),
            Page::Patterns => pattern_action = self.patterns.show_retained(ui, history),
            Page::LiquidGlass | Page::LiquidGlassShowcase => {
                let sidebar = if collapsed { 64. } else { 224. };
                let inset = f32::from(ui.theme().metrics.spacing) * 12.;
                let catalog = crate::i18n::catalog(language);
                let label = catalog.text("liquid-glass-autoplay", "Autoplay animations");
                let heading = catalog.text("liquid-glass-showcase", "Liquid Glass Showcase");
                self.liquid_showcase.show_retained(ui, ui.viewport_width() - sidebar - inset,
                    page == Page::LiquidGlassShowcase, heading.as_ref(), label.as_ref());
            }
            Page::MotionWall => {
                let sidebar = if collapsed { 64. } else { 224. };
                let inset = f32::from(ui.theme().metrics.spacing) * 6.;
                self.motion_wall.show_retained(ui, ui.viewport_width() - sidebar - inset);
            }
            Page::Effects => self.effects.show_retained(ui),
            Page::ComponentKit => self.component_kit.show_retained(ui),
            Page::CuiShowcase => self.cui_showcase.show_retained(ui),
            Page::SakugaVfx => crate::sakuga::retained_page(ui),
            Page::KubaiIcons => crate::kubai::show(ui, language, collapsed),
            Page::Images => {
                #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
                self.images.show(ui, language);
                #[cfg(not(all(feature = "host", not(target_arch = "wasm32"))))]
                plico_tree::widgets::text("Network image playback is available in the desktop gallery.").show(ui);
            }
        });
        if let Some(action) = pattern_action {
            use crate::patterns::NavigationAction;
            match action {
                NavigationAction::OpenWorkspace => self.shell.navigation.go(Page::Workspace),
                NavigationAction::Back => self.shell.navigation.back(),
                NavigationAction::Forward => self.shell.navigation.forward(),
                NavigationAction::OpenRepository => {
                    #[cfg(all(feature = "host", not(target_arch = "wasm32")))]
                    self.effects_queue.push(EffectPayload::OpenUrl {
                        url: "https://github.com/SunDoge/plico".into(),
                    });
                }
            }
            ui.request_rebuild();
        }
        crate::black_hole::retained::overlay(ui, self.black_hole);
    }
}
