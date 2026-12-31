/* Run under the isolated X server in test-linux.sh. */
#include <plico.h>
#include <assert.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    int down, up, paste, resized;
} State;

static const char message[] = "Plico 中文";

static int32_t frame(void *data, const PlicoFrame *f, uint32_t *delay) {
    (void)delay;
    State *s = data;
    if (f->size.width == 480 && f->size.height == 280) s->resized = 1;
    if (s->up && s->paste && s->resized)
        assert(!plico_window_command_v1(f->window, PLICO_CLOSE, NULL, 0));
    return plico_gpu_submit_v1(f->gpu, NULL, 0, f->scale, 0x102030ff);
}

static uint32_t event(void *data, const PlicoEvent *e) {
    State *s = data;
    if (e->kind == PLICO_DOWN || e->kind == PLICO_UP) {
        assert(e->button == PLICO_PRIMARY && e->x == 72 && e->y == 90);
        if (e->kind == PLICO_DOWN) s->down = 1;
        else s->up = s->down;
    } else if (e->kind == PLICO_KEY_DOWN && (e->modifiers & PLICO_CONTROL) &&
               e->code.len == 4 && !memcmp(e->code.data, "Key", 3)) {
        if (e->code.data[3] == 'C') {
            assert(!plico_window_clipboard_v1(e->window, PLICO_CLIPBOARD_WRITE,
                                                (const uint8_t *)message, sizeof(message) - 1));
            assert(plico_window_clipboard_v1(e->window, PLICO_CLIPBOARD_READ,
                                             NULL, 0) == PLICO_ARGUMENT);
        } else if (e->code.data[3] == 'V') {
            assert(!plico_window_clipboard_v1(e->window, PLICO_CLIPBOARD_READ, NULL, 0));
        }
        return PLICO_HANDLED | PLICO_CONSUME_TEXT;
    } else if (e->kind == PLICO_PASTE) {
        assert(e->text.len == sizeof(message) - 1 && !memcmp(e->text.data, message, e->text.len));
        s->paste = 1;
    } else return 0;
    return PLICO_REDRAW | PLICO_HANDLED;
}

int main(void) {
    State s = {0};
    PlicoGpu gpu;
    const PlicoWindowOptions options = {
        .width = 360, .height = 220,
        .title = {(const uint8_t *)"Plico input", 11},
        .on_frame = frame, .on_event = event, .user = &s,
    };
    assert(!plico_gpu_create_v1(&gpu));
    if (plico_window_run_v1(gpu, &options)) {
        fprintf(stderr, "Input test failed: %s\n", plico_last_error());
        return 1;
    }
    assert(s.up && s.paste && s.resized);
    assert(!plico_gpu_destroy_v1(gpu));
    puts("Native pointer, resize, keyboard and clipboard passed");
    return 0;
}
