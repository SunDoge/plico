#include <stdio.h>

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/hwcontext_vulkan.h>

#include "decoder.h"

struct decoder {
    AVFormatContext *input;
    AVCodecContext *codec;
    AVPacket *packet;
    AVFrame *frame;
    AVBufferRef *device;
    int stream;
    int draining;
    VkPhysicalDeviceSynchronization2Features sync;
    VkPhysicalDeviceVulkan12Features features12;
};

static int report_error(const char *operation, int code)
{
    char message[AV_ERROR_MAX_STRING_SIZE];
    av_strerror(code, message, sizeof(message));
    fprintf(stderr, "FFmpeg %s: %s\n", operation, message);
    return -1;
}

static enum AVPixelFormat hardware_only(AVCodecContext *codec, const enum AVPixelFormat *format)
{
    (void) codec;
    for (; *format != AV_PIX_FMT_NONE; ++format)
        if (*format == AV_PIX_FMT_VULKAN)
            return *format;
    fprintf(stderr, "FFmpeg did not offer Vulkan Video decoding\n");
    return AV_PIX_FMT_NONE;
}

void decoder_destroy(struct decoder *decoder)
{
    if (!decoder)
        return;
    av_frame_free(&decoder->frame);
    av_packet_free(&decoder->packet);
    avcodec_free_context(&decoder->codec);
    av_buffer_unref(&decoder->device);
    avformat_close_input(&decoder->input);
    av_free(decoder);
}

static int init_device(struct decoder *decoder, const struct probe_params *params)
{
    decoder->device = av_hwdevice_ctx_alloc(AV_HWDEVICE_TYPE_VULKAN);
    if (!decoder->device)
        return AVERROR(ENOMEM);

    AVHWDeviceContext *hardware = (void *) decoder->device->data;
    AVVulkanDeviceContext *vk = hardware->hwctx;
    vk->get_proc_addr = vkGetInstanceProcAddr;
    vk->inst = params->instance;
    vk->phys_dev = params->physical;
    vk->act_dev = params->device;
    // The pointer arrays are kept alive by the Rust bridge. Strings belong to wgpu.
    vk->enabled_inst_extensions = params->instance_extensions;
    vk->nb_enabled_inst_extensions = params->instance_extension_count;
    vk->enabled_dev_extensions = params->extensions;
    vk->nb_enabled_dev_extensions = params->extension_count;
    decoder->features12 = (VkPhysicalDeviceVulkan12Features) {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES,
        .timelineSemaphore = VK_TRUE,
        .hostQueryReset = VK_TRUE,
    };
    decoder->sync = (VkPhysicalDeviceSynchronization2Features) {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES,
        .pNext = &decoder->features12,
        .synchronization2 = VK_TRUE,
    };
    vk->device_features = (VkPhysicalDeviceFeatures2) {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2,
        .pNext = &decoder->sync,
    };

    // FFmpeg uses the graphics family for transfers/compute and allocates the
    // decoded image for both families. The probe drives all submits serially.
    vk->qf[0] = (AVVulkanDeviceQueueFamily) {
        .idx = params->queue_family,
        .num = 1,
        .flags = VK_QUEUE_GRAPHICS_BIT | VK_QUEUE_COMPUTE_BIT | VK_QUEUE_TRANSFER_BIT,
    };
    vk->nb_qf = 1;
    AVVulkanDeviceQueueFamily *decode = &vk->qf[0];
    if (params->decode_family != (int) params->queue_family) {
        decode = &vk->qf[vk->nb_qf++];
        decode->idx = params->decode_family;
        decode->num = 1;
    }
    decode->flags |= VK_QUEUE_VIDEO_DECODE_BIT_KHR;
    decode->video_caps = VK_VIDEO_CODEC_OPERATION_DECODE_H264_BIT_KHR;
#if FF_API_VULKAN_FIXED_QUEUES
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
    vk->queue_family_index = params->queue_family;
    vk->queue_family_tx_index = params->queue_family;
    vk->queue_family_comp_index = params->queue_family;
    vk->queue_family_decode_index = params->decode_family;
    vk->queue_family_encode_index = -1;
    vk->nb_graphics_queues = vk->nb_tx_queues = vk->nb_comp_queues = vk->nb_decode_queues = 1;
#pragma GCC diagnostic pop
#endif
    return av_hwdevice_ctx_init(decoder->device);
}

struct decoder *decoder_create(const struct probe_params *params)
{
    struct decoder *decoder = av_mallocz(sizeof(*decoder));
    if (!decoder)
        return NULL;

    const char *operation = "open input";
    int err = avformat_open_input(&decoder->input, params->video_path, NULL, NULL);
    if (err < 0)
        goto fail;
    operation = "read stream information";
    err = avformat_find_stream_info(decoder->input, NULL);
    if (err < 0)
        goto fail;

    const AVCodec *codec;
    operation = "find H.264 stream";
    err = av_find_best_stream(decoder->input, AVMEDIA_TYPE_VIDEO, -1, -1, &codec, 0);
    if (err < 0)
        goto fail;
    decoder->stream = err;
    if (codec->id != AV_CODEC_ID_H264) {
        err = AVERROR(ENOSYS);
        goto fail;
    }

    operation = "initialize shared Vulkan device";
    err = init_device(decoder, params);
    if (err < 0)
        goto fail;
    decoder->codec = avcodec_alloc_context3(codec);
    decoder->frame = av_frame_alloc();
    decoder->packet = av_packet_alloc();
    operation = "allocate decoder";
    if (!decoder->codec || !decoder->frame || !decoder->packet) {
        err = AVERROR(ENOMEM);
        goto fail;
    }

    operation = "configure decoder";
    err = avcodec_parameters_to_context(decoder->codec,
        decoder->input->streams[decoder->stream]->codecpar);
    if (err < 0)
        goto fail;

    decoder->codec->get_format = hardware_only;
    // Frame threading can submit to the shared graphics queue concurrently
    // with libplacebo or wgpu. Keep decoding and rendering on one CPU thread.
    decoder->codec->thread_count = 1;
    decoder->codec->hw_device_ctx = av_buffer_ref(decoder->device);
    if (!decoder->codec->hw_device_ctx) {
        err = AVERROR(ENOMEM);
        goto fail;
    }
    operation = "open Vulkan-only decoder";
    err = avcodec_open2(decoder->codec, codec, NULL);
    if (err < 0)
        goto fail;
    return decoder;

fail:
    report_error(operation, err);
    decoder_destroy(decoder);
    return NULL;
}

int decoder_next(struct decoder *decoder, const AVFrame **frame)
{
    for (;;) {
        int err = avcodec_receive_frame(decoder->codec, decoder->frame);
        if (err == 0) {
            if (decoder->frame->format != AV_PIX_FMT_VULKAN)
                return report_error("expected AVVkFrame", AVERROR(ENOSYS));
            *frame = decoder->frame;
            return 1;
        }
        if (err == AVERROR_EOF)
            return 0;
        if (err != AVERROR(EAGAIN) || decoder->draining)
            return report_error("receive frame", err);

        while ((err = av_read_frame(decoder->input, decoder->packet)) >= 0) {
            if (decoder->packet->stream_index == decoder->stream)
                break;
            av_packet_unref(decoder->packet);
        }
        if (err == AVERROR_EOF)
            decoder->draining = 1;
        else if (err < 0)
            return report_error("read packet", err);

        err = avcodec_send_packet(decoder->codec, decoder->draining ? NULL : decoder->packet);
        av_packet_unref(decoder->packet);
        if (err < 0)
            return report_error("submit packet", err);
    }
}
