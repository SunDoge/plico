#include <assert.h>
#include <stdio.h>
#include <stdlib.h>

#include <libplacebo/renderer.h>
#include <libplacebo/vulkan.h>

#include <libavutil/hwcontext_vulkan.h>
#include <libplacebo/utils/libav.h>
#include "decoder.h"

struct probe {
    VkDevice device;
    pl_log log;
    pl_vulkan vulkan;
    pl_renderer renderer;
    pl_tex sources[2];
    pl_tex shared;
    struct decoder *decoder;
    VkSemaphore produced;
    VkSemaphore consumed;
};

void probe_destroy(struct probe *probe)
{
    if (!probe)
        return;

    if (probe->vulkan) {
        pl_gpu gpu = probe->vulkan->gpu;
        pl_gpu_finish(gpu);
        vkDeviceWaitIdle(probe->device);
        pl_renderer_destroy(&probe->renderer);
        pl_tex_destroy(gpu, &probe->shared);
        for (int i = 0; i < 2; ++i)
            pl_tex_destroy(gpu, &probe->sources[i]);
        pl_vulkan_destroy(&probe->vulkan);
        decoder_destroy(probe->decoder);
    }
    if (probe->produced)
        vkDestroySemaphore(probe->device, probe->produced, NULL);
    if (probe->consumed)
        vkDestroySemaphore(probe->device, probe->consumed, NULL);
    pl_log_destroy(&probe->log);
    free(probe);
}

static void write_log(void *unused, enum pl_log_level level, const char *message)
{
    (void) unused;
    fprintf(stderr, "libplacebo[%d] %s\n", level, message);
}

struct probe *probe_create(const struct probe_params *params,
                           VkSemaphore *produced, VkSemaphore *consumed)
{
    struct probe *probe = calloc(1, sizeof(*probe));
    if (!probe)
        return NULL;

    probe->device = params->device;
    probe->log = pl_log_create(PL_API_VER, pl_log_params(
        .log_cb = write_log,
        .log_level = PL_LOG_WARN,
    ));
    // The Rust side enables both features on this VkDevice before importing it.
    VkPhysicalDeviceVulkan12Features features12 = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES,
        .hostQueryReset = VK_TRUE,
        .timelineSemaphore = VK_TRUE,
    };
    VkPhysicalDeviceFeatures2 features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2,
        .pNext = &features12,
    };
    probe->vulkan = pl_vulkan_import(probe->log, pl_vulkan_import_params(
        .instance = params->instance,
        .phys_device = params->physical,
        .device = params->device,
        .extensions = params->extensions,
        .num_extensions = params->extension_count,
        .queue_graphics = { .index = params->queue_family, .count = 1 },
        .features = &features,
    ));
    if (!probe->vulkan)
        goto fail;

    pl_gpu gpu = probe->vulkan->gpu;
    probe->renderer = pl_renderer_create(probe->log, gpu);
    probe->shared = pl_vulkan_wrap(gpu, pl_vulkan_wrap_params(
        .image = params->image,
        .width = params->width,
        .height = params->height,
        .format = VK_FORMAT_R8G8B8A8_UNORM,
        .usage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
    ));
    if (!probe->renderer || !probe->shared)
        goto fail;
    if (pl_vulkan_unwrap(gpu, probe->shared, NULL, NULL) != params->image) {
        fprintf(stderr, "libplacebo did not retain the original VkImage\n");
        goto fail;
    }

    if (params->video_path) {
        probe->decoder = decoder_create(params);
        if (!probe->decoder)
            goto fail;
    } else {
        // Upload two small source images once. Each rendered frame scales one of
        // them to the shared output. Opposite colors expose stale synchronization.
        pl_fmt format = pl_find_named_fmt(gpu, "rgba8");
        if (!format)
            goto fail;
        const unsigned char colors[][4] = {{255, 0, 0, 255}, {0, 255, 0, 255}};
        for (int i = 0; i < 2; ++i) {
            unsigned char pixels[4][4];
            for (int pixel = 0; pixel < 4; ++pixel)
                for (int channel = 0; channel < 4; ++channel)
                    pixels[pixel][channel] = colors[i][channel];
            probe->sources[i] = pl_tex_create(gpu, pl_tex_params(
                .w = 2,
                .h = 2,
                .format = format,
                .sampleable = true,
                .initial_data = pixels,
            ));
            if (!probe->sources[i])
                goto fail;
        }
    }

    VkSemaphoreTypeCreateInfo timeline = {
        .sType = VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO,
        .semaphoreType = VK_SEMAPHORE_TYPE_TIMELINE,
    };
    VkSemaphoreCreateInfo semaphore = {
        .sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO,
        .pNext = &timeline,
    };
    if (vkCreateSemaphore(params->device, &semaphore, NULL, &probe->produced) != VK_SUCCESS ||
        vkCreateSemaphore(params->device, &semaphore, NULL, &probe->consumed) != VK_SUCCESS)
        goto fail;

    *produced = probe->produced;
    *consumed = probe->consumed;
    return probe;

fail:
    probe_destroy(probe);
    return NULL;
}

static struct pl_frame rgba_frame(pl_tex texture)
{
    return (struct pl_frame) {
        .num_planes = 1,
        .planes = {{
            .texture = texture,
            .components = 4,
            .component_mapping = {0, 1, 2, 3},
        }},
        .repr = pl_color_repr_rgb,
        .color = pl_color_space_srgb,
    };
}

int probe_render(struct probe *probe, uint64_t frame)
{
    assert(frame > 0);
    pl_gpu gpu = probe->vulkan->gpu;
    struct pl_frame input;
    if (probe->decoder) {
        const AVFrame *decoded;
        int status = decoder_next(probe->decoder, &decoded);
        if (status <= 0)
            return status;
        if (!pl_map_avframe(gpu, &input, NULL, decoded))
            return -1;
        // NV12 can be a single multi-planar VkImage. Every mapped plane must
        // resolve to the original image containing that plane.
        const AVVkFrame *vk = (const void *) decoded->data[0];
        for (int i = 0; i < input.num_planes; ++i) {
            VkImage expected = vk->img[i] ? vk->img[i] : vk->img[0];
            if (pl_vulkan_unwrap(gpu, input.planes[i].texture, NULL, NULL) != expected) {
                fprintf(stderr, "libplacebo did not retain decoded VkImage for plane %d\n", i);
                pl_unmap_avframe(gpu, &input);
                return -1;
            }
        }
    } else {
        input = rgba_frame(probe->sources[(frame - 1) % 2]);
    }

    pl_vulkan_release_ex(gpu, pl_vulkan_release_params(
        .tex = probe->shared,
        .layout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        .qf = VK_QUEUE_FAMILY_IGNORED,
        .semaphore = { frame > 1 ? probe->consumed : VK_NULL_HANDLE, frame - 1 },
    ));

    struct pl_frame output = rgba_frame(probe->shared);
    bool rendered = pl_render_image(probe->renderer, &input, &output, &pl_render_fast_params);
    if (probe->decoder)
        pl_unmap_avframe(gpu, &input);
    if (!rendered)
        return -1;

    if (!pl_vulkan_hold_ex(gpu, pl_vulkan_hold_params(
        .tex = probe->shared,
        .layout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        .qf = VK_QUEUE_FAMILY_IGNORED,
        .semaphore = { probe->produced, frame },
    )))
        return -1;

    // Submit the producer before wgpu submits a wait on this same queue.
    pl_gpu_flush(gpu);
    return 1;
}
