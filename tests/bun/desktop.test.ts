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
  "desktop Gallery host, navigation and sidebar motion",
  "-p",
  "gallery",
  "--lib",
  "--test",
  "sidebar",
  "--test",
  "theme_transition",
);
cargoTest("desktop controller state and connection lifetimes", "-p", "plico-gamepad", "--lib");
cargoTest("named filesystem subscriptions", "-p", "plico-shell", "--lib", "watch::");
cargoTest(
  "AccessKit tree updates",
  "-p",
  "plico-shell",
  "accessibility::tests",
);
