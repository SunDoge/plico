//! Shared integration test binary for renderer regressions.

#[path = "support/image_fixture.rs"]
mod image_fixture;
#[path = "support/render_fixture.rs"]
mod render_fixture;
#[path = "support/scene_fixture.rs"]
mod scene_fixture;

/// Shared rendering assertions and the types used to build regression scenes.
mod prelude {
    pub(crate) use crate::render_fixture::assert_pixels;
    pub use crate::render_fixture::{RenderFixture, SceneFixture, renderer_pair};
    pub use kurbo::{Affine, Rect};
    pub use peniko::Color;
    pub use plico_renderer::{Layer, PaintCommand, Scene, ShaderEffect, TextContext};
    pub use plico_renderer::{image::pixel_at, testing::draw_frame};
    pub use plico_wgpu::{Draw, Quad, Renderer};
}

mod affine_images;
mod analytic_clips;
mod backdrop_damage;
mod backdrop_groups;
mod backdrop_prefilter;
mod batching;
mod bitmap_replay;
mod bitmap_visibility;
mod blur;
mod classes;
mod clip_strip;
mod continuous_shadows;
mod corners;
mod effects;
mod erase;
mod fragments;
mod glyph_atlas;
mod glyph_windows;
mod glyphs;
mod gradients;
mod image_mip_demand;
mod images;
mod inset_shadows;
mod join;
mod layer_visibility;
mod layers;
mod native_text;
mod occlusion;
mod path_visibility;
mod pixel_snap;
mod playground;
mod prepared_cache;
mod render;
mod ring_split;
mod scaled_text;
mod scene;
mod selection;
#[path = "shadows.rs"]
mod shadow_pixels;
mod style_presentation;
mod svg_visibility;
mod video_planes;
