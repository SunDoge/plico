# 虚拟列表

用 `each(&items)` 声明切片、数组或 Vec，用 `each(0..count)` 按需生成行。
两者都只挂载可见行和附近的预加载行。默认上下各多保留 3 行，可用
`.overscan(n)` 调整。卸载后的编辑数据和选择应保存在应用状态中。

```rust
use plico_tree::prelude::*;

#[component]
fn records(ui: &mut Ui<'_>, rows: &[(u64, String)]) {
    each(rows).key(|row| row.0).item_height(32.).show(ui, |ui, row| {
        text(row.1.as_str()).show(ui);
    });
}
```

列表默认填满父容器分配的高度。嵌入纵向 `scroll()` 时与标题和其他列表共享视口。
`.height(240.)` 指定独立视口高度，`.standalone()` 强制使用独立的自适应视口。
`.snap(...)`、`.scroll_by(...)`、`.keep_row(...)`、`.track_cross_scroll(...)`
也会创建独立视口，建议每次声明都保留这些调用，只改变传入的值。

## 行高与定位

固定行高用 `.item_height(px)`，配合业务 key 和 `.animate_moves(Animation::SMOOTH)`
可以让保留的行在排序后移动到新位置。普通滚动不启动换位动画。
默认按需测量混合行高，未测行按 32 个逻辑像素估算。可用 `.estimated_item_height(px)`
调整初值。同一索引对应的内容或高度发生变化时，更新 `.generation(version)` 使旧测量失效。

```rust
use plico_tree::prelude::*;

#[component]
fn messages(ui: &mut Ui<'_>, rows: &[(u64, String)], reveal: Option<usize>) {
    each(rows).key(|row| row.0).estimated_item_height(48.).reveal(reveal)
        .show_indexed(ui, |ui, index, row| {
            if index.is_multiple_of(10) {
                text(format!("Group {}", index / 10)).show(ui);
            }
            text(row.1.as_str()).show(ui);
        });
}
```

`.reveal(Some(index))` 在本次声明中让目标行可见，优先于相对滚动。
可用 `.reveal_region(Some([top, bottom]))` 指定行内区间。索引从数据源起点算起，
例如 `each(100..200).reveal(Some(0))` 定位到值 100。越界请求会被忽略。
`.show_with_range(...)` 返回节点和挂载范围，包含预加载行，不计额外保留的拖动行。

## 从 0.9.1 迁移

| 旧入口 | 当前写法 |
| --- | --- |
| `virtual_list` | `each(0..n).item_height(h).height(viewport)` |
| `virtual_list_fill` | `each(0..n).item_height(h)`，需要嵌套独立滚动时加 `.standalone()` |
| `virtual_list_keyed` | `each(rows).key(key).item_height(h).animate_moves(animation)` |
| `virtual_list_with_snap` | `each(rows).key(key).item_height(h).snap(snap)` |
| `variable_virtual_list` | `each(rows).key(key).estimated_item_height(h)` |
| `variable_virtual_list_with_options` | 将各选项改成同名链式方法，调用 `.show_with_range(...)` |

需要分组和表头时，`data_table(items, key, label).section_headers(...)` 提供按视口挂载的分区标题。
可选集合的键盘前缀查找支持多词标签和重复字符循环选择。

[Tree 虚拟列表回归](../crates/plico-tree/tests/virtual_list.rs)覆盖大步长滚动、跨帧
指针命中、滚动条几何及测量复用。旧版即时声明 API 和当时的实现记录见
[历史虚拟列表文档](https://github.com/SunDoge/plico/blob/7d578f9cb71d767034ce4bce0a4d1d951567c3fa/docs/virtual-list.md)。
