import { commandTest } from "./suite";

commandTest(
  "WASM module roundtrip on the native host",
  [
    "cargo",
    "build",
    "--locked",
    "--profile",
    "ci",
    "-p",
    "plico-wasm",
    "--example",
    "roundtrip",
    "--target",
    "wasm32-unknown-unknown",
  ],
  [
    "cargo",
    "run",
    "--locked",
    "--profile",
    "ci",
    "-p",
    "plico-wasm",
    "--features",
    "host",
    "--example",
    "roundtrip",
    "--",
    "target/wasm32-unknown-unknown/ci/examples/roundtrip.wasm",
  ],
);

commandTest("browser media probe compiles for WebAssembly", [
  "cargo", "build", "--locked", "--profile", "ci", "-p", "plico-video",
  "--example", "browser_probe", "--target", "wasm32-unknown-unknown",
]);
