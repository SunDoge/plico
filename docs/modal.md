# Modal 与窗口浮层

应用持有打开状态。使用 `modal(title, open).show(ui, |ui| { … })` 声明内容，并读取 `dismissed()` 处理关闭请求。

```rust
use plico_tree::prelude::*;

fn preferences(ui: &mut Ui<'_>, open: &mut bool, notifications: &mut bool) {
    if button("Edit preferences").show(ui).clicked() {
        *open = true;
    }
    let response = modal("Preferences", *open).width(360.).show(ui, |ui| {
        checkbox("Notifications", notifications).show(ui);
        button("Done").primary().show(ui).clicked()
    });
    if response.dismissed() || response.inner == Some(true) {
        *open = false;
        ui.request_rebuild();
    }
}
```

Modal 在窗口层绘制，保留逻辑祖先及节点身份。内容不受原父容器的裁剪或滚动影响，超出窗口可用高度时由 Modal 内部滚动。

打开时优先保留显式请求的焦点，其次聚焦首个可用输入框，再其次选首个可用控件。Tab 与 Shift+Tab 在最上层弹窗循环。关闭时恢复触发元素的焦点，嵌套弹窗按层恢复。

Escape 与完整的遮罩点击可关闭弹窗。可分别用 `dismiss_on_escape(false)` 和 `dismiss_on_backdrop(false)` 禁用。IME 正在组合输入时，Escape 先交给编辑器。

遮罩淡入淡出、面板透明度和 8 DIP 位移使用同一个宿主时钟采样。退场时保留最后一次声明的内容，从输入和无障碍树移除；中途重新打开时，从当前进度反向播放并保留子节点状态。默认使用 `Motion::Quick`，系统减弱动态效果和 `.motion(Motion::None)` 都会立即完成状态切换。通过 `.material(LiquidGlass::regular())` 可启用 WGSL 玻璃材质。

```sh
cargo test -p plico-tree --test modal --test modal_motion
cargo test -p plico-desktop --test tree_capture wgpu_composites_glass_during_the_fade_and_reduced_motion_snaps
```

测试包含嵌套焦点、IME、遮罩点击取消、小窗口滚动、虚拟时钟退场和 wgpu 玻璃合成。Gallery 的 Component browser 提供 Modal 预览。
