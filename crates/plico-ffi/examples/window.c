/* Click the switch, press Space to toggle, or Escape to quit.
 * Plico has no switch API. The component and all interaction state are C. */
#include <plico.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    PlicoLayout layout;
    PlicoResource label;
    PlicoRect track;
    int enabled, hover, pressed, retarget;
    float position, origin;
    double started;
} App;

static PlicoBytes bytes(const char *value) {
    return (PlicoBytes){(const uint8_t *)value, strlen(value)};
}

static int inside(PlicoRect r, float x, float y) {
    return x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
}

static void toggle(App *app) {
    app->enabled = !app->enabled;
    app->retarget = 1;
}

static uint32_t event(void *user, const PlicoEvent *e) {
    App *app = user;
    int hit = inside(app->track, e->x, e->y);
    switch (e->kind) {
    case PLICO_MOVE:
    case PLICO_ENTER:
        if (hit == app->hover) return 0;
        app->hover = hit;
        plico_window_cursor_v1(e->window, hit ? PLICO_CURSOR_POINTER : PLICO_CURSOR_DEFAULT);
        break;
    case PLICO_DOWN:
        if (!hit || e->button != PLICO_PRIMARY) return 0;
        app->pressed = 1;
        break;
    case PLICO_UP:
        if (!app->pressed || e->button != PLICO_PRIMARY) return 0;
        if (hit) toggle(app);
        app->pressed = 0;
        break;
    case PLICO_CANCEL:
    case PLICO_LEAVE:
        app->hover = app->pressed = 0;
        break;
    case PLICO_KEY_DOWN:
        if (e->key.len == 6 && !memcmp(e->key.data, "Escape", 6)) {
            plico_window_command_v1(e->window, PLICO_CLOSE, NULL, 0);
            return PLICO_HANDLED;
        }
        if (e->code.len != 5 || memcmp(e->code.data, "Space", 5)) return 0;
        if (!(e->flags & PLICO_KEY_REPEAT)) toggle(app);
        break;
    default:
        return 0;
    }
    return PLICO_REDRAW | PLICO_HANDLED;
}

static int32_t frame(void *user, const PlicoFrame *f, uint32_t *delay_ms) {
    App *app = user;
    const PlicoNode nodes[] = {
        {.width = {1, PLICO_FRACTION}, .height = {1, PLICO_FRACTION},
         .align = PLICO_ALIGN_CENTER, .justify = PLICO_JUSTIFY_CENTER, .gap_x = 24},
        {.width = {120, PLICO_PX}, .height = {24, PLICO_PX}},
        {.width = {60, PLICO_PX}, .height = {34, PLICO_PX}},
    };
    PlicoRect rects[3];
    int32_t status = plico_layout_compute_v1(app->layout, nodes, 3, f->size.width,
                                            f->size.height, NULL, NULL, rects, 3);
    if (status) return status;
    app->track = rects[2];

    /* Start at the last visible position, even after idle or a reversal. */
    if (app->retarget) {
        app->started = f->seconds;
        app->origin = app->position;
        app->retarget = 0;
    }
    float remaining = 1 - (float)((f->seconds - app->started) / 0.18);
    if (remaining > 0 && app->origin != app->enabled) {
        app->position = app->enabled + (app->origin - app->enabled)
                      * remaining * remaining * remaining;
        *delay_ms = 0;
    } else {
        app->position = (float)app->enabled;
    }

    uint32_t tint = app->enabled ? 0x5146d9ff : 0xa1a7b6ff;
    float pad = app->pressed ? 5 : 3;
    PlicoRect knob = {
        app->track.x + pad + app->position * 26, app->track.y + pad,
        34 - 2 * pad, 34 - 2 * pad
    };
    const PlicoDraw draws[] = {
        {.kind = PLICO_TEXT, .bounds = rects[1], .resource = app->label},
        {.kind = PLICO_FILL, .bounds = app->track, .radius = 17, .rgba = tint},
        {.kind = PLICO_BORDER, .bounds = app->track, .radius = 17,
         .rgba = app->hover ? 0x10182840 : 0, .value = 1},
        {.kind = PLICO_SHADOW, .bounds = knob, .radius = 14, .value = 2, .rgba = 0x20204040},
        {.kind = PLICO_FILL, .bounds = knob, .radius = 14, .rgba = 0xffffffff},
    };
    return plico_gpu_submit_v1(f->gpu, draws, sizeof(draws) / sizeof(draws[0]), f->scale, 0xf7f8fbff);
}

int main(void) {
    if (plico_abi_version() < PLICO_ABI_V1) return 1;
    PlicoGpu gpu;
    App app = {0};
    if (plico_gpu_create_v1(&gpu)) {
        fprintf(stderr, "%s\n", plico_last_error());
        return 1;
    }
    const PlicoText text = {
        .text = bytes("Notifications"), .size = 17, .weight = 550,
        .line_height = 24, .rgba = 0x182031ff
    };
    const PlicoWindowOptions options = {
        .title = bytes("Plico C example"), .app_id = bytes("dev.plico.ffi"),
        .width = 420, .height = 200, .min_width = 260, .min_height = 100,
        .on_frame = frame, .on_event = event, .user = &app
    };
    int failed = plico_layout_create_v1(&app.layout)
              || plico_text_create_v1(gpu, &text, &app.label)
              || plico_window_run_v1(gpu, &options);
    if (failed) fprintf(stderr, "%s\n", plico_last_error());
    if (app.layout) plico_layout_destroy_v1(app.layout);
    plico_gpu_destroy_v1(gpu);
    return failed;
}
