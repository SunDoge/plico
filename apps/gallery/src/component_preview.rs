//! Focused examples shared by the Gallery browser host and component documentation.
//! Every Rust file in `component_preview/` supplies one `preview` function.
use plico::prelude::*;

type PreviewFn = fn(&mut UiContext<'_>);
type TreePreviewFn = fn(&mut plico_tree::Ui<'_>);

include!(concat!(env!("OUT_DIR"), "/component_previews.rs"));

fn liquid_preview_surface(
    width: f32,
    padding: u16,
    gap: u16,
    color: u32,
) -> impl FnOnce(&mut Style) {
    move |style| {
        style
            .width_percent(100.)
            .max_width(px(width))
            .padding(padding)
            .gap(gap)
            .align(Align::Center)
            .radius(14.)
            .background(Color::Literal(color));
    }
}

fn motion_viewport(width: f32, height: f32) -> impl FnOnce(&mut Style) {
    move |style| {
        style
            .width_percent(100.)
            .max_width(width)
            .height(height)
            .radius(10.)
            .border(1., Color::Border)
            .clip(true);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentPreview(usize);

impl ComponentPreview {
    pub fn slugs() -> impl ExactSizeIterator<Item = &'static str> {
        PREVIEWS.iter().map(|(slug, ..)| *slug)
    }

    pub fn retained_slugs() -> impl Iterator<Item = &'static str> {
        PREVIEWS
            .iter()
            .filter_map(|(slug, _, preview)| preview.map(|_| *slug))
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        PREVIEWS
            .iter()
            .position(|(name, ..)| *name == slug)
            .map(Self)
    }

    pub(crate) fn labels() -> &'static [&'static str] {
        LABELS
    }

    pub(crate) fn from_label(label: &str) -> Option<Self> {
        LABELS.iter().position(|name| *name == label).map(Self)
    }

    pub(crate) fn slug(self) -> &'static str {
        PREVIEWS[self.0].0
    }

    pub(crate) fn show_retained(self, ui: &mut plico_tree::Ui<'_>) {
        if let Some(preview) = PREVIEWS[self.0].2 {
            show_retained(ui, preview);
        }
    }

    /// Owned-tree view used by standalone desktop and Web previews.
    pub fn tree_view(self, theme: Theme) -> Option<PreviewView> {
        Some(PreviewView {
            preview: PREVIEWS[self.0].2?,
            theme,
        })
    }

    #[component]
    pub fn show(self, cx: &mut UiContext) {
        let (_, preview, _) = PREVIEWS[self.0];
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .padding(16)
            .align(Align::Center)
            .justify(Justify::Center)
            .background(Color::Surface)
            .children(preview);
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
        show_retained(ui, self.preview);
    }
}

fn show_retained(ui: &mut plico_tree::Ui<'_>, preview: TreePreviewFn) {
    use plico_tree::prelude::*;
    column()
        .size_full()
        .padding(16.)
        .align(Align::Center)
        .justify(Justify::Center)
        .background(Color::Surface)
        .show(ui, preview);
}

#[component]
#[rustfmt::skip]
pub(super) fn browser(cx: &mut UiContext<'_>) {
    let selected = cx.state(|| String::from("Loading indicators"));
    let mut label = selected.get();
    let title = cx.tr("component-browser", "Component browser");
    column(cx).width_percent(100.).height_percent(100.).gap(8) + |cx| {
        text(cx, title.as_ref()).font_size(22).weight(650);
        combobox_with(
            cx,
            &title,
            &mut label,
            LABELS,
            SuggestionFieldOptions {
                width: Some(280.into()),
                ..Default::default()
            },
        );
        if let Some(preview) = ComponentPreview::from_label(&label) {
            column(cx).grow(1.).min_height(0.).width_percent(100.) + |cx| {
                cx.keyed(preview.slug(), |cx| preview.show(cx));
            };
        }
    };
    selected.set(label);
}
