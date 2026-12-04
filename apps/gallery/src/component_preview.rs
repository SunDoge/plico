//! Focused examples shared by the Gallery browser host and component documentation.
//! Every Rust file in `component_preview/` supplies one `preview` function.
use plico::prelude::*;

type PreviewFn = fn(&mut UiContext<'_>);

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
        if let Some(index) = LABELS.iter().position(|item| *item == label) {
            column(cx).grow(1.).min_height(0.).width_percent(100.) + |cx| {
                cx.keyed(PREVIEWS[index].0, |cx| ComponentPreview(index).show(cx));
            };
        }
    };
    selected.set(label);
}
