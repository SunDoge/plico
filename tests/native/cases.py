"""Cargo targets and libtest filters shared by the local and CI tasks."""

import os
import sys
from typing import NamedTuple


class Case(NamedTuple):
    package: str
    targets: tuple
    args: tuple


def case(package, *tests, lib=False, examples=(), args=()):
    targets = [("lib", "lib")] if lib else []
    targets.extend(("test", name) for name in tests)
    targets.extend(("example", name) for name in examples)
    return Case(package, tuple(targets), tuple(args))


UI = [
    case("plico-tree", "closed_loop", "component", "virtual_list", lib=True, examples=["allocations"]),
    case("plico-renderer", lib=True, args=["svg::raster::"]),
    case("plico-kubai", "icons"),
    case("plico-sakuga", "controls"),
    case("plico-ui", "desktop"),
    case("plico-shadcn", "nova", "nova_motion"),
]

DESKTOP_FEATURES = [
    "plico-shell/file-watch",
    "plico-shell/single-instance",
    "plico-shell/dialogs",
    "plico-shell/desktop-integration",
]
DESKTOP = [
    *UI,
    case(
        "plico-tree",
        "presentation",
        "popup_motion",
        "inputs",
        "discrete_controls",
        "tree_keyboard",
        "menu",
        "scroll",
        "source_transaction",
        "text_editing",
    ),
    case(
        "plico-desktop",
        "svg_assets",
        "toggles",
        "native_surface",
        "tree_capture",
        "interactive_glass",
        "persisted_state",
    ),
    case(
        "gallery",
        "sidebar",
        "component_state",
        "retained_controls",
        "retained_frame",
        "retained_effects",
        "retained_liquid_showcase",
        "theme_transition",
        lib=True,
        examples=["code_editor", "zoom"],
    ),
    case("plico-gamepad", lib=True),
    case(
        "plico-shell",
        lib=True,
        args=[
            "watch::",
            "single_instance::",
            "system::tests",
            "app::clipboard",
            "app::tests::services",
            "app::native::menu",
            "accessibility::tests",
        ],
    ),
    case("plico-shell", lib=True, args=["desktop::tests::"]),
]

IGNORED = ("--ignored", "--skip", "profile_")
SERIAL = (*IGNORED, "--test-threads=1")
GPU = [
    case(
        "plico-wgpu",
        "renderer_gpu",
        args=[
            "pixel_snap::",
            "analytic_clips::",
            "shadow_pixels::",
            "style_presentation::",
            *SERIAL,
        ],
    ),
    case("plico-wgpu", "renderer_gpu", args=["svg_visibility::", *SERIAL]),
    case("plico-wgpu", "renderer_gpu", args=["occlusion::", *SERIAL]),
    case("plico-wgpu", lib=True, args=["scene::scroll_damage_tests", "--include-ignored"]),
    case(
        "plico-wgpu",
        lib=True,
        args=[
            "opacity_only_reuses_layer",
            "overlapping_opacity_group",
            "continuous_outer_shadow",
            "renderer::occlusion::tests::",
            *SERIAL,
        ],
    ),
    case(
        "plico-desktop",
        "materials",
        "preview_session",
        "style_trajectory",
        args=["--include-ignored", "--test-threads=1"],
    ),
    case(
        "plico-desktop", "capture_wgpu", args=["hosted_scene_fragments_match_full_paint_pixels", "--ignored"]
    ),
    case("plico-wgpu", lib=True, args=["renderer::image_liveness_tests", "--include-ignored"]),
    case("plico-wgpu", "renderer_gpu", args=["image_mip_demand::", *IGNORED]),
    case("plico-wgpu", "renderer_gpu", args=["scene_nv12", "--ignored"]),
    case("plico-desktop", lib=True, args=["capture::retained", "--ignored"]),
    case("plico-wgpu", lib=True, args=["idle_resources_arm_once", "occlusion_shortens_idle_timeout"]),
    case("plico-render", "image_sequence", "soundtrack", "video_formats", args=["--ignored"]),
    case("plico-game", "camera", lib=True, args=["--include-ignored"]),
]

# The headless Gallery media component must stay free of the desktop feature.
DESKTOP_MEDIA_FEATURES = ["plico-video/gstreamer", "gallery/gstreamer", "framebank/video"]
DESKTOP_MEDIA = [
    case("plico-video", "gstreamer_playback", args=["--ignored", "--skip", "gstreamer_gpu"]),
    case("gallery", "gstreamer_video", args=["--ignored"]),
    case("framebank", lib=True, args=["--ignored"]),
]
GPU_MEDIA_FEATURES = ["plico-video/gstreamer-wgpu", "plico-render/linux-gstreamer"]
GPU_MEDIA = [
    case("plico-video", lib=True),
    case("plico-video", "gstreamer_playback", args=["gstreamer_gpu", "--ignored"]),
    case("plico-render", "linux_encoder", args=["--include-ignored"]),
]

if sys.platform == "linux":
    DESKTOP.append(case("plico-window-wayland", lib=True))
    if os.environ.get("PLICO_TEST_WESTON") == "1":
        DESKTOP.append(
            case(
                "plico-window-wayland",
                lib=True,
                args=[
                    "--ignored",
                    "--exact",
                    "test_weston::window_presents_at_output_scale_after_resize_and_recreation",
                ],
            )
        )
    DESKTOP.extend([case("plico-window", lib=True), case("plico-shell", "wayland_dialog")])
    GPU.extend(
        [
            case(
                "plico-wgpu",
                "renderer_gpu",
                lib=True,
                args=[
                    "positioned_glyph_pressure_keeps_live_tiles",
                    "positioned_glyph_cards_keep_rasters",
                    "glyph_atlas::positioned_glyphs",
                    "glyph_atlas::native_bitmaps_survive",
                    *IGNORED,
                ],
            ),
            case("gallery", "wgpu", args=["retained_scale_motion", "liquid_controls_present", *SERIAL]),
            case("gallery", "retained_liquid_showcase", args=["showcase_renders_centered", *IGNORED]),
        ]
    )
