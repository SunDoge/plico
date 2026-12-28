fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    cfg_aliases::cfg_aliases! {
        desktop_target: { any(target_os = "linux", target_os = "windows", target_os = "macos") },
        fallback_host: { not(any(target_arch = "wasm32", desktop_target)) },
        native_system_services: { all(
            not(target_arch = "wasm32"),
            any(not(target_os = "linux"), feature = "linux-dbus")
        ) },
        desktop_gpu: { all(desktop_target, feature = "wgpu") },
        linux_selection: { all(
            target_os = "linux", feature = "wgpu",
            any(feature = "clipboard", feature = "wayland")
        ) },
        gtk3_owner: { all(target_os = "linux", any(feature = "x11-clipboard", feature = "linux-webview")) },
        native_webview: { any(
            all(target_os = "macos", feature = "macos-webview"),
            all(target_os = "linux", feature = "linux-webview"),
            all(target_os = "windows", feature = "windows-webview")
        ) },
    }
}
