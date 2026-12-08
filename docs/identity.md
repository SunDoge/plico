# 声明位置与节点身份

`#[component]` 为静态挂载点生成编译期 key。保留树在同一父节点下按 key 和控件类型匹配。即使在前面插入一个条件分支，其他挂载点也能复用原节点。

```rust
use plico_tree::prelude::*;

fn notification_settings(enabled: &mut bool) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        switch("Notifications", enabled).show(ui);
        button("Save").primary().show(ui);
    })
}

#[component]
fn settings(ui: &mut Ui<'_>, expanded: bool, enabled: &mut bool) {
    column().gap(12.).show(ui, |ui| {
        if expanded {
            text("Details").show(ui);
        }
        notification_settings(enabled).show(ui);
    });
}
```

同一个组件从不同位置调用 `.show(ui)`，每处都有自己的身份作用域。作用域不新增节点，布局仍由外层容器决定。宏也给 `ui.local`、`ui.memo` 和动画 hook 分配挂载点。固定结构可以直接用普通 Rust 函数，其中的未显式标记的子节点按声明顺序匹配。结构会变化时，在声明边界使用 `#[component]` 或显式 key。

## 动态列表

循环迭代共享一个挂载点。使用 `.key(item.id)` 标识单个根控件，或用 `ui.keyed(item.id, |ui| { … })` 标识一组节点。

```rust
for item in items {
    row().key(item.id).gap(8.).show(ui, |ui| {
        text(&item.label).show(ui);
    });
}
```

同一父节点和身份作用域下的 key 应唯一。重排会复用节点，卸载后重新挂载会分配新的 `NodeId`。`TreeFrameStats::duplicate_keys` 可用于检查重复声明。调用点和 `NodeId` 用于界面身份。持久化数据使用应用业务 ID。

`plico fmt` 负责声明排版，`cargo plico fmt --check` 只检查格式。
