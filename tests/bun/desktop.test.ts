import { cargoTest } from "./suite";

cargoTest(
  "Markdown native text stack",
  "-p",
  "plico-markdown",
  "--all-targets",
  "--all-features",
);
cargoTest(
  "renderer application",
  "-p",
  "plico-render",
  "--all-targets",
  "--all-features",
);
cargoTest(
  "desktop SVG lifetimes and toggle behavior",
  "-p",
  "plico-desktop",
  "--test",
  "svg_assets",
  "--test",
  "toggles",
  "--test",
  "native_surface",
);
cargoTest(
  "desktop Gallery navigation and sidebar motion",
  "-p",
  "gallery",
  "--test",
  "sidebar",
  "--test",
  "theme_transition",
  "--test",
  "component_kit",
);
cargoTest(
  "AccessKit tree updates",
  "-p",
  "plico-shell",
  "accessibility::tests",
);
