# 虚拟列表

Tree 根据滚动容器的实际尺寸和偏移，仅挂载可见行及附近的行。固定行高用
`virtual_list`，或用 `virtual_list_fill` 让列表跟随父容器分配的高度。
`reveal` 用于请求显示一行，通常在选择改变时传入。

```rust
use plico_tree::prelude::*;

fn records(ui: &mut Ui<'_>, rows: &[(u64, String)]) {
    virtual_list(ui, rows.len(), 32., 240., None, |ui, index| {
        text(&rows[index].1).show(ui);
    });
}
```

固定行列表可用 `virtual_list_keyed` 按业务身份保留并移动行，或用
`virtual_list_with_snap` 设置行吸附。普通滚动只更新挂载范围。在屏幕之外卸载的
行，其编辑数据和选择应保存在应用状态中。

混合行高使用 `variable_virtual_list`。按索引递增测量可见行，通过未测行的估算
决定滚动范围，实际行高随后修正该范围。带选项的版本还可跳到某一行或行内区间、
按相对偏移滚动、保留一行挂载，并在同一索引换数据时通过 `generation` 失效缓存。

```rust
use plico_tree::prelude::*;

fn messages(ui: &mut Ui<'_>, rows: &[(u64, String)]) {
    variable_virtual_list(ui, rows.len(), 48., 360., |i| rows[i].0, |ui, i| {
        text(&rows[i].1).show(ui);
    });
}
```

需要分组和表头时，`data_table().section_headers(...)` 提供按视口挂载的分区标题。
可选集合的键盘前缀查找支持多词标签和重复字符循环选择。

[Tree 虚拟列表回归](../crates/plico-tree/tests/virtual_list.rs)覆盖大步长滚动、跨帧
指针命中、滚动条几何及测量复用。旧版即时声明 API 和当时的实现记录见
[历史虚拟列表文档](https://github.com/SunDoge/plico/blob/7d578f9cb71d767034ce4bce0a4d1d951567c3fa/docs/virtual-list.md)。
