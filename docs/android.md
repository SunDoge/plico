# Android

The Android counter uses the same Plico widgets, runtime and wgpu rendering as
desktop applications. Its NativeActivity entry point passes a frame source to
`plico_android::run`. The host keeps the source alive across surface recreation.
It polls NativeActivity through `android-activity` and requests a single
Choreographer callback when drawing is needed. Losing the native window
cancels active touches and releases the GPU surface before returning to Android.

The host provides the full window viewport. NativeActivity's content rectangle and
Android 11+ WindowInsets supply safe-area edges, including the IME over an edge-to-edge window. The layout root keeps ordinary content clear of system
bars and the keyboard. Overlays can cover the entire window and read
`cx.safe_area()` when positioning controls. The mobile bottom bar, drawer, sheet
and action sheet consume these insets automatically. On a 540×960 Android 12 Redroid
x86_64 display at 1.25× density, the status and navigation bars measured 24 and
48 logical pixels. Opening LatinIME changed the bottom inset to 355.2 logical
pixels and hid the bottom bar. Dismissing the keyboard restored the selected
destination and its touch target without changing the 432×768 viewport.

## System back

Android dismisses the software keyboard first. When it delivers a committed back
action to Plico, the focused overlay receives Escape. If Escape is unhandled,
the application receives BrowserBack through its usual key handler. For navigation
history, return `router.handle_key_event(event)` from `on_unhandled_key`.
At the root, an unhandled back moves the task to the background. Reopening it
resumes the existing Activity.

The example packages its Activity with `android:launchMode="singleTask"` and
`android:enableOnBackInvokedCallback="true"` on the application. Include these
settings in other applications using the bridge. Android 13 uses the committed-back
callback. On Android 14+, the bridge also forwards the system’s predictive-back
progress to the visible router. Declare pages through `router.view().show(...)`
with `RouterTransition::Auto` to enable the preview. The current page moves up
to 35% of the viewport while the previous page appears beneath it. Cancelling
returns the page over 250 ms. Committing continues from the displayed position.
Reduced motion, an active modal, or a focused Escape binding suppresses the preview.

Android 12 and 15 x86_64 emulator checks covered IME dismissal, modal dismissal,
navigation history, task backgrounding and hot resumption. The controlled
Gallery test exercises preview geometry, cancellation, commit continuity and RTL.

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

Run `mise run test:android` from the repository root with both Rust targets, a JDK and the Android 35 platform installed. Set `ANDROID_HOME` to the SDK directory. The suite tests
the shared platform contracts, type-checks the app for both ABIs and checks
the resolved dependency graphs. It also compiles the Java Activity and runs the SDK-specific permission mapping on the JVM. Set `ANDROID_SERIAL` to an unlocked x86_64 test emulator to exercise runtime permission dialogs and Activity teardown. Both the Android app and the standalone `plico-wgpu/surface` renderer build without Winit.

## Material weather example

With the same SDK, NDK and cargo-apk setup as the counter, run

```sh
scripts/build-android.sh material-weather
adb install -r target/debug/apk/material-weather.apk
adb shell am start -W -n dev.plico.weather/dev.plico.PlicoActivity
```

The sample uses offline forecasts and keeps the selected place, temperature
unit and appearance in memory. Tap Places to change cities or Settings to
change units. System Back returns to Today from either destination. The moon
button switches the landscape and theme together. PlicoActivity updates
system bar icon contrast from the opaque frame background on theme changes.

Use the top-left drawer to navigate, or the bottom bar to switch destinations.
On Today, change between hourly and five-day forecasts. Weather details opens
a draggable sheet with a note editor. Places filters cities as you type. Its
floating button opens a date picker. Confirming a new date shows a snackbar.
Settings includes a reset confirmation. The note and trip date are session-local.
