import { cargoTest } from "./suite";

// A hosted runner owns the interactive clipboard used by the in-process tests.
const hostedMsvc = process.platform === "win32" && process.env.RUNNER_ENVIRONMENT === "github-hosted";

if (process.platform === "win32") {
  cargoTest(
    "DirectWrite layout, caret, DPI and raster cache",
    "-p", "plico-text", "--features", "windows-text", "--lib",
    "--", "windows_paragraph::tests::shared_native_layout_reuses_color_independent_geometry",
    "windows_paragraph::tests::app_font_registration_is_deduplicated_and_survives_cache_trim",
  );
  cargoTest(
    "native single-instance forwarding and cancellation",
    "-p", "plico-shell", "--features", "single-instance", "--lib", "--", "single_instance::",
  );
  cargoTest("portable update swap, rollback and recovery", "-p", "plico-updater", "--test", "updater");
  cargoTest("Win32 frame, pointer and Shell transfer contracts", "-p", "plico-window-win32", "--lib");
  cargoTest("Media Foundation encodes and decodes real MP4 streams", "-p", "plico-render", "--lib", "output::media_foundation::tests::");
  cargoTest("native read-only Windows camera and microphone consent", "-p", "plico-permissionflow", "--test", "system");
  cargoTest(
    "native SQLite locking and audio output contracts",
    "-p", "plico-sqlite",
    "-p", "plico-audio",
    "--features", "plico-audio/output",
  );
}

// A hosted runner has its own interactive clipboard. Keep local test:windows
// runs from replacing whatever the developer has copied.
if (hostedMsvc) {
  cargoTest(
    "native Windows clipboard retains other processes' selections",
    "-p", "plico-shell", "--lib",
    "windows_clear_only_relinquishes", "--", "--ignored", "--test-threads=1",
  );
}
