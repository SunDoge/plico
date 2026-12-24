#!/usr/bin/env python3
"""Linux link audit for standalone release consumers. Requires nm and strip."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target/service-audit")).resolve()
# Match entry points. A shared monomorphization (e.g. a thread trampoline)
# can retain an unrelated service name in its demangled generic arguments.
MARKERS = {
    "clipboard": "App>::clipboard_effect",
    "dialogs": "App>::dialog_effect",
    "notifications": "App>::notification_effect",
    "open_url": "App>::url_effect",
    "context_menus": "Desktop>::open_popup",
    "drag_previews": "App>::drag_preview",
    "display_idle": "PortalInhibit>::sync",
    "system_preferences": "linux_preferences::watch_async::{closure#0}",
    "accessibility": "drop_glue::<plico_shell::accessibility::AccessibilityState>",
}
HELLO = """use plico_tree::prelude::*;
use plico_desktop::*;
struct Hello;
impl TreeView for Hello {
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        text("Hello, world!").show(ui);
    }
}
fn main() -> Result<(), DesktopError> {
    let options = plico_desktop::WindowOptions::new().title("Hello");
    CALL
}
"""


def audit(project):
    bins = project / "src/bin"
    bins.mkdir(parents=True)
    shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
    manifest = project / "Cargo.toml"
    manifest.write_text(f"""[package]
name = "desktop-service-audit"
version = "0.0.0"
edition = "2024"
[features]
default = ["plico-desktop/wgpu"]
portable-dictionaries = ["plico-desktop/portable-dictionaries"]
[dependencies]
plico-desktop = {{ default-features = false, path = "{ROOT}/crates/plico-desktop" }}
plico = {{ path = "{ROOT}/crates/plico" }}
plico-tree = {{ path = "{ROOT}/crates/plico-tree" }}
""")
    cases = {
        "base": ("DesktopServices::new()", set()),
        # A custom frame source can be handed to a persistence extension even
        # before the view declares its first named slot. The convenience
        # runner has no such extensions.
        "checkpoints": (
            "DesktopServices::new().run_source("
            "plico_tree::TreeSource::with_clock(Hello, plico::SystemClock::default()), options)",
            set(),
        ),
        "forwarded": (
            "DesktopServices::new().run_source("
            "ZoomSource::new(Box::new(plico_tree::TreeSource::transient(Hello))), options)",
            set(),
        ),
        "erased": (
            "DesktopServices::new().run_windows("
            "vec![(Box::new(plico_tree::TreeSource::transient(Hello)), options)], "
            "EventLoopOptions::default()).map(|_| ())",
            set(),
        ),
        "automatic": ("run_tree(Hello, options)", set(MARKERS)),
        "native_text": ("DesktopServices::new().native_text_only()", set()),
        "native_password": ("DesktopServices::new().native_text_only()", set()),
        "svg": ("DesktopServices::new()", set()),
        "full": ("DesktopServices::full()", set(MARKERS)),
        "interactive": ("DesktopServices::interactive()", {"accessibility", "system_preferences"}),
    }
    for name in MARKERS:
        cases[name] = (f"DesktopServices::new().{name}()", {name})
    for name, (call, _) in cases.items():
        if name not in ("automatic", "checkpoints", "forwarded", "erased"):
            call = f"run_tree_with_services(Hello, options, {call})"
        source = HELLO.replace("CALL", call)
        if name == "native_password":
            source = source.replace('text("Hello, world!")', 'password_input("Password", &plico::TextBuffer::secret())')
        if name == "svg":
            source = source.replace('text("Hello, world!")', 'svg(&ICON)')
            source += """
static ICON: plico::SvgAsset = plico::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12"><path d="M0 0h12v12Z"/></svg>"#
);
"""
        (bins / f"audit_{name}.rs").write_text(source)

    # Cargo resolves optional dependencies before the linker can strip services.
    # Check this outside the workspace to avoid feature unification from other apps.
    dbus = {"zbus", "ashpd", "accesskit_unix"}
    turbo = {"libjpeg-turbo-rs"}
    x11 = {"plico-window-x11", "x11rb"}
    optional = {
        "app-host": {"plico-app-host"},
        "clipboard": {"arboard", "clipboard-rs"},
        "open-url": {"open"},
        "dialogs": {"rfd"},
        "notifications": {"notify-rust"},
        "file-watch": {"notify", "cap-primitives"},
        "single-instance": {"interprocess"},
    }
    wayland = {"plico-window-wayland"}
    both = x11 | wayland
    isolated = ["--no-default-features", "--features"]
    for args, expected in [
        ([], dbus | both),
        *((["--features", f"plico-desktop/{feature}"], dbus | both | deps)
          for feature, deps in optional.items()),
        ([*isolated, "plico-desktop/app-host"], {"plico-app-host"}),
        ([*isolated, "plico-desktop/wgpu-core"], both),
        ([*isolated, "plico-desktop/wayland,plico-desktop/linux-dbus"], dbus | wayland),
        ([*isolated, "plico-desktop/x11,plico-desktop/linux-dbus"], dbus | x11),
        (["--features", "plico-desktop/jpeg-thumbnails"], dbus | both | turbo),
    ]:
        tree = subprocess.check_output(
            ["cargo", "tree", "-e", "normal", "--prefix", "none", *args],
            cwd=project, text=True,
        )
        packages = {line.split()[0] for line in tree.splitlines() if line}
        if "wl-clipboard-rs" in packages:
            raise SystemExit(f"Redundant Wayland clipboard implementation for {args}")
        found = packages & (dbus | turbo | both).union(*optional.values())
        if found != expected:
            raise SystemExit(f"Unexpected optional dependencies for {args}: {found} != {expected}")

    apple = subprocess.check_output(
        ["cargo", "tree", "--target", "aarch64-apple-darwin", "-e", "normal,build",
         "--features", "plico-desktop/desktop-integration", "--prefix", "none"],
        cwd=project, text=True,
    )
    notification_stack = {line.split()[0] for line in apple.splitlines() if line} & {
        "objc2-user-notifications", "notify-rust", "mac-notification-sys",
    }
    if notification_stack != {"objc2-user-notifications"}:
        raise SystemExit(f"Unexpected macOS notification dependencies: {notification_stack}")

    # A desktop host supplies its own frame source. Don't serialize the Linux
    # window driver builds behind the standalone Tree convenience adapter.
    consumers = subprocess.check_output(
        ["cargo", "tree", "-e", "normal", "-i", "plico-tree", "--depth", "1", "--prefix", "none"],
        cwd=project, text=True,
    )
    for line in consumers.splitlines():
        if line.startswith("plico-window-"):
            raise SystemExit(f"Window driver depends on the UI tree: {line}")

    def build(*extra):
        subprocess.run(
            ["cargo", "build", "--manifest-path", manifest, "--target-dir", TARGET, "--release", *extra],
            cwd=project, check=True,
            env=dict(os.environ, CARGO_PROFILE_RELEASE_STRIP="none", CARGO_PROFILE_RELEASE_LTO="false"),
        )

    def inspect(name, binary):
        stripped = project / name
        subprocess.run(["strip", "-o", stripped, binary], check=True)
        print(f"{name:24} {stripped.stat().st_size / 2**20:6.2f} MiB")
        return subprocess.check_output(["nm", "-C", "--defined-only", binary], text=True)

    build("--features", "plico-desktop/clipboard,plico-desktop/dialogs,plico-desktop/notifications,plico-desktop/open-url")
    failed = False
    base = TARGET / "release/audit_base"
    for name, (_, expected) in cases.items():
        symbols = inspect(name, TARGET / "release" / f"audit_{name}")
        if ("rmp_serde::" in symbols) != (name == "checkpoints"):
            print("  unexpected checkpoint codec linkage")
            failed = True
        if "::text::inline_target::declare" in symbols:
            print("  unexpected inline link declaration in a plain desktop window")
            failed = True
        # The clipboard also encodes PNG. Check the reserved-file handler,
        # not whether the png crate is reachable at all.
        if ("plico_shell::renderer::write_png_file" in symbols) != (name in ("forwarded", "erased")):
            print("  unexpected source screenshot handler linkage")
            failed = True
        if name == "base" and "wgpu_hal::gles::egl::Instance" in symbols:
            print("  unexpected GLES backend in the Vulkan build")
            failed = True
        if name in ("base", "native_text", "native_password"):
            # Explicit password reveal must keep its private shaper even if
            # ordinary labels use system text exclusively.
            if (" plico_renderer::text::shape\n" in symbols) != (name != "native_text"):
                print("  unexpected portable shaper linkage")
                failed = True
        # Dialogs can bring their own icons. Only compare the minimal pair.
        if name in ("base", "svg") and (" resvg::render\n" in symbols) != (name == "svg"):
            print("  unexpected SVG rasterizer linkage")
            failed = True
        if "icu_segmenter::word::WordSegmenter>::new_dictionary" in symbols:
            print("  unexpected portable dictionary in system text build")
            failed = True
        found = {key for key, suffix in MARKERS.items() if suffix + "\n" in symbols}
        if found != expected:
            print(f"  missing {expected - found}, unexpected {found - expected}")
            failed = True
    # Rebuild only the minimal consumer for each opt-in dependency.
    build("--bin", "audit_base", "--features", "plico-desktop/gles")
    symbols = inspect("base + GLES", base)
    if "wgpu_hal::gles::egl::Instance" not in symbols:
        print("  missing requested GLES backend")
        failed = True
    build("--bin", "audit_base", "--features", "portable-dictionaries")
    symbols = inspect("base + dictionaries", base)
    if "icu_segmenter::word::WordSegmenter>::new_dictionary" not in symbols:
        print("  missing requested portable dictionary")
        failed = True
    if failed:
        raise SystemExit("Service linkage changed. Inspect the entry points with nm -C.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        audit(Path(directory))
