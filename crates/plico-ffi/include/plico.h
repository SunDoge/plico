/* Plico native ABI. Requires C11 or C++17. */
#ifndef PLICO_H_INCLUDED
#define PLICO_H_INCLUDED

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PLICO_ABI_V1 1u

/* Zero-initialize all input records. All functions returning int32_t
 * return a status. An error string belongs
 * to the current thread until its next failure or exit. All buffers, nested
 * pointers and callbacks are caller-owned and valid for the full call.
 * Use distinct, aligned input/output storage. Counted pointers can be
 * NULL for zero elements. Nonempty buffers must name valid allocations.
 * No callback may unwind, throw or longjmp across Plico. */
enum {
    PLICO_OK = 0, PLICO_ARGUMENT = 1, PLICO_INVALID = 2, PLICO_CLOSED = 3,
    PLICO_BUSY = 4, PLICO_CAPACITY = 5, PLICO_HOST = 6, PLICO_PANIC = 7
};
uint32_t plico_abi_version(void);
const char *plico_last_error(void);

/* Handles are opaque, nonzero and bound to the creating thread, except for
 * the explicitly thread-safe window commands. All string lengths count
 * UTF-8 bytes, without a trailing NUL. All colors use 0xRRGGBBAA. */
typedef uint64_t PlicoLayout;
typedef uint64_t PlicoGpu;
typedef uint64_t PlicoResource;
typedef uint64_t PlicoWindow;
typedef struct { const uint8_t *data; size_t len; } PlicoBytes;
typedef struct { float width, height; } PlicoSize;
typedef struct { float x, y, width, height; } PlicoRect;
typedef struct { float left, top, right, bottom; } PlicoEdges;

/* Taffy. Coordinates are logical pixels. Fractions use 1.0 for 100%. */
enum { PLICO_AUTO, PLICO_PX, PLICO_FRACTION };
typedef struct { float value; uint32_t unit; } PlicoLength;
enum { PLICO_ROW, PLICO_COLUMN, PLICO_ROW_REVERSE, PLICO_COLUMN_REVERSE };
enum { PLICO_ABSOLUTE = 1, PLICO_WRAP = 2, PLICO_HIDDEN = 4 };
enum {
    PLICO_ALIGN_NORMAL, PLICO_ALIGN_START, PLICO_ALIGN_CENTER,
    PLICO_ALIGN_END, PLICO_ALIGN_STRETCH, PLICO_ALIGN_BASELINE
};
enum {
    PLICO_JUSTIFY_NORMAL, PLICO_JUSTIFY_START, PLICO_JUSTIFY_CENTER,
    PLICO_JUSTIFY_END, PLICO_SPACE_BETWEEN, PLICO_SPACE_AROUND, PLICO_SPACE_EVENLY
};

typedef struct {
    uint32_t parent, flags, direction, align, justify, align_self;
    uint32_t grid_columns, column_span; /* nonzero columns enable an equal-track grid */
    PlicoLength width, height, min_width, min_height, max_width, max_height, basis;
    float grow, shrink; /* zero initializes both factors to zero */
    float gap_x, gap_y, x, y; /* x and y apply to absolute nodes */
    PlicoEdges padding, margin;
    uint64_t measure_revision;
} PlicoNode;

/* A nonzero revision enables intrinsic leaf measurement. Change the revision
 * whenever the content, callback or other measurement inputs change.
 * Taffy may measure zero or more times. Return zero and fill both dimensions
 * on success. Do not reenter the same layout from its measure callback. */
typedef struct {
    PlicoSize known;     /* -1 for an unknown dimension */
    PlicoSize available; /* -1 for min-content, -2 for max-content */
} PlicoConstraints;
typedef int32_t (*PlicoMeasure)(void *user, uint32_t index,
                                const PlicoConstraints *constraints, PlicoSize *out);
int32_t plico_layout_create_v1(PlicoLayout *out);
int32_t plico_layout_destroy_v1(PlicoLayout layout);
/* Parent-before-child order, node 0 has parent 0. Maximum depth 64.
 * Use 1..1048576 nodes. To fill the viewport, set both root dimensions
 * to {1, PLICO_FRACTION}. Width and height are the available space.
 * Output has count absolute logical rectangles in the same order. */
int32_t plico_layout_compute_v1(PlicoLayout layout, const PlicoNode *nodes, size_t count,
                                float width, float height, PlicoMeasure measure, void *user,
                                PlicoRect *out, size_t capacity);

/* Native text and graphics. Creating a context allocates no offscreen device.
 * A resource belongs to one context. Releasing it leaves submitted frames
 * valid. Destroying the context releases all its remaining resources. */
int32_t plico_gpu_create_v1(PlicoGpu *out);
int32_t plico_gpu_destroy_v1(PlicoGpu gpu);
int32_t plico_resource_destroy_v1(PlicoGpu gpu, PlicoResource resource);
int32_t plico_image_create_v1(PlicoGpu gpu, uint32_t width, uint32_t height,
                             const uint8_t *straight_rgba8, size_t len, PlicoResource *out);
int32_t plico_svg_create_v1(PlicoGpu gpu, const uint8_t *svg, size_t len, PlicoResource *out);

enum { PLICO_MOVE_TO, PLICO_LINE_TO, PLICO_QUAD_TO, PLICO_CUBIC_TO, PLICO_CLOSE_PATH };
typedef struct { uint32_t verb; float xy[6]; } PlicoPathElement;
int32_t plico_path_create_v1(PlicoGpu gpu, const PlicoPathElement *elements,
                             size_t count, PlicoResource *out);

/* Effect entry point is fn plico_effect(uv: vec2f) -> vec4f, premultiplied
 * RGBA. The prelude exposes plico.resolution_time_scale and plico.values.
 * MODULE accepts the complete Plico WGSL module interface. */
enum { PLICO_WGSL_EFFECT, PLICO_WGSL_BACKDROP, PLICO_WGSL_MODULE };
int32_t plico_shader_create_v1(PlicoGpu gpu, const uint8_t *wgsl, size_t len, uint32_t mode,
                               PlicoResource *out);

enum {
    PLICO_TEXT_WRAP = 1, PLICO_ELLIPSIS = 2, PLICO_ITALIC = 4,
    PLICO_TABULAR = 8, PLICO_BREAK_ALL = 16
};
enum { PLICO_TEXT_START, PLICO_TEXT_CENTER, PLICO_TEXT_END, PLICO_TEXT_JUSTIFY };
typedef struct {
    PlicoBytes text, family;
    float size, weight, width, line_height, tracking;
    uint32_t rgba, flags, align, max_lines;
} PlicoText;
typedef struct {
    PlicoSize size;
    float first_baseline, last_baseline, first_line_height;
} PlicoMetrics;

/* A zero width uses intrinsic size, weight 0 means 400 and an empty family
 * selects system-ui. Missing baselines are -1. Hit testing and selection
 * use UTF-8 byte offsets and coordinates relative to the text origin. */
int32_t plico_text_create_v1(PlicoGpu gpu, const PlicoText *text, PlicoResource *out);
int32_t plico_text_metrics_v1(PlicoGpu gpu, PlicoResource text, float scale, PlicoMetrics *out);
int32_t plico_text_hit_v1(PlicoGpu gpu, PlicoResource text, float scale,
                          float x, float y, size_t *out);
/* Use [start,end) for a selection or start == end for a caret. With
 * out == NULL and capacity == 0 only the required count is returned. */
int32_t plico_text_range_v1(PlicoGpu gpu, PlicoResource text, float scale,
                            size_t start, size_t end, PlicoRect *out,
                            size_t capacity, size_t *count);

enum {
    PLICO_FILL = 1, PLICO_BORDER, PLICO_SHADOW, PLICO_TEXT, PLICO_IMAGE,
    PLICO_SHADER, PLICO_PATH_FILL, PLICO_PATH_STROKE,
    PLICO_PUSH_CLIP, PLICO_PUSH_OPACITY, PLICO_PUSH_TRANSFORM, PLICO_POP,
    PLICO_TEXTURE
};
typedef struct {
    uint32_t kind, rgba;
    PlicoRect bounds;
    float radius, value;
    PlicoResource resource;
    const float *values;
    size_t count;
} PlicoDraw;

/* Zero unused fields. Geometry is in logical pixels. Text and path use only
 * bounds.x/y as origin. IMAGE fits RGBA or SVG into bounds. SHADER uses
 * value for seconds and copies up to 256 floats from values. BORDER and
 * PATH_STROKE use value as width. SHADOW uses value as sigma. PUSH_OPACITY
 * uses value in [0,1]. PUSH_TRANSFORM translates by bounds.x/y and then
 * scales local content by a positive value. Balance every PUSH with POP.
 * A failed batch preserves the last submitted scene. Scale is in (0,8].
 * Up to 1048576 commands, nested to 64 levels. Shadow sigma after scaling
 * must not exceed 64 physical pixels. */
int32_t plico_gpu_submit_v1(PlicoGpu gpu, const PlicoDraw *draws, size_t count,
                            float scale, uint32_t clear_rgba);
/* Synchronous offscreen wgpu readback of the last submitted scene. Width
 * and height are physical pixels. Output is tightly packed RGBA8. */
int32_t plico_gpu_read_rgba_v1(PlicoGpu gpu, uint32_t width, uint32_t height,
                               uint8_t *out, size_t capacity);

/* Native window. Run on the platform main thread. Event strings and frame
 * pointers are borrowed only during the callback. All times are monotonic.
 * A frame callback may submit a batch or keep the previous scene. Set the
 * delay to 0 for another vsync or a positive interval in milliseconds.
 * Leaving it at UINT32_MAX sleeps until input, a redraw request or a resize. */
typedef struct {
    PlicoWindow window;
    PlicoGpu gpu;
    PlicoSize size;
    float scale;
    double seconds;
} PlicoFrame;
typedef int32_t (*PlicoOnFrame)(void *user, const PlicoFrame *frame, uint32_t *delay_ms);

enum {
    PLICO_CLOSE_REQUEST = 1, PLICO_METRICS, PLICO_FOCUS, PLICO_ENTER, PLICO_MOVE,
    PLICO_DOWN, PLICO_UP, PLICO_CANCEL, PLICO_LEAVE, PLICO_WHEEL,
    PLICO_KEY_DOWN, PLICO_KEY_UP, PLICO_TEXT_INPUT, PLICO_PASTE, PLICO_MODIFIERS,
    PLICO_RELATIVE_MOTION, PLICO_IME_ENABLED, PLICO_IME_DISABLED, PLICO_PREEDIT,
    PLICO_COMMIT, PLICO_COMMIT_SELECTION, PLICO_SELECT_RANGE,
    PLICO_DELETE_SURROUNDING, PLICO_DELETE_RANGE, PLICO_PINCH, PLICO_ROTATE,
    PLICO_PAN, PLICO_HOLD, PLICO_DOUBLE_TAP, PLICO_PRESSURE
};
enum { PLICO_SHIFT = 1, PLICO_CONTROL = 2, PLICO_ALT = 4, PLICO_META = 8 };
enum { PLICO_PRIMARY = 1, PLICO_AUXILIARY = 2, PLICO_SECONDARY = 4 };
enum { PLICO_UNKNOWN, PLICO_MOUSE, PLICO_TOUCH, PLICO_PEN };
enum { PLICO_STARTED = 1, PLICO_CHANGED, PLICO_ENDED, PLICO_CANCELLED };
enum {
    PLICO_FOCUSED = 1, PLICO_MAXIMIZED = 2, PLICO_FULLSCREEN = 4,
    PLICO_OCCLUDED = 8, PLICO_REDUCED_MOTION = 16, PLICO_DARK = 32
};
enum {
    PLICO_PRIMARY_POINTER = 1, PLICO_WHEEL_LINES = 1, PLICO_KEY_REPEAT = 1,
    PLICO_SYNTHETIC = 2, PLICO_GESTURE_POSITION = 1
};

/* key and code identify the logical and physical keys. Use TEXT_INPUT,
 * COMMIT or PASTE to insert text. PREEDIT start/end are UTF-8 byte offsets
 * in text, or -1 if unknown. SELECT_RANGE is a document range in UTF-16.
 * COMMIT_SELECTION gives signed anchor/caret offsets in UTF-8 bytes:
 * negative from the insertion start, otherwise from its end.
 * DELETE_SURROUNDING gives byte counts before/after the caret. DELETE_RANGE
 * gives a signed byte offset from the caret and a byte length.
 * Gesture dx holds pinch/rotation delta or pressure, start holds the
 * pressure stage or hold finger count, and pan uses dx/dy. */
typedef struct {
    PlicoWindow window;
    uint32_t kind, modifiers;
    float x, y, dx, dy;
    uint64_t pointer;
    uint32_t device, button, buttons, flags;
    PlicoBytes key, code, text;
    int64_t start, end;
    PlicoSize size;
    float scale;
    uint32_t phase;
} PlicoEvent;
/* Return a bit mask. HANDLED vetoes CLOSE_REQUEST. CONSUME_TEXT suppresses
 * text insertion after a keyboard shortcut. Pointer and wheel positions use
 * logical pixels. The flags field has event-specific meanings above. */
enum { PLICO_HANDLED = 1, PLICO_REDRAW = 2, PLICO_CONSUME_TEXT = 4 };
typedef uint32_t (*PlicoOnEvent)(void *user, const PlicoEvent *event);

enum {
    PLICO_UNDECORATED = 1, PLICO_FIXED_SIZE = 2, PLICO_CENTERED = 4,
    PLICO_START_MAXIMIZED = 8, PLICO_START_FULLSCREEN = 16, PLICO_DIRECT_GPU = 32
};
enum { PLICO_OPAQUE, PLICO_TRANSPARENT, PLICO_BLURRED, PLICO_MICA };
typedef struct {
    PlicoBytes title, app_id;
    uint32_t width, height, min_width, min_height, flags, background;
    PlicoOnFrame on_frame;
    PlicoOnEvent on_event;
    void *user;
} PlicoWindowOptions;
/* One active top-level loop per process. Blocks until closed. on_frame is
 * required, on_event is optional. A nonzero frame status stops the loop. */
int32_t plico_window_run_v1(PlicoGpu gpu, const PlicoWindowOptions *options);

/* May be called from any thread. Redraw requests coalesce. Only SET_TITLE
 * uses the text argument and copies it before returning. */
enum {
    PLICO_REQUEST_REDRAW, PLICO_CLOSE, PLICO_MINIMIZE, PLICO_TOGGLE_MAXIMIZED,
    PLICO_TOGGLE_FULLSCREEN, PLICO_SET_TITLE, PLICO_START_DRAGGING,
    PLICO_REQUEST_ATTENTION, PLICO_SHOW
};
int32_t plico_window_command_v1(PlicoWindow window, uint32_t op, const uint8_t *text, size_t len);

enum {
    PLICO_CURSOR_DEFAULT, PLICO_CURSOR_POINTER, PLICO_CURSOR_TEXT,
    PLICO_CURSOR_CROSSHAIR, PLICO_CURSOR_MOVE, PLICO_CURSOR_WAIT,
    PLICO_CURSOR_NOT_ALLOWED, PLICO_CURSOR_EW, PLICO_CURSOR_NS,
    PLICO_CURSOR_GRAB, PLICO_CURSOR_GRABBING, PLICO_CURSOR_HIDDEN
};
int32_t plico_window_cursor_v1(PlicoWindow window, uint32_t cursor);
/* One request inside an input callback. Reads deliver PLICO_PASTE.
 * Clipboard availability depends on platform focus and seat ownership. */
enum { PLICO_CLIPBOARD_READ, PLICO_CLIPBOARD_WRITE };
int32_t plico_window_clipboard_v1(PlicoWindow window, uint32_t operation, const uint8_t *text, size_t len);

enum {
    PLICO_IME_NORMAL, PLICO_IME_PASSWORD, PLICO_IME_NUMBER, PLICO_IME_EMAIL,
    PLICO_IME_URL, PLICO_IME_TERMINAL
};
enum { PLICO_MULTILINE = 1, PLICO_COMPLETION = 2, PLICO_SPELLCHECK = 4 };
typedef struct {
    uint64_t client;
    PlicoRect caret;
    PlicoBytes text;
    size_t cursor, anchor;
    uint32_t purpose, flags;
} PlicoIme;
/* NULL disables IME. Otherwise use a stable nonzero client per editor,
 * UTF-8 selection offsets, and the caret in window logical pixels.
 * For passwords supply empty text and zero offsets. */
int32_t plico_window_ime_v1(PlicoWindow window, const PlicoIme *ime);

/* Direct wgpu passes. Offscreen calls initialize a device lazily. Inside a
 * window, set PLICO_DIRECT_GPU and create device objects from the first frame
 * callback. Device objects are local to that device and released on exit or
 * device reset. Use a separate context for offscreen work and a live window.
 * Release each object with plico_resource_destroy_v1. */
enum { PLICO_UNIFORM, PLICO_STORAGE };
int32_t plico_buffer_create_v1(PlicoGpu gpu, uint32_t kind, uint64_t size, PlicoResource *out);
/* Buffer sizes, byte offsets and transfer lengths are multiples of four.
 * Writes are queued. Reads wait for completion and copy into caller storage. */
int32_t plico_buffer_write_v1(PlicoGpu gpu, PlicoResource buffer, uint64_t offset, const uint8_t *bytes, size_t len);
int32_t plico_buffer_read_v1(PlicoGpu gpu, PlicoResource buffer, uint64_t offset,
                             uint8_t *out, size_t len);

/* Premultiplied RGBA8Unorm texture, usable as a sampled texture, storage
 * texture, render target or PLICO_TEXTURE draw. Submit a new scene after
 * writing a texture so the renderer sees the updated revision. */
int32_t plico_texture_create_v1(PlicoGpu gpu, uint32_t width, uint32_t height, PlicoResource *out);
int32_t plico_texture_write_v1(PlicoGpu gpu, PlicoResource texture, const uint8_t *pixels, size_t len);

enum { PLICO_RENDER, PLICO_RENDER_ALPHA, PLICO_COMPUTE };
/* Render pipelines use vs_main / fs_main and triangle lists. Fetch data
 * with vertex_index and instance_index. Compute uses cs_main. Layout is
 * inferred from WGSL. Group 0 supports consecutive bindings from zero.
 * Each entry binds a whole buffer, texture view or 0 for a linear sampler. */
int32_t plico_pipeline_create_v1(PlicoGpu gpu, uint32_t kind, const uint8_t *wgsl, size_t len, PlicoResource *out);
int32_t plico_bindings_create_v1(PlicoGpu gpu, PlicoResource pipeline,
                                 const PlicoResource *resources, size_t count, PlicoResource *out);
enum { PLICO_CLEAR, PLICO_LOAD };
typedef struct {
    PlicoResource pipeline, bindings, target;
    uint32_t x, y, z, load;
} PlicoPass;
/* One command encoder per batch. Render uses a target texture, x vertices,
 * y instances and load = CLEAR (transparent) or LOAD. Compute uses x/y/z
 * workgroup counts and target = load = 0. Pass bindings = 0 for no group. */
int32_t plico_gpu_execute_v1(PlicoGpu gpu, const PlicoPass *passes, size_t count);

#ifdef __cplusplus
}
#endif
#endif /* PLICO_H_INCLUDED */
