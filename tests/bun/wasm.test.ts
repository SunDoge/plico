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
