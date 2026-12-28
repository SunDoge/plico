import type { Selection } from "./compiled";

const ignored = ["--ignored", "--skip", "profile_"];
const serial = [...ignored, "--test-threads=1"];

function gpuTarget(...targets: Selection["targets"]) {
  return (title: string, ...args: string[]): Selection => ({
    title, package: "plico-wgpu", targets, args,
  });
}

const renderer = gpuTarget({ test: "renderer_gpu" });
const library = gpuTarget("lib");
const both = gpuTarget("lib", { test: "renderer_gpu" });

export const gpuCases: Selection[] = [
  renderer(
    "wgpu pixel snapping, analytic clips, shadows, and retained style motion",
    "pixel_snap::", "analytic_clips::", "shadow_pixels::", "style_presentation::", ...serial,
  ),
  renderer(
    "wgpu SVG atlas preserves pixels through recolor, rotation, and atlas pressure",
    "svg_visibility::", ...serial,
  ),
  renderer("wgpu occlusion preserves covered images, layers and backdrop reads", "occlusion::", ...serial),
  library("wgpu scroll damage matches full replay", "scene::scroll_damage_tests", "--include-ignored"),
  library(
    "wgpu opacity groups crop and reuse rasters, and shadows skip their opaque center",
    "opacity_only_reuses_layer",
    "overlapping_opacity_group",
    "continuous_outer_shadow",
    "renderer::occlusion::tests::",
    ...serial,
  ),
  {
    title: "desktop material, recording and interrupted motion pixels",
    package: "plico-desktop",
    targets: [{ test: "materials" }, { test: "preview_session" }, { test: "style_trajectory" }],
    args: ["--include-ignored", "--test-threads=1"],
  },
  {
    title: "hosted widget scene fragments match full rendering",
    package: "plico-desktop",
    targets: [{ test: "capture_wgpu" }],
    args: ["hosted_scene_fragments_match_full_paint_pixels", "--ignored"],
  },
  library("wgpu texture lifetime and eviction", "renderer::image_liveness_tests", "--include-ignored"),
  renderer("wgpu defers mipmaps until an image is minified", "image_mip_demand::", ...ignored),
  renderer("wgpu NV12 video pixels and retained compositing", "scene_nv12", "--ignored"),
  {
    title: "capture reuses static GPU readbacks and invalidates mutable surfaces",
    package: "plico-desktop",
    targets: ["lib"],
    args: ["capture::retained", "--ignored"],
  },
  library(
    "window idle and occlusion maintenance deadlines",
    "idle_resources_arm_once", "occlusion_shortens_idle_timeout",
  ),
  {
    title: "image sequences, video formats and soundtracks",
    package: "plico-render",
    targets: [{ test: "image_sequence" }, { test: "soundtrack" }, { test: "video_formats" }],
    args: ["--ignored"],
  },
  {
    title: "game loop, player input, camera geometry and pixel-aligned tiles",
    package: "plico-game",
    targets: ["lib", { test: "camera" }],
    args: ["--include-ignored"],
  },
  ...(process.platform === "linux"
    ? [both(
        "positioned glyph atlas and native bitmaps preserve raster pixels",
        "positioned_glyph_pressure_keeps_live_tiles",
        "positioned_glyph_cards_keep_rasters",
        "glyph_atlas::positioned_glyphs",
        "glyph_atlas::native_bitmaps_survive",
        ...ignored,
      ), {
      title: "Gallery Tree placement and Liquid Glass animation on wgpu",
      package: "gallery",
      directory: "apps" as const,
      targets: [{ test: "wgpu" }],
      args: ["retained_scale_motion", "liquid_controls_present", ...serial],
    }, {
      title: "Gallery shader output during centered and stretched glass transitions",
      package: "gallery",
      directory: "apps" as const,
      targets: [{ test: "retained_liquid_showcase" }],
      args: ["showcase_renders_centered", ...ignored],
    }]
    : []),
];

export const gpuMediaCases: Selection[] = [
  {
    title: "GStreamer frame ownership, packing and timeline notifications",
    package: "plico-video",
    targets: ["lib"],
  },
  {
    title: "GStreamer NV12 playback and transparent video fallback",
    package: "plico-video",
    targets: [{ test: "gstreamer_playback" }],
    args: ["gstreamer_gpu", "--ignored"],
  },
  {
    title: "GStreamer system video encoders and audio tracks",
    package: "plico-render",
    targets: [{ test: "linux_encoder" }],
    args: ["--include-ignored"],
  },
];

export const gpuMediaFeatures = ["plico-video/gstreamer-wgpu", "plico-render/linux-gstreamer"];

export const gpuCasesForHost = process.platform === "linux" ? [...gpuCases, ...gpuMediaCases] : gpuCases;
export const gpuFeaturesForHost = process.platform === "linux" ? gpuMediaFeatures : [];
