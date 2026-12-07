//! Application components use public context-first constructors, like any widget library.
use plico::widgets::button;
use plico::{Response, SvgAsset, UiContext, component};

/// An application component; SVG inherits the button's foreground color.
#[component]
pub fn icon_button(
    cx: &mut UiContext,
    label: &str,
    image: &SvgAsset,
    enabled: bool,
    primary: bool,
) -> Response {
    button(cx)
        .icon(image)
        .text(label)
        .disabled(!enabled)
        .when(primary, |control| control.primary())
        .response()
}
