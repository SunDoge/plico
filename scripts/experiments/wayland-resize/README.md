# Wayland Vulkan resize experiment

This Linux-only experiment builds two copies of services-demo under reports/.
The normal desktop build and the Cargo registry remain unchanged. The patch
targets winit-wayland 0.31.0-beta.4. It exposes source cropping through the
viewport winit already owns. Creating a second viewport on that surface is
invalid. Only test the managed Vulkan path with fractional scaling and
wp_viewporter. The private Vulkan queue path isn't covered.

Run from the workspace root with rsync, patch, Python 3, fakeland and DuckDB on
PATH. Use an absolute RESIZE_TARGET_DIR for a separate reusable Cargo cache.
The default is reports/resize-target. Use VK_DRIVER_FILES to pin a Vulkan ICD
on multi-GPU machines.

```sh
bash scripts/experiments/wayland-resize/build.sh
# Substitute the directory printed by the build.
bash scripts/experiments/wayland-resize/compare.sh reports/resize.XXXXXXXX
```

The exact build configures a swapchain for each new physical size. The reuse
build allows up to 20% headroom per growing axis (448 px maximum). This can
temporarily add up to 44% more pixels on growth. A contraction can retain up
to 25% excess per axis (576 px maximum). The scene, layout and input stay at
the actual size. Direct rendering uses a matching GPU viewport and texture
copies cover only the active rectangle. The compositor crops that rectangle.

After 180 ms without another resize the experiment restores the exact extent
and submits an empty command buffer. This moves first-use allocation work to
the event thread during the pause. RESTORE lines measure that work separately
from redraw. A pause during a gesture can still cause a hitch. Before shipping,
evaluate idle policy, memory use, other drivers and compositors, recovery,
and upstream support for viewport access. The patch is for measurement only.

The comparison checks seven PNGs byte-for-byte, including three sizes during
and after resizing, then a Tab interaction. It runs three sequences of 96
resize requests per variant and requires a clean frame-recorder footer.
A slow client may coalesce requests. The SQL measures CPU time on submitted
resize frames, not displayed FPS. The reconfiguration count excludes idle
restoration. Inspect both the maximum and percentiles for capacity changes.
