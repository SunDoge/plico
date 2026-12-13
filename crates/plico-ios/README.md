# Plico iOS host

Call `plico_ios::run(view, font_bytes)` on the main thread with a `TreeView`
and a font that covers your text. The host owns one UIKit window, a Metal
surface and the retained tree. It forwards touch contacts, window metrics,
safe areas and suspend/resume events. Text input, accessibility and platform
effects such as file pickers are still unimplemented.

## Check from the repository root

```sh
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
cargo check --locked -p plico-ios --example ios_counter --target aarch64-apple-ios-sim
cargo check --locked -p plico-ios --example ios_counter --target aarch64-apple-ios
```

## Run the counter on Linux

Set up [x86Sim](https://github.com/x86sim/x86sim) with a booted iPhone
named `plico`. The test used iOS 27.2 and the launcher, SimulatorHID and
openurl from x86Sim revision `8ffd2dad`. The older 0.13.2 binaries need
additional Xcode components for input and installation.

Set `SDKROOT` to the absolute path of an ARM64 iPhoneSimulator SDK.
x86Sim's `build/sdk/sim-sdk.py` can generate the link stubs from the
runtime. If the generated SDK lacks `usr/lib/libc.tbd` or `libm.tbd`,
link each missing name to `libSystem.tbd` in that directory.

```sh
python3 crates/plico-ios/examples/build-simulator.py
x86sim --phone plico install "$PWD/target/ios-simulator/Plico.app"
x86sim --phone plico launch --terminate-running-process dev.naiwa.plicoprobe
x86sim open plico
```

Wait for **Count 0**, tap **Increment** three times and verify **Count 3**.
Tap **Reset** and verify **Count 0**. On a portrait iPhone 17 Pro at
1206 × 2622 the two buttons can also be tapped with
`x86sim --phone plico tap 603 1390` and `x86sim --phone plico tap 603 1620`.

The example build uses a temporary Cargo workspace and a private copy of
wgpu-hal 31.0.1. The simulator aborts when wgpu probes Metal indirect
command buffers. The script disables this optional optimization only for
the simulator. Applications built directly with Cargo still need that
workaround on affected simulators. Physical devices use unmodified wgpu
and have only been checked at compile time.
