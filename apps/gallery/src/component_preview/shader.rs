//! Draw a WGSL effect on the canvas backend.
//! @family Materials

use plico::ShaderAsset;
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    static PAINT: ShaderAsset = ShaderAsset::new(
        r#"
        fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
            return vec4<f32>(0.4 + 0.45 * uv.x, 0.25, 0.45 + 0.4 * uv.y, 1.0);
        }
    "#,
    );
    shader(&PAINT).size(228., 126.).radius(16.).clip(true).show(ui).expect("valid gallery WGSL");
}
