//! Offscreen comparison of directly sampled YUV planes with an RGBA upload.
#![cfg(not(target_arch = "wasm32"))]

#[path = "video_planes/reference.rs"]
mod reference;

#[path = "video_planes/textures.rs"]
mod textures;

#[path = "video_planes/scene.rs"]
mod scene;
