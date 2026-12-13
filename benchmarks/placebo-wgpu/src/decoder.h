#ifndef PLICO_PROBE_DECODER_H
#define PLICO_PROBE_DECODER_H

#include <libplacebo/vulkan.h>
#include <libavutil/frame.h>

struct probe_params {
    VkInstance instance;
    VkPhysicalDevice physical;
    VkDevice device;
    const char *const *extensions;
    int extension_count;
    uint32_t queue_family;
    const char *const *instance_extensions;
    int instance_extension_count;
    int decode_family;
    const char *video_path;
    VkImage image;
    int width;
    int height;
};

struct decoder;

struct decoder *decoder_create(const struct probe_params *params);
void decoder_destroy(struct decoder *decoder);
// The frame stays valid through the call to decoder_next for the next frame.
int decoder_next(struct decoder *decoder, const AVFrame **frame);

#endif
