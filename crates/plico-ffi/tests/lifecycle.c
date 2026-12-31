/* Exercise the real native event loop, including idle wakes and close veto. */
#define _POSIX_C_SOURCE 200809L
#include <plico.h>
#include <assert.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

typedef struct {
    PlicoWindow window;
    PlicoWindowOptions options;
    pthread_t worker;
    atomic_int awake;
    int frames, closes, observed, metrics;
} State;

static void *wake_loop(void *data) {
    State *state = data;
    struct timespec delay = {.tv_nsec = 100000000};
    nanosleep(&delay, NULL);
    atomic_store(&state->awake, 1);
    assert(plico_window_command_v1(state->window, PLICO_REQUEST_REDRAW, NULL, 0) == 0);
    return NULL;
}

static uint32_t on_event(void *data, const PlicoEvent *e) {
    State *state = data;
    if (e->kind == PLICO_METRICS) {
        assert(e->size.width > 0 && e->size.height > 0 && e->scale > 0);
        state->metrics++;
    }
    if (e->kind == PLICO_CLOSE_REQUEST) {
        assert(e->window == state->window);
        if (++state->closes == 1) return PLICO_HANDLED;
    }
    return 0;
}

static int32_t on_frame(void *data, const PlicoFrame *f, uint32_t *next_ms) {
    State *state = data;
    assert(f->window && f->gpu && f->seconds >= 0 && f->scale > 0);
    assert(f->size.width > 0 && f->size.height > 0);
    assert(*next_ms == UINT32_MAX);
    if (state->frames++ == 0) {
        state->window = f->window;
        assert(plico_gpu_destroy_v1(f->gpu) == PLICO_BUSY);
        assert(plico_window_run_v1(f->gpu, &state->options) == PLICO_BUSY);
        assert(plico_window_cursor_v1(f->window, PLICO_CURSOR_TEXT) == 0);
        const PlicoIme ime = {
            .client = 7, .caret = {12, 16, 1, 18},
            .text = {(const uint8_t *)"ab", 2}, .anchor = 1, .cursor = 2,
        };
        assert(plico_window_ime_v1(f->window, &ime) == 0);
        *next_ms = 0;
    } else if (state->frames == 2) {
        assert(plico_window_ime_v1(f->window, NULL) == 0);
        *next_ms = 20;
    } else if (state->frames == 3) {
        assert(pthread_create(&state->worker, NULL, wake_loop, state) == 0);
    } else if (atomic_load(&state->awake) && (!state->observed || state->closes == 1)) {
        state->observed = 1;
        assert(plico_window_command_v1(f->window, PLICO_CLOSE, NULL, 0) == 0);
    }
    return plico_gpu_submit_v1(f->gpu, NULL, 0, f->scale, 0x203060ff);
}

static int32_t bad_frame(void *data, const PlicoFrame *f, uint32_t *delay) {
    (void)data;
    (void)delay;
    const PlicoDraw pop = {.kind = PLICO_POP};
    return plico_gpu_submit_v1(f->gpu, &pop, 1, f->scale, 0);
}

int main(void) {
    PlicoGpu gpu;
    assert(plico_gpu_create_v1(&gpu) == 0);
    State state = {0};
    state.options = (PlicoWindowOptions){
        .title = {(const uint8_t *)"Plico lifecycle", 15}, .width = 320, .height = 200,
        .on_frame = on_frame, .on_event = on_event, .user = &state,
    };
    /* Failing inside the first window must release the host and its GPU lease. */
    PlicoWindowOptions bad = state.options;
    bad.on_event = NULL;
    bad.on_frame = bad_frame;
    assert(plico_window_run_v1(gpu, &bad) == PLICO_HOST);
    assert(strstr(plico_last_error(), "unmatched pop"));
    if (plico_window_run_v1(gpu, &state.options)) {
        fprintf(stderr, "Window failed: %s\n", plico_last_error());
        return 1;
    }
    assert(state.observed && state.closes == 2 && state.metrics);
    assert(pthread_join(state.worker, NULL) == 0);
    assert(plico_window_command_v1(state.window, PLICO_CLOSE, NULL, 0) == PLICO_CLOSED);
    assert(plico_window_cursor_v1(state.window, 0) == PLICO_CLOSED);
    assert(plico_gpu_destroy_v1(gpu) == 0);
    printf("Native event loop passed: %d frames, %d close requests\n", state.frames, state.closes);
    return 0;
}
