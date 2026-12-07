//! Serializable inputs for Gallery screenshots and recordings.

use serde::Deserialize;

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
    retained_shell::Shell,
    shader_playground::{Playground, retained::PlaygroundPage},
    workspace::Workspace,
};

#[derive(Debug, Default, Deserialize)]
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
    effects: Effects,
    component_kit: ComponentKit,
    cui_showcase: CuiShowcase,
    workspace: Workspace,
    mines: Mines,
    game2048: Game,
    shader_playground: Playground,
    liquid_showcase: Showcase,
    motion_wall: MotionWall,
    patterns: Patterns,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct InitialRoute {
    current: Page,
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
        gallery.controls.set_count(self.count);
        gallery
    }

    /// Apply the scenario's display settings to a standalone component.
    pub fn preview(&self, component: ComponentPreview) -> crate::component_preview::PreviewView {
        component
            .tree_view(self.shell().theme())
            .expect("registered preview")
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
        shell.navigation.go(self.router.current);
        shell
    }
}
