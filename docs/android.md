# Android

The Android counter uses the same Plico widgets, runtime and wgpu rendering as
desktop applications. Its NativeActivity entry point passes a frame source to
`plico_android::run`. The host keeps the source alive across surface recreation.

The host provides the full window viewport and delivers Android's content rectangle
as logical safe-area insets. The layout root keeps ordinary content clear of system
bars and the keyboard. Overlays can cover the entire window and read
`cx.safe_area()` when positioning controls. The mobile bottom bar, drawer, sheet
and action sheet consume these insets automatically. On a 540×960 Android 12 Redroid
x86_64 display at 1.25× density, the status and navigation bars measured 24 and
48 logical pixels. Opening LatinIME changed the bottom inset to 355.2 logical
pixels and hid the bottom bar. Dismissing the keyboard restored the selected
destination and its touch target without changing the 432×768 viewport.

## Run the example

Install the Android SDK platform and build tools for API 35, platform-tools,
an NDK and a JDK. Set `ANDROID_HOME` to the SDK and `ANDROID_NDK_ROOT` to the
installed NDK directory. Start an emulator or connect a device with USB debugging.
From the workspace root run:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-apk --version 0.10.0 --locked
scripts/build-android-counter.sh
adb install -r target/debug/apk/android-counter.apk
adb shell am start -W -n dev.plico.counter/dev.plico.PlicoActivity
```

The debug APK contains ARM64 and x86_64 libraries. Use the counter to check
activation, rotate the device to check layout, and switch away and return to
check surface recreation. The note editor echoes its buffer below the field.
The slider displays the current value below its track. Tap **Increment in 2
seconds** and leave the screen idle to exercise the host's deadline-based
redraw. The count updates when the deadline arrives.

The example has been exercised on an Android 16 x86_64 emulator. ARM64 has
build and packaging coverage. The build script packages the PlicoActivity Java input bridge alongside the native libraries. A focused editor exposes an Android InputConnection and forwards composition, commits and surrounding-text deletion to the Rust event loop. On the Android 16 x86_64 emulator, Fcitx5 Pinyin
was tested by tapping the keys for `nihao`, selecting **你好**, checking the
note echo, and deleting the final character.

The focused note supports plain-text cut, copy and paste through Android's
clipboard. **Open Plico on GitHub** hands an HTTPS link to the system browser.

The shader strip provides a visual check for two render passes. The top half
draws red, green and blue. The lower half samples that background and rotates
its color channels, yielding blue, red and green. The panel below it runs the
gallery's animated fluid-dots shader.

## Regression checks

Run `bun run test:android` from the repository root with both Rust targets installed. It tests
the shared platform contracts, type-checks the app for both ABIs and checks
the resolved dependency graphs. The Android host can use winit while the
`plico-wgpu/surface` renderer can build independently of it.
