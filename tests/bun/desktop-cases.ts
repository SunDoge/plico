import type { Selection } from "./compiled";
import { cargoTest } from "./suite";

export function desktopPackageTests() {
  cargoTest("Markdown native text stack", "-p", "plico-markdown", "--all-targets", "--all-features");
  cargoTest("renderer application", "-p", "plico-render", "--all-targets", "--all-features");
}

export const desktopCases: Selection[] = [
  {
    title: "retained tree identity, layout, input, and rendering",
    package: "plico-tree",
    targets: [{ test: "closed_loop" }, { test: "component" }, { test: "presentation" }, { test: "popup_motion" }, { test: "inputs" }, { test: "discrete_controls" }, { test: "menu" }, { test: "scroll" }, { test: "source_transaction" }],
  },
  {
    title: "desktop SVG lifetimes, toggles, and native surfaces",
    package: "plico-desktop",
    targets: [{ test: "svg_assets" }, { test: "toggles" }, { test: "native_surface" }, { test: "tree_capture" }, { test: "interactive_glass" }],
  },
  {
    title: "desktop Gallery host, navigation, sidebar motion, and hosted editor input and zoom",
    package: "gallery",
    directory: "apps",
    targets: ["lib", { test: "sidebar" }, { test: "component_state" }, { test: "retained_controls" }, { test: "retained_frame" }, { test: "retained_effects" }, { test: "retained_liquid_showcase" }, { test: "theme_transition" }, { example: "code_editor" }, { example: "zoom" }],
  },
  {
    title: "desktop controller state and connection lifetimes",
    package: "plico-gamepad",
    targets: ["lib"],
  },
  {
    title: "named filesystem subscriptions and AccessKit tree updates",
    package: "plico-shell",
    targets: ["lib"],
    args: ["watch::", "accessibility::tests"],
  },
];

export const desktopMediaCases: Selection[] = [
  {
    title: "GStreamer native video playback, seeks, and HTTP",
    package: "plico-video",
    targets: [{ test: "gstreamer_playback" }],
    args: ["--ignored", "--skip", "gstreamer_gpu"],
  },
  {
    title: "Gallery GStreamer component preroll and playback",
    package: "gallery",
    directory: "apps",
    targets: [{ test: "gstreamer_video" }],
    args: ["--ignored"],
  },
  {
    title: "Framebank in-app GStreamer video preview",
    package: "framebank",
    directory: "apps",
    targets: ["lib"],
    args: ["--ignored"],
  },
];

export const desktopMediaFeatures = ["plico-video/gstreamer", "gallery/gstreamer", "framebank/video"];
