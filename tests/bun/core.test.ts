import { cargoTest, commandTest } from "./suite";

if (process.platform === "linux") {
  commandTest("default UI dependency budgets", ["python3", "scripts/check-ui-dependencies.py"]);
}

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
cargoTest("Tyle UI declarations and identity", "-p", "plico-tyle", "--features", "watch,packages,bytecode");
cargoTest("core API documentation", "-p", "plico", "--doc");
