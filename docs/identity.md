# 声明位置与节点身份

`plico-tree` 的 builder 通过 `#[track_caller]` 记录调用文件、行号和列号。保留树在同一父节点下使用
调用位置或显式 key 匹配，并核对控件类型。条件分支增删时，其余静态调用点仍可匹配原来的节点。

```rust
use plico_tree::prelude::*;

#[track_caller]
#[rustfmt::skip]
fn settings(ui: &mut Ui<'_>, expanded: bool, enabled: &mut bool) {
    ui.scope(|ui| {
        column().gap(12.).show(ui, |ui| {
            if expanded {
                text("Details").show(ui);
            }
            switch("Notifications", enabled).show(ui);
            button("Save").primary().show(ui);
        });
    });
}
```

同一个辅助函数在相同父节点下多次调用时，用 `#[track_caller]` 配合 `ui.scope` 保留外部调用点身份。
如果辅助函数只向当前父节点提交一个控件，`#[track_caller]` 也可以直接把调用点传给 builder 的
`.show(ui)`。作用域本身不会新增可见布局容器。

## 动态列表

循环体里的所有迭代共享调用位置。使用 `.key(item.id)` 标识单个根控件，或用
`ui.keyed(item.id, |ui| { … })` 标识一组节点。

```rust
for item in items {
    row().key(item.id).gap(8.).show(ui, |ui| {
        text(&item.label).show(ui);
    });
}
```

同一父节点下的显式 key 应唯一。重排会复用节点，卸载后重新挂载会分配新的 `NodeId`。
`TreeFrameStats::duplicate_keys` 可用于检查重复声明。调用点和 `NodeId` 都属于当前进程内的界面身份。
源码编辑可以移动调用点，持久化数据使用应用业务 ID。

`plico fmt` 负责排版，`cargo plico fmt --check` 可在 CI 检查格式。
