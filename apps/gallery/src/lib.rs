mod black_hole;
pub mod calendar;
mod charts;
pub mod cloth;
mod color_icons;
mod component_kit;
pub mod component_preview;
mod cui_showcase;
pub mod data_table;
mod demo_photos;
#[cfg(not(target_arch = "wasm32"))]
mod diff_viewer;
mod effects;
pub mod game2048;
pub mod glass;
pub mod i18n;
pub mod icons;
#[cfg(all(feature = "host", not(target_arch = "wasm32")))]
pub mod images;
mod interaction_studio;
mod kubai;
mod liquid_showcase;
pub mod markdown_chat;
pub mod mines;
mod motion_wall;
mod node_editor_demo;
mod page;
mod patterns;
pub mod retained_browser;
pub mod retained_controls;
pub mod retained_gallery;
pub mod retained_layout;
pub mod retained_lists;
mod retained_motion;
pub mod retained_shell;
pub mod retained_sidebar;
mod sakuga;
mod shader_playground;
pub mod tree_view;
pub mod workspace;

static AURORA: plico::ShaderAsset = plico::shader_asset!("../assets/shaders/aurora.wgsl");

static LOGO: plico::SvgAsset = plico::svg_asset!("../assets/plico.svg");

#[derive(
    Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, plico::Route,
)]
pub enum Page {
    #[default]
    #[route(label = "Workspace", icon = color_icons::APPS)]
    Workspace,
    #[route(id = "component-browser", label = "Component browser", icon = color_icons::APPS)]
    ComponentBrowser,
    #[route(label = "Layout", icon = color_icons::HOME)]
    Layout,
    #[route(label = "Controls", icon = color_icons::SETTINGS)]
    Controls,
    #[route(label = "Motion", icon = color_icons::DESIGN_IDEAS)]
    Motion,
    #[route(label = "Lists", icon = color_icons::TEXT_BULLET_LIST_SQUARE)]
    Lists,
    #[route(label = "Data table", icon = color_icons::TEXT_BULLET_LIST_SQUARE)]
    DataTable,
    #[route(label = "Charts", icon = color_icons::DESIGN_IDEAS)]
    Charts,
    #[route(label = "Tree navigation", icon = color_icons::HOME)]
    TreeView,
    #[route(label = "2048", icon = color_icons::PUZZLE_PIECE)]
    Game2048,
    #[route(label = "Mines", icon = color_icons::PUZZLE_PIECE)]
    Mines,
    #[route(label = "Markdown chat", icon = color_icons::CHAT)]
    Markdown,
    #[route(label = "Glass", icon = color_icons::IMAGE)]
    Glass,
    #[route(label = "Calendar", icon = color_icons::CALENDAR)]
    Calendar,
    #[route(label = "Localization", icon = color_icons::CHAT)]
    Localization,
    #[route(label = "Images", icon = color_icons::IMAGE)]
    Images,
    #[route(label = "Black hole", icon = color_icons::IMAGE)]
    BlackHole,
    #[route(label = "Patterns", icon = color_icons::SETTINGS)]
    Patterns,
    #[route(label = "Interaction studio", icon = color_icons::DESIGN_IDEAS)]
    InteractionStudio,
    #[route(label = "Liquid Glass", icon = color_icons::DESIGN_IDEAS)]
    LiquidGlass,
    #[route(label = "Liquid Glass Showcase", icon = color_icons::DESIGN_IDEAS)]
    LiquidGlassShowcase,
    #[route(label = "Motion Wall", icon = color_icons::DESIGN_IDEAS)]
    MotionWall,
    #[route(label = "Sakuga VFX", icon = color_icons::DESIGN_IDEAS)]
    SakugaVfx,
    #[route(label = "Effects", icon = color_icons::DESIGN_IDEAS)]
    Effects,
    #[route(label = "Shader playground", icon = color_icons::DESIGN_IDEAS)]
    ShaderPlayground,
    #[route(label = "Component kit", icon = color_icons::DESIGN_IDEAS)]
    ComponentKit,
    #[route(label = "CUI showcase", icon = color_icons::DESIGN_IDEAS)]
    CuiShowcase,
    #[route(label = "Node editor", icon = color_icons::DESIGN_IDEAS)]
    NodeEditor,
    #[route(label = "Diff viewer", icon = color_icons::CHAT)]
    DiffViewer,
    #[route(id = "kubai-icons", label = "Kubai Icons", icon = color_icons::DESIGN_IDEAS)]
    KubaiIcons,
}
