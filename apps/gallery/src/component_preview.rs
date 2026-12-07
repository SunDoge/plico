//! Focused examples shared by the Gallery browser host and component documentation.
//! Every Rust file in `component_preview/` supplies one `preview` function.

use plico::Theme;

type TreePreviewFn = fn(&mut plico_tree::Ui<'_>);

include!(concat!(env!("OUT_DIR"), "/component_previews.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentPreview(usize);

impl ComponentPreview {
    pub fn slugs() -> impl ExactSizeIterator<Item = &'static str> {
        PREVIEWS.iter().map(|(slug, _)| *slug)
    }

    pub fn retained_slugs() -> impl ExactSizeIterator<Item = &'static str> {
        Self::slugs()
    }

    pub fn labels() -> &'static [&'static str] {
        LABELS
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn slug(self) -> &'static str {
        PREVIEWS[self.0].0
    }

    pub fn from_index(index: usize) -> Option<Self> {
        (index < PREVIEWS.len()).then_some(Self(index))
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        PREVIEWS
            .iter()
            .position(|(name, _)| *name == slug)
            .map(Self)
    }

    pub fn from_label(label: &str) -> Option<Self> {
        LABELS.iter().position(|&name| name == label).map(Self)
    }

    /// The standalone player still uses the original media lifecycle.
    pub fn uses_legacy_video(self) -> bool {
        self.slug() == "video"
            && cfg!(any(
                target_arch = "wasm32",
                all(
                    feature = "gstreamer",
                    any(
                        target_os = "linux",
                        target_os = "macos",
                        target_os = "windows"
                    )
                )
            ))
    }

    /// Owned-tree view used by standalone desktop and Web previews.
    pub fn tree_view(self, theme: Theme) -> Option<PreviewView> {
        Some(PreviewView {
            preview: PREVIEWS[self.0].1,
            theme,
        })
    }

    pub fn show_retained(self, ui: &mut plico_tree::Ui<'_>) {
        use plico_tree::prelude::*;
        column()
            .size_full()
            .padding(16.)
            .align(Align::Center)
            .justify(Justify::Center)
            .background(Color::Surface)
            .show(ui, PREVIEWS[self.0].1);
    }
}

pub struct PreviewView {
    preview: TreePreviewFn,
    theme: Theme,
}

impl PreviewView {
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }
}

impl plico_tree::TreeView for PreviewView {
    fn theme(&self) -> Theme {
        self.theme
    }

    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        use plico_tree::prelude::*;
        column()
            .size_full()
            .padding(16.)
            .align(Align::Center)
            .justify(Justify::Center)
            .background(Color::Surface)
            .show(ui, self.preview);
    }
}
