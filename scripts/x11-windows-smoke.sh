#!/usr/bin/env bash
set -euo pipefail
unset WAYLAND_DISPLAY WAYLAND_SOCKET PLICO_PERFORMANCE_HUD PLICO_FRAME_FILE PLICO_RECORD_DIR
# Xvfb does not expose hardware Vulkan presentation.
if [[ -z "${VK_DRIVER_FILES:-}" && -f /usr/share/vulkan/icd.d/lvp_icd.json ]]; then
    export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
fi
timeout 120 xvfb-run -a bun run test:rust -p plico-shell --features native-x11 --test linux_windows -- shared_loop_manages_window_generations --exact --ignored --nocapture
