/* One GPU submission. Compute scales a color, then a triangle samples an
 * uploaded texture and uses the result as its tint. No host synchronization
 * is needed between the two passes or before drawing the resulting texture. */
#include <plico.h>
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>

#define BYTES(a) (const uint8_t *)(a), sizeof(a)
#define WGSL(a) (const uint8_t *)(a), sizeof(a) - 1
#define CHECK(expr) do { \
    int32_t status = (expr); \
    if (status) { \
        fprintf(stderr, "%s failed (%d): %s\n", #expr, status, plico_last_error()); \
        exit(EXIT_FAILURE); \
    } \
} while (0)

static const char compute[] =
    "@group(0) @binding(0) var<storage,read_write> tint: vec4f;"
    "@group(0) @binding(1) var<uniform> factor: vec4f;"
    "@compute @workgroup_size(1) fn cs_main() { tint = tint * factor; }";

static const char triangle[] =
    "@group(0) @binding(0) var<storage,read> tint: vec4f;"
    "@group(0) @binding(1) var image: texture_2d<f32>;"
    "@group(0) @binding(2) var linear_filter: sampler;"
    "@vertex fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {"
    "  let corners = array<vec2f, 3>(vec2f(-1,-1), vec2f(1,-1), vec2f(0,1));"
    "  return vec4f(corners[index], 0, 1);"
    "}"
    "@fragment fn fs_main() -> @location(0) vec4f {"
    "  return tint * textureSample(image, linear_filter, vec2f(0.5));"
    "}";

static PlicoResource draw(PlicoGpu gpu, PlicoSize viewport, float scale) {
    PlicoResource tint, factor, sampled, target, cs, render, cs_group, render_group;
    const float color[] = {1, 0.5f, 1, 1};
    const float factors[] = {0.25f, 1, 0.75f, 1};
    const uint8_t pixel[] = {255, 255, 128, 255};
    CHECK(plico_buffer_create_v1(gpu, PLICO_STORAGE, sizeof(color), &tint));
    CHECK(plico_buffer_create_v1(gpu, PLICO_UNIFORM, sizeof(factors), &factor));
    CHECK(plico_buffer_write_v1(gpu, tint, 0, BYTES(color)));
    CHECK(plico_buffer_write_v1(gpu, factor, 0, BYTES(factors)));
    CHECK(plico_texture_create_v1(gpu, 1, 1, &sampled));
    CHECK(plico_texture_write_v1(gpu, sampled, BYTES(pixel)));
    CHECK(plico_texture_create_v1(gpu, 64, 64, &target));
    CHECK(plico_pipeline_create_v1(gpu, PLICO_COMPUTE, WGSL(compute), &cs));
    CHECK(plico_pipeline_create_v1(gpu, PLICO_RENDER, WGSL(triangle), &render));
    const PlicoResource cs_args[] = {tint, factor};
    const PlicoResource render_args[] = {tint, sampled, 0};
    CHECK(plico_bindings_create_v1(gpu, cs, cs_args, 2, &cs_group));
    CHECK(plico_bindings_create_v1(gpu, render, render_args, 3, &render_group));
    const PlicoPass passes[] = {
        {.pipeline = cs, .bindings = cs_group, .x = 1, .y = 1, .z = 1},
        {.pipeline = render, .bindings = render_group, .target = target, .x = 3, .y = 1},
    };
    CHECK(plico_gpu_execute_v1(gpu, passes, 2));
    const PlicoDraw surface = {
        .kind = PLICO_TEXTURE, .bounds = {0, 0, viewport.width, viewport.height}, .resource = target
    };
    CHECK(plico_gpu_submit_v1(gpu, &surface, 1, scale, 0x171821ff));
    return tint;
}

#ifdef WINDOW_TEST
static int32_t frame(void *user, const PlicoFrame *f, uint32_t *next_ms) {
    int *frames = user;
    if ((*frames)++ == 0) {
        draw(f->gpu, f->size, f->scale);
        *next_ms = 0;
    } else {
        CHECK(plico_window_command_v1(f->window, PLICO_CLOSE, NULL, 0));
    }
    return 0;
}
#endif

int main(void) {
    PlicoGpu gpu;
    CHECK(plico_gpu_create_v1(&gpu));
#ifdef WINDOW_TEST
    int frames = 0;
    const PlicoWindowOptions options = {
        .width = 320, .height = 200, .flags = PLICO_DIRECT_GPU,
        .on_frame = frame, .user = &frames
    };
    CHECK(plico_window_run_v1(gpu, &options));
    assert(frames >= 2);
    puts("Shared native window device passed");
#else
    PlicoResource tint = draw(gpu, (PlicoSize){64, 64}, 1);
    float value[4];
    CHECK(plico_buffer_read_v1(gpu, tint, 0, (uint8_t *)value, sizeof(value)));
    assert(value[0] == 0.25f && value[1] == 0.5f && value[2] == 0.75f && value[3] == 1);
    uint8_t pixels[64][64][4];
    CHECK(plico_gpu_read_rgba_v1(gpu, 64, 64, &pixels[0][0][0], sizeof(pixels)));
    const uint8_t *center = pixels[32][32];
    assert(center[0] == 64 && center[1] == 128 && center[2] == 96 && center[3] == 255);
    assert(pixels[1][1][0] == 0x17);
    printf("wgpu compute + render passed: %u %u %u\n", center[0], center[1], center[2]);
#endif
    CHECK(plico_gpu_destroy_v1(gpu));
    return 0;
}
