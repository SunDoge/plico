fn main() {
    for name in ["placebo.c", "decoder.c", "decoder.h"] {
        println!("cargo:rerun-if-changed=src/{name}");
    }
    let mut build = cc::Build::new();
    for package in [
        "libplacebo",
        "vulkan",
        "libavformat",
        "libavcodec",
        "libavutil",
    ] {
        let library = pkg_config::probe_library(package)
            .expect("install libplacebo, Vulkan, and FFmpeg development headers");
        for path in library.include_paths {
            build.include(path);
        }
    }
    build
        .std("gnu11")
        .file("src/decoder.c")
        .file("src/placebo.c")
        .compile("placebo_probe");
}
