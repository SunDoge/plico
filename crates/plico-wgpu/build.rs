fn main() {
    println!("cargo::rerun-if-changed=Cargo.toml");
    if env!("CARGO_PKG_NAME") == "plico-wgpu-bevy" {
        println!("cargo::rustc-cfg=plico_wgpu_30");
    }
    cfg_aliases::cfg_aliases! {
        desktop_target: { any(target_os = "linux", target_os = "windows", target_os = "macos") },
        native_text: { all(feature = "system-text", desktop_target) },
        linux_text: { all(target_os = "linux", feature = "system-text") },
        web_text: { all(feature = "web", target_arch = "wasm32") },
        platform_text: { any(native_text, web_text) },
        system_glyphs: { all(feature = "system-text", any(target_os = "macos", target_os = "windows")) },
        // Texture-only consumers such as Bevy do not own a window swapchain.
        custom_swapchain: { all(
            feature = "surface",
            any(target_os = "windows", all(target_os = "linux", feature = "vulkan-presentation"))
        ) },
    }
}
