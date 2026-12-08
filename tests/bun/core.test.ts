import { cargoTest, commandTest } from "./suite";

commandTest("application widget boundaries", [
  "python3",
  "scripts/check-widget-boundary.py",
]);
commandTest("legacy UI migration boundary", [
  "python3",
  "scripts/check-legacy-v1.py",
]);
commandTest("renderer backend boundaries", [
  "python3",
  "scripts/check-renderer-boundary.py",
]);
commandTest("runtime source boundaries", [
  "python3",
  "scripts/check-runtime-boundary.py",
]);

cargoTest(
  "renderer-independent Rust packages",
  "-p",
  "plico",
  "-p",
  "plico-macros",
  "-p",
  "plico-motion",
  "-p",
  "plico-audio",
  "-p",
  "plico-dev",
  "-p",
  "plico-cli",
  "-p",
  "plico-i18n",
  "-p",
  "plico-platform",
  "-p",
  "plico-sqlite",
  "-p",
  "plico-permissionflow",
  "-p",
  "plico-sf-symbols",
  "-p",
  "plico-netimage",
  "-p",
  "plico-app-host",
  "--all-targets",
  "--all-features",
);
cargoTest("host-decoded video frames", "-p", "plico-video", "--features", "ui", "--lib", "--tests");
cargoTest("core API documentation", "-p", "plico", "--doc");
cargoTest(
  "runtime semantic protocol and headless component interactions",
  "-p",
  "plico-runtime",
  "--lib",
  "--test",
  "test_protocol",
  "--test",
  "text_fields",
  "--test",
  "focus_navigation",
  "--test",
  "loading_visibility",
  "--test",
  "range_slider",
  "--test",
  "drawn_menu_bases",
  "--test",
  "popover_scroll",
  "--test",
  "sibling_layout",
);
