#!/usr/bin/env bash
# Run against an explicitly selected x86_64 emulator with its keyguard unlocked.
set -euo pipefail
cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:?}
tools="$sdk/build-tools/35.0.0"
platform="$sdk/platforms/android-35/android.jar"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/classes" "$tmp/lib/x86_64"
javac --release 8 -classpath "$platform" -d "$tmp/classes" crates/plico-android/java/dev/plico/*.java crates/plico-permissionflow/tests/android/CloseProbeActivity.java
mkdir "$tmp/test-classes"
javac --release 8 -classpath "$platform:$tmp/classes" -d "$tmp/test-classes" crates/plico-permissionflow/tests/android/PermissionNamesTest.java
java -classpath "$tmp/test-classes:$tmp/classes:$platform" dev.plico.PermissionNamesTest
if [[ ${1:-} == --host-only ]]; then
    exit 0
fi
serial=${ANDROID_SERIAL:?set ANDROID_SERIAL to the test emulator}
adb=(adb -s "$serial")
[[ $("${adb[@]}" shell getprop ro.product.cpu.abi | tr -d '\r') == x86_64 ]]
package=dev.plico.permissionflow.test
ndk=${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* | sort -V | tail -1)}
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android28-clang"
cargo build --locked --profile ci -p plico-permissionflow --example android_probe --target x86_64-linux-android
target=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')
jar cf "$tmp/bridge.jar" -C "$tmp/classes" .
"$tools/d8" --min-api 28 --lib "$platform" --output "$tmp" "$tmp/bridge.jar"
"$tools/aapt" package -f -M crates/plico-permissionflow/tests/android/AndroidManifest.xml -I "$platform" -F "$tmp/base.apk"
cp "$target/x86_64-linux-android/ci/examples/libandroid_probe.so" "$tmp/lib/x86_64/"
(cd "$tmp" && zip -q -0 base.apk classes.dex lib/x86_64/libandroid_probe.so)
"$tools/zipalign" -P 16 -f 4 "$tmp/base.apk" "$tmp/aligned.apk"
keystore="${ANDROID_USER_HOME:-$HOME/.android}/debug.keystore"
if [[ ! -f "$keystore" ]]; then
    keystore="$tmp/test.keystore"
    keytool -genkeypair -keystore "$keystore" -storepass android -keypass android -alias androiddebugkey -dname CN=PlicoTest -keyalg RSA -validity 1
fi
"$tools/apksigner" sign --ks "$keystore" --ks-pass pass:android --out "$tmp/probe.apk" "$tmp/aligned.apk"
"${adb[@]}" install -t -r "$tmp/probe.apk"
trap '"${adb[@]}" uninstall "$package" >/dev/null; rm -rf "$tmp"' EXIT
"${adb[@]}" shell pm clear "$package"
"${adb[@]}" shell am start -n "$package/dev.plico.PlicoActivity"
python3 crates/plico-permissionflow/tests/android/device.py "$serial" "$package"
