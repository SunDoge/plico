/* Consumer-side contracts. Compile against the installed header and libraries. */
#include <plico.h>
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#define LENGTH(a) (sizeof(a) / sizeof((a)[0]))
#define STR(s) (const uint8_t *)(s), sizeof(s) - 1

static void check_text(PlicoGpu gpu) {
    PlicoResource label = 0;
    PlicoText text = {.text = {STR("a你好b")}, .size = 20, .rgba = 0xff};
    assert(!plico_text_create_v1(gpu, &text, &label));
    PlicoMetrics metrics;
    assert(!plico_text_metrics_v1(gpu, label, 1.5f, &metrics));
    assert(metrics.size.width > 0 && metrics.first_baseline > 0);
    size_t offset, count;
    assert(!plico_text_hit_v1(gpu, label, 1.5f, 0, 0, &offset) && offset == 0);
    assert(!plico_text_range_v1(gpu, label, 1.5f, 1, 7, NULL, 0, &count));
    assert(count >= 1 && count <= 4);
    PlicoRect rects[4] = {{.x = -1}};
    assert(plico_text_range_v1(gpu, label, 1.5f, 1, 7, rects, 0, &count) == PLICO_CAPACITY);
    assert(rects[0].x == -1);
    assert(!plico_text_range_v1(gpu, label, 1.5f, 1, 7, rects, 4, &count));
    assert(rects[0].width > 0 && rects[0].height > 0);
    assert(!plico_text_range_v1(gpu, label, 1.5f, 1, 1, rects, 4, &count));
    assert(count == 1 && rects[0].height > 0);
    assert(plico_text_range_v1(gpu, label, 1.5f, 2, 7, rects, 4, &count) == PLICO_ARGUMENT);
    assert(!plico_resource_destroy_v1(gpu, label));
    assert(plico_text_metrics_v1(gpu, label, 1, &metrics) == PLICO_CLOSED);
    text.text = (PlicoBytes){STR("\xff")};
    assert(plico_text_create_v1(gpu, &text, &label) == PLICO_ARGUMENT);
}

static void check_scene(PlicoGpu gpu) {
    const uint8_t pixel[] = {0, 255, 0, 255};
    const char svg[] =
        "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'>"
        "<rect width='8' height='8' fill='blue'/></svg>";
    const PlicoPathElement edges[] = {
        {PLICO_MOVE_TO, {0, 0}}, {PLICO_LINE_TO, {8, 0}},
        {PLICO_LINE_TO, {8, 8}}, {PLICO_LINE_TO, {0, 8}}, {PLICO_CLOSE_PATH, {0}},
    };
    PlicoResource path, image, vector;
    assert(plico_path_create_v1(gpu, edges + 1, 1, &path) == PLICO_INVALID);
    assert(!plico_path_create_v1(gpu, edges, LENGTH(edges), &path));
    assert(!plico_image_create_v1(gpu, 1, 1, pixel, sizeof(pixel), &image));
    assert(!plico_svg_create_v1(gpu, STR(svg), &vector));
    const PlicoDraw scene[] = {
        {.kind = PLICO_PUSH_TRANSFORM, .value = 2},
        {.kind = PLICO_PUSH_CLIP, .bounds = {0, 0, 24, 6}},
        {.kind = PLICO_PATH_FILL, .resource = path, .rgba = 0xff0000ff},
        {.kind = PLICO_IMAGE, .bounds = {8, 0, 8, 8}, .resource = image},
        {.kind = PLICO_IMAGE, .bounds = {16, 0, 8, 8}, .resource = vector},
        {.kind = PLICO_POP}, {.kind = PLICO_POP},
    };
    assert(!plico_gpu_submit_v1(gpu, scene, LENGTH(scene), 1.5f, 0x000000ff));
    assert(plico_gpu_submit_v1(gpu, scene, LENGTH(scene) - 1, 1, 0) == PLICO_ARGUMENT);
    assert(strstr(plico_last_error(), "unclosed"));
    assert(plico_gpu_submit_v1(gpu, scene + 5, 1, 1, 0) == PLICO_INVALID);
    assert(plico_gpu_submit_v1(gpu, NULL, 1, 1, 0) == PLICO_ARGUMENT);
    assert(plico_gpu_submit_v1(gpu, NULL, 0, NAN, 0) == PLICO_ARGUMENT);
    PlicoGpu other;
    assert(!plico_gpu_create_v1(&other));
    assert(plico_resource_destroy_v1(other, path) == PLICO_CLOSED);
    assert(!plico_gpu_destroy_v1(other));
    assert(!plico_resource_destroy_v1(gpu, image));
    assert(!plico_resource_destroy_v1(gpu, path));
    assert(!plico_resource_destroy_v1(gpu, vector));
    assert(plico_gpu_submit_v1(gpu, scene, LENGTH(scene), 1, 0) == PLICO_CLOSED);

    /* Neither rejection nor resource release can alter the previous scene. */
    uint8_t pixels[24][72][4] = {{{42}}};
    uint8_t *out = &pixels[0][0][0];
    assert(plico_gpu_read_rgba_v1(gpu, 72, 24, out, sizeof(pixels) - 1) == PLICO_CAPACITY);
    assert(*out == 42);
    assert(!plico_gpu_read_rgba_v1(gpu, 72, 24, out, sizeof(pixels)));
    for (int i = 0; i < 3; ++i) {
        assert(pixels[10][12 + i * 24][i] > 250);
        assert(pixels[21][12 + i * 24][i] == 0);
    }
}

static void check_device(PlicoGpu gpu) {
    const char kernel[] =
        "@group(0) @binding(0) var<storage,read_write> num: u32;"
        "@compute @workgroup_size(1) fn cs_main() { num += 1u; }";
    PlicoResource pipeline = 0, buffer, bindings = 0;
    assert(plico_pipeline_create_v1(gpu, PLICO_COMPUTE, STR("bad WGSL"), &pipeline) == PLICO_HOST);
    assert(!pipeline && strlen(plico_last_error()) > 0);
    assert(!plico_pipeline_create_v1(gpu, PLICO_COMPUTE, STR(kernel), &pipeline));
    assert(plico_buffer_create_v1(gpu, PLICO_STORAGE, 3, &buffer) == PLICO_ARGUMENT);
    assert(!plico_buffer_create_v1(gpu, PLICO_STORAGE, 4, &buffer));
    assert(plico_bindings_create_v1(gpu, pipeline, &(PlicoResource){0}, 1, &bindings) == PLICO_HOST);
    assert(!bindings);
    assert(!plico_bindings_create_v1(gpu, pipeline, &buffer, 1, &bindings));
    PlicoPass steps[] = {
        {.pipeline = pipeline, .bindings = bindings, .x = 1, .y = 1, .z = 1},
        {.pipeline = pipeline, .bindings = bindings, .x = 0, .y = 1, .z = 1},
    };
    assert(plico_gpu_execute_v1(gpu, steps, 2) == PLICO_INVALID);
    PlicoPass missing = steps[0];
    missing.bindings = 0;
    assert(plico_gpu_execute_v1(gpu, &missing, 1) == PLICO_HOST);
    assert(!plico_gpu_execute_v1(gpu, steps, 1));
    uint32_t num = 0;
    assert(plico_buffer_read_v1(gpu, buffer, 4, (uint8_t *)&num, 4) == PLICO_ARGUMENT);
    assert(!plico_buffer_read_v1(gpu, buffer, 0, (uint8_t *)&num, 4));
    assert(num == 1);
    PlicoResource empty, bad;
    assert(!plico_pipeline_create_v1(gpu, PLICO_COMPUTE,
           STR("@compute @workgroup_size(1) fn cs_main() {}"), &empty));
    assert(plico_bindings_create_v1(gpu, empty, &buffer, 1, &bad) == PLICO_HOST);
    assert(!plico_resource_destroy_v1(gpu, bindings));
    assert(plico_gpu_execute_v1(gpu, steps, 1) == PLICO_CLOSED);
}

int main(void) {
    assert(plico_abi_version() == PLICO_ABI_V1);
    PlicoGpu gpu;
    assert(plico_gpu_create_v1(NULL) == PLICO_ARGUMENT);
    assert(!plico_gpu_create_v1(&gpu));
    assert(plico_layout_destroy_v1(gpu) == PLICO_CLOSED);
    check_text(gpu);
    check_scene(gpu);
    check_device(gpu);
    assert(!plico_gpu_destroy_v1(gpu));
    assert(plico_gpu_destroy_v1(gpu) == PLICO_CLOSED);
    puts("C contracts passed");
    return 0;
}
