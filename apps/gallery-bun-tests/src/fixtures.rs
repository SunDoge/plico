use gallery::component_preview::ComponentPreview;
use napi_derive::napi;

#[napi]
pub fn preview_names() -> Vec<String> {
    ComponentPreview::slugs().map(str::to_owned).collect()
}
