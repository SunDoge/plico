/* No window server required. All state, geometry and draw order live in C. */
#include <plico.h>
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define STR(s) (PlicoBytes){(const uint8_t *)(s), sizeof(s) - 1}
#define CHECK(expr) do { \
    int32_t status = (expr); \
    if (status != PLICO_OK) { \
        fprintf(stderr, "%s failed (%d): %s\n", #expr, status, plico_last_error()); \
        exit(EXIT_FAILURE); \
    } \
} while (0)

enum { W = 256, H = 128 };
static uint8_t pixels[H][W][4];

typedef struct {
    PlicoGpu gpu;
    PlicoResource title;
    int measurements;
} State;

static int32_t measure(void *user, uint32_t index, const PlicoConstraints *constraints,
                       PlicoSize *out) {
    State *state = user;
    assert(index == 1);
    (void)constraints;
    PlicoMetrics metrics;
    CHECK(plico_text_metrics_v1(state->gpu, state->title, 1, &metrics));
    ++state->measurements;
    *out = metrics.size;
    return 0;
}

int main(void) {
    assert(plico_abi_version() == PLICO_ABI_V1);
    State state = {0};
    PlicoLayout layout;
    CHECK(plico_layout_create_v1(&layout));
    CHECK(plico_gpu_create_v1(&state.gpu));
    const PlicoText title = {
        .text = STR("Plico / 你好"), .size = 18, .weight = 600, .rgba = 0xffffffff,
    };
    CHECK(plico_text_create_v1(state.gpu, &title, &state.title));
    const PlicoNode nodes[] = {
        {.direction = PLICO_COLUMN, .gap_y = 8, .padding = {12, 12, 12, 12},
         .width = {1, PLICO_FRACTION}, .height = {1, PLICO_FRACTION}},
        {.measure_revision = 1},
        {.grow = 1},
    };
    PlicoRect rects[3];
    CHECK(plico_layout_compute_v1(layout, nodes, 3, W, H, measure, &state, rects, 3));
    int calls = state.measurements;
    assert(calls && rects[1].x == 12 && rects[1].height > 0);
    assert(rects[2].width == W - 24 && rects[2].y + rects[2].height == H - 12);
    CHECK(plico_layout_compute_v1(layout, nodes, 3, W, H, measure, &state, rects, 3));
    assert(state.measurements == calls);

    const PlicoBytes source = STR(
        "fn plico_effect(uv: vec2f) -> vec4f {"
        "  return vec4f(uv.x, plico.values[0].x, 0.8, 1.0);"
        "}");
    PlicoResource shader;
    CHECK(plico_shader_create_v1(state.gpu, source.data, source.len, PLICO_WGSL_EFFECT, &shader));
    const float values[] = {0.25f};
    const PlicoDraw draws[] = {
        {.kind = PLICO_TEXT, .bounds = rects[1], .resource = state.title},
        {.kind = PLICO_PUSH_CLIP, .bounds = rects[2], .radius = 12},
        {.kind = PLICO_SHADER, .bounds = rects[2], .resource = shader, .values = values, .count = 1},
        {.kind = PLICO_POP},
        {.kind = PLICO_BORDER, .bounds = rects[2], .rgba = 0xffffffff, .radius = 12, .value = 1},
    };
    CHECK(plico_gpu_submit_v1(state.gpu, draws, sizeof(draws) / sizeof(draws[0]), 1, 0x101820ff));
    CHECK(plico_resource_destroy_v1(state.gpu, shader));
    CHECK(plico_resource_destroy_v1(state.gpu, state.title));
    CHECK(plico_gpu_read_rgba_v1(state.gpu, W, H, &pixels[0][0][0], sizeof(pixels)));
    assert(pixels[0][0][0] == 16 && pixels[0][0][1] == 24 && pixels[0][0][2] == 32);
    assert(pixels[90][200][0] > pixels[90][40][0] + 100);
    assert(pixels[90][128][1] >= 62 && pixels[90][128][1] <= 66);
    int ink = 0;
    for (int y = 12; y < rects[2].y - 1; ++y)
        for (int x = 12; x < W - 12; ++x)
            ink += pixels[y][x][0] > 120;
    assert(ink > 20);
    printf("ABI %u, Taffy %d measurements (+0 on repeat), text %d pixels, WGSL %u %u %u\n",
           plico_abi_version(), calls, ink, pixels[90][128][0], pixels[90][128][1], pixels[90][128][2]);
    CHECK(plico_layout_destroy_v1(layout));
    CHECK(plico_gpu_destroy_v1(state.gpu));
    return 0;
}
