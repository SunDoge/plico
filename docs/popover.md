# 锚定 Popover

`anchored_popover(label, &mut open)` 声明触发按钮和浮层。应用持有打开状态，`.show(ui, body)` 返回内容闭包的结果。也可以用 `popover_at(label, anchor, &mut open)` 锚定已有的 Tree 节点。

```rust
use plico_tree::prelude::*;

fn quick_settings(ui: &mut Ui<'_>, open: &mut bool, notifications: &mut bool) {
    let done = anchored_popover("Quick settings", open)
        .width(240.)
        .max_height(280.)
        .show(ui, |ui| {
            switch("Notifications", notifications).show(ui);
            button("Done").primary().show(ui).clicked()
        });
    if done == Some(true) {
        *open = false;
        ui.request_rebuild();
    }
}
```

Popover 在窗口层绘制。空间不足时会从锚点翻转并限制面板尺寸，面板内部滚动。可通过 `.attachment(target, panel)` 指定对齐方式，通过 `.trigger(button)` 自定义按钮。

默认让 Tab 按触发器、面板内容、相邻控件的顺序移动。`.focus_on_open(true)` 在打开时移入焦点，优先选择输入框。`.dismiss_on_tab(true)` 让 Tab 或 Shift+Tab 关闭面板并从触发位置继续焦点顺序。Escape 和面板外点击都可关闭浮层，外部控件仍可接收点击。

语义角色为非模态 Dialog，触发按钮提供 expanded 和 controls 关系。Popover 嵌在 Modal 中时，背景仍受外层 Modal 的输入限制。

默认使用 Quick 淡入和淡出。动画中间帧只更新绘制，退场保留最后的内容。重新打开时从当前进度继续。`.motion(Motion::None)` 可立即切换，`.material(…)` 可绘制玻璃材质。

```sh
cargo test -p plico-tree --test popover --test popover_layout --test popup_motion
cargo test -p plico-desktop --test popover_scene -- --include-ignored
```

测试覆盖翻转避让、窗口缩放、真实指针命中、禁用状态、焦点顺序、滚动后末项可见性，以及 wgpu 下缓存场景与展开场景的逐像素一致性。
