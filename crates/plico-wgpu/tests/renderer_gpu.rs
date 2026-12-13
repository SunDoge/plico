//! Shared integration test binary for renderer regressions.

#[path = "support/image_fixture.rs"]
mod image_fixture;
#[cfg(all(feature = "system-text", target_os = "linux"))]
#[path = "../../../tests/support/key.rs"]
mod key_events;
#[path = "support/render_fixture.rs"]
mod render_fixture;
#[path = "support/scene_fixture.rs"]
mod scene_fixture;
#[path = "support/target_fixture.rs"]
mod target_fixture;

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
