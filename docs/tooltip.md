# Tooltip

按钮使用 `.tooltip(message)` 添加文字提示。对其他节点，可通过 `.show_id(ui)` 获取锚点，再调用 `ui.tooltip(anchor, message)`。

```rust
use plico_tree::prelude::*;

fn toolbar(ui: &mut Ui<'_>) {
    button("Save").tooltip("Save the current document").show(ui);

    let (anchor, _) = button("Preview").show_id(ui);
    ui.tooltip_content(anchor, "Preview details", |ui| {
        column().padding(8.).radius(8.).background(Color::Panel).show(ui, |ui| {
            text("Preview details").weight(650).show(ui);
            text("The original document remains unchanged.").show(ui);
        });
    });
}
```

默认悬停延时为 600 ms，键盘聚焦立即显示。`Theme.metrics.tooltip_delay_ms` 可调整悬停延时，配置为负数时立即显示。刚离开一个提示后，在延时的三分之二内进入另一个锚点会立即显示。等待期间宿主安排一次唤醒，应用无需维护计时器。

自定义内容只在显示时构建，按实际尺寸定位在锚点上方，空间不足时放到下方，并受窗口边界约束。提示不会抢焦点或接收点击，允许指针点击底层控件。屏幕阅读器通过锚点的 `described_by` 访问描述，隐藏时仍能读出文本。

按 Escape 会隐藏提示，移出再进入锚点后可重新显示。存在 IME 组合输入时，第一次 Escape 先取消组合。Tooltip 在 Modal 内显示时，Escape 先隐藏提示，再关闭 Modal。

```sh
cargo test -p plico-tree --test tooltip --test tooltip_layers --test overlays
cargo test -p plico-desktop --test tree_capture wgpu_replays_shader_and_removes_the_cached_tooltip_on_escape
```

测试覆盖悬停延时、键盘焦点、嵌套描述、指针穿透、禁用控件、窗口失焦、锚点移动和 wgpu 合成。
