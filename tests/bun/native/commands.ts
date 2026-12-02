export const nativeTimeout = 20 * 60 * 1000;

export function nativeTests(
  crate: string,
  features: string,
  filter?: string,
  ignored = false,
): string[] {
  return [
    "cargo",
    "test",
    "--color",
    "never",
    "--locked",
    "-p",
    crate,
    "--no-default-features",
    "--features",
    features,
    "--lib",
    ...(filter ? [filter] : []),
    "--",
    ...(ignored ? ["--ignored"] : []),
    "--test-threads=1",
  ];
}

export const gpuCases = [
  ["frame-planning-gpu", "abandoned_prepared_frames_preserve"],
  ["raster-window-gpu", "stable_native_raster_windows_preserve"],
  ["layer-owners-gpu", "encoded_layers_release_scene"],
  ["geometry-trim-gpu", "geometry_trim_releases"],
  ["cache-trim-gpu", "cache_trim_dispatches"],
] as const;

export const liveWindow = [
  "cargo",
  "run",
  "--color",
  "never",
  "--locked",
  "-p",
  "plico-wgpu",
  "--no-default-features",
  "--features",
  "window,system-text",
  "--example",
  "surface-lifecycle",
];
