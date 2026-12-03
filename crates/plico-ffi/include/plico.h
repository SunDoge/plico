#ifndef PLICO_H
#define PLICO_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uintptr_t plico_abi_version(void);
intptr_t plico_frame(const uint8_t *data, size_t len);

typedef struct plico_rect {
    float left, top, right, bottom;
} plico_rect;
/* Layout measurements in logical pixels, returned in target order.
 * Capacity counts rectangles. A negative return leaves output untouched. */
intptr_t plico_measure(const uint8_t *data, size_t len,
                       plico_rect *output, size_t capacity);

enum plico_wgsl_mode {
    PLICO_WGSL_EFFECT = 0,
    PLICO_WGSL_BACKDROP = 1,
    PLICO_WGSL_MODULE = 2
};
/* Register UTF-8 WGSL. Returns a positive handle, -1 for invalid input,
 * -2 if handles are exhausted, or -3 for an internal error.
 * Release retires the handle for future submissions; accepted views keep it.
 * Release returns 0 on success, -2 for unknown handles, -3 on internal error. */
intptr_t plico_register_wgsl(const uint8_t *data, size_t len, uintptr_t mode);
intptr_t plico_release_wgsl(uintptr_t shader);

/* Available when the library is built with the desktop feature.
 * Action zero announces the live window ID. Later callbacks report widget
 * actions on the UI thread. The callback must remain valid until run returns.
 * update_view copies the request and can be called on any thread. */
typedef void (*plico_action_callback)(uintptr_t window, uintptr_t action);
intptr_t plico_run(const uint8_t *data, size_t len, plico_action_callback callback);
intptr_t plico_update_view(uintptr_t window, const uint8_t *data, size_t len);

#ifdef __cplusplus
}
#endif

#endif
