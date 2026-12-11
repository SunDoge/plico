//! Serializable inputs for Gallery screenshots and recordings.

use serde::{Deserialize, Serialize};

use super::RetainedGallery;
use crate::{
    Page,
    component_kit::ComponentKit,
    component_preview::ComponentPreview,
    cui_showcase::CuiShowcase,
    effects::Effects,
    game2048::Game,
    i18n,
    liquid_showcase::Showcase,
    mines::Mines,
    motion_wall::MotionWall,
    patterns::Patterns,
    retained_motion::ShaderSettings,
    retained_shell::Shell,
    shader_playground::{Playground, retained::PlaygroundPage},
    workspace::Workspace,
};

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScenarioState {
    router: InitialRoute,
    language: i18n::Language,
    dark: bool,
    large: bool,
    compact: bool,
    sidebar_collapsed: bool,
    black_hole: bool,
    count: u32,
    notifications: bool,
    autosave: bool,
    release_channel: usize,
    motion_shader: ShaderSettings,
    effects: Effects,
    component_kit: ComponentKit,
    cui_showcase: CuiShowcase,
    workspace: Workspace,
    mines: Mines,
    game2048: Game,
    shader_playground: Playground,
    liquid_showcase: Showcase,
    motion_wall: MotionWall,
    interaction_studio_presentation: bool,
    patterns: Patterns,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct InitialRoute {
    current: Page,
    #[serde(skip_serializing_if = "Option::is_none")]
    history: Option<plico::Router<Page>>,
}

impl RetainedGallery {
    /// Capture scene inputs for restoring the selected page in a fresh Gallery.
    pub fn scenario_state(&self) -> ScenarioState {
        let navigation = &self.shell.navigation;
        let (notifications, autosave) = self.controls.preferences();
        ScenarioState {
            router: InitialRoute {
                current: navigation.page(),
                history: Some(navigation.history_snapshot()),
            },
            language: navigation.language,
            dark: self.shell.dark,
            large: self.shell.large,
            compact: navigation.compact,
            sidebar_collapsed: navigation.collapsed,
            black_hole: self.black_hole,
            count: self.controls.count,
            notifications,
            autosave,
            release_channel: self.controls.channel,
            motion_shader: self.motion.shader_settings,
            effects: self.effects.clone(),
            component_kit: self.component_kit.clone(),
            cui_showcase: self.cui_showcase.clone(),
            workspace: self.workspace.clone(),
            mines: self.mines.clone(),
            game2048: self.game2048.clone(),
            shader_playground: self.shaders.settings.clone(),
            liquid_showcase: self.liquid_showcase.clone(),
            motion_wall: self.motion_wall.clone(),
            interaction_studio_presentation: self.interaction_studio.presentation,
            patterns: self.patterns.clone(),
        }
    }
}

impl ScenarioState {
    /// Configure the same Gallery used in the interactive window.
    pub fn gallery(self) -> RetainedGallery {
        let mut gallery = RetainedGallery {
            shell: self.shell(),
            black_hole: self.black_hole,
            effects: self.effects,
            component_kit: self.component_kit,
            cui_showcase: self.cui_showcase,
            workspace: self.workspace,
            mines: self.mines,
            game2048: self.game2048,
            shaders: PlaygroundPage::new(self.shader_playground),
            liquid_showcase: self.liquid_showcase,
            motion_wall: self.motion_wall,
            patterns: self.patterns,
            ..Default::default()
        };
        gallery.interaction_studio.presentation = self.interaction_studio_presentation;
        gallery.interaction_studio.start_on_mount = self.interaction_studio_presentation;
        gallery.controls.count = self.count;
        gallery
            .controls
            .restore_preferences(self.notifications, self.autosave);
        gallery.controls.channel = self.release_channel.min(2);
        gallery.motion.shader_settings = self.motion_shader;
        gallery
    }

    /// Apply the scenario's display settings to a standalone component.
    pub fn preview(&self, component: ComponentPreview) -> crate::component_preview::PreviewView {
        component.tree_view(self.shell().theme())
    }

    fn shell(&self) -> Shell {
        let mut shell = Shell {
            dark: self.dark,
            large: self.large,
            ..Default::default()
        };
        shell.navigation.language = self.language;
        shell.navigation.compact = self.compact;
        shell.navigation.collapsed = self.sidebar_collapsed;
        if let Some(history) = &self.router.history {
            shell.navigation.restore_history(history.clone());
        }
        shell.navigation.go(self.router.current);
        shell
    }
}
