//! Focused examples shared by the Gallery browser host and component documentation.
//! Every Rust file in `component_preview/` supplies one `preview` function.
use plico::prelude::*;

type PreviewFn = fn(&mut UiContext<'_>);

include!(concat!(env!("OUT_DIR"), "/component_previews.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentPreview(usize);

impl ComponentPreview {
    pub fn slugs() -> impl ExactSizeIterator<Item = &'static str> {
        PREVIEWS.iter().map(|(slug, _)| *slug)
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        PREVIEWS
            .iter()
            .position(|(name, _)| *name == slug)
            .map(Self)
    }

    #[component]
    pub fn show(self, cx: &mut UiContext) {
        let (_, preview) = PREVIEWS[self.0];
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
