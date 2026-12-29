import { cargoTest, commandTest } from "./suite";

function check(name: string, script: string) {
  commandTest(name, ["python3", `scripts/check-${script}.py`]);
}

if (process.platform === "linux") check("default UI dependency budgets", "ui-dependencies");
check("application widget boundaries", "widget-boundary");
check("legacy UI migration boundary", "legacy-v1");
check("renderer backend boundaries", "renderer-boundary");
check("runtime source boundaries", "runtime-boundary");

const core = [
  "plico",
  "plico-macros",
  "plico-audio",
  "plico-cli",
  "plico-i18n",
  "plico-platform",
  "plico-sqlite",
  "plico-permissionflow",
  "plico-sf-symbols",
  "plico-netimage",
  "plico-updater",
  "plico-app-host",
];
cargoTest(
  "renderer-independent Rust packages",
  ...core.flatMap(pkg => ["-p", pkg]),
  "--all-targets",
  "--all-features",
);
cargoTest("host-decoded video frames", "-p", "plico-video", "--features", "ui", "--lib", "--tests");
cargoTest("Tyle UI declarations and identity", "-p", "plico-tyle", "--features", "watch,packages,bytecode");
cargoTest("core API documentation", "-p", "plico", "-p", "plico-updater", "--doc");
