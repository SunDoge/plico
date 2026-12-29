import type { Selection } from "./compiled";
import { cargoTest } from "./suite";

export function desktopPackageTests() {
  cargoTest("Markdown native text stack", "-p", "plico-markdown", "--all-targets", "--all-features");
  cargoTest("renderer application", "-p", "plico-render", "--all-targets", "--all-features");
}

export const desktopFeatures = [
  "plico-shell/file-watch",
  "plico-shell/single-instance",
  "plico-shell/dialogs",
  "plico-shell/desktop-integration",
];

// The focused suite and Desktop CI share both cases and the Cargo invocation.
export const uiCases: Selection[] = [
  {
    title: "component composition, retained work and allocation budgets",
    package: "plico-tree",
    targets: ["lib", { test: "closed_loop" }, { test: "component" }, { test: "virtual_list" }, { example: "allocations" }],
  },
  {
    title: "SVG filter coverage and compatibility with resvg",
    package: "plico-renderer",
    targets: ["lib"],
    args: ["svg::raster::"],
  },
  {
    title: "Kubai motion, retained artwork and Layered raster fidelity",
    package: "plico-kubai",
    targets: [{ test: "icons" }],
  },
  {
    title: "Sakuga controlled values, sibling identity and custom triggers",
    package: "plico-sakuga",
    targets: [{ test: "controls" }],
  },
  {
    title: "Desktop surfaces, Nova controls, motion and idle scheduling",
    package: "plico-ui",
    targets: [{ test: "desktop" }, { test: "nova" }, { test: "nova_motion" }],
  },
];

export const desktopCases: Selection[] = [
  ...uiCases,
  {
    title: "retained tree identity, layout, input, and rendering",
    package: "plico-tree",
    targets: [{ test: "presentation" }, { test: "popup_motion" }, { test: "inputs" }, { test: "discrete_controls" }, { test: "tree_keyboard" }, { test: "menu" }, { test: "scroll" }, { test: "source_transaction" }],
  },
  {
    title: "text editing, password selection, and IME",
    package: "plico-tree",
    targets: [{ test: "text_editing" }],
  },
  {
    title: "desktop SVG lifetimes, toggles, and native surfaces",
    package: "plico-desktop",
    targets: [{ test: "svg_assets" }, { test: "toggles" }, { test: "native_surface" }, { test: "tree_capture" }, { test: "interactive_glass" }, { test: "persisted_state" }],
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
    title: "named filesystem subscriptions, clipboard, native menus, and AccessKit tree updates",
    package: "plico-shell",
    targets: ["lib"],
    args: ["watch::", "single_instance::", "system::tests", "app::clipboard", "app::tests::services", "app::native::menu", "accessibility::tests"],
  },
  {
    title: "desktop tray, notification queue, and wake policy",
    package: "plico-shell",
    targets: ["lib"],
    args: ["desktop::tests::"],
  },
  ...(process.platform === "linux" ? [
    {
      title: "native Wayland window lifecycle, presentation settings, and input protocols",
      package: "plico-window-wayland",
      targets: ["lib"],
    },
    ...(process.env.PLICO_TEST_WESTON === "1" ? [{
      title: "render, resize, and recreate a native Wayland window on Weston",
      package: "plico-window-wayland",
      targets: ["lib"],
      args: ["--ignored", "--exact", "test_weston::window_presents_at_output_scale_after_resize_and_recreation"],
    }] satisfies Selection[] : []),
    {
      title: "native window dialog parent lifetimes",
      package: "plico-window",
      targets: ["lib"],
    },
    {
      title: "native Wayland dialogs start without GTK linked",
      package: "plico-shell",
      targets: [{ test: "wayland_dialog" }],
    },
  ] satisfies Selection[] : []),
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
