# 增量执行

Tree 按节点身份调和声明。静态节点复用调用点身份，动态列表使用业务 key。布局与绘制失效沿祖先链传播，兄弟节点继续使用其缓存。

## 布局与绘制

- 固有尺寸探测按节点和约束保存。每个节点至多保留四组测量值；布局失效时删除该节点和相关祖先的记录，字体代次或主题尺寸变化时清空。
- 固有尺寸与已落位几何分别保存。父级重新求解时，可以使用未变化兄弟节点的测量结果和最终布局。
- 呈现位移、纯绘制变化和局部动画按节点更新。干净帧复用保留的 Scene 片段。已交给 renderer 的快照可以在更新之后继续使用。
- wgpu 根据前后 Scene 计算脏区。复杂滤镜、shader、背板采样或未知边界会扩大脏区或触发全量绘制。

`last_layout_runs()` 记录实际执行的控件布局回调次数。即使一千行中只有一个控件重新测量，父容器仍需要计算布局。可以分别测量回调次数与整帧耗时。

## 缓存与正确性边界

文字 shaping、SVG、shader、语义快照、hit-testing 子树包围盒和 GPU 资源分别维护
自己的 revision。主题、viewport、device scale、字体代次或无法确认的继承上下文会
扩大失效范围。语义和 hit-testing 的缓存必须与节点删除、modal/portal、滚动和
presentation transform 一起验证。

局部 damage 的正确性以全量绘制为 oracle。Tracker 会把与脏区部分相交的文字、描边
和原子效果扩张到完整命令 bounds，避免裁断抗锯齿像素。显式
`draw_scene_damaged` 绕过自动 tracker，调用者仍负责安全边界。

## 验证

```sh
cargo test -p plico-tree --test incremental
cargo test -p plico-renderer
cargo test -p plico-wgpu
cargo run --locked --release -p plico-desktop --example scene_work -- --rows 1000 --unculled
```

性能结论必须区分 declaration、backend commit、layout/flatten、Scene 编码、GPU 编码
和 present。历史 Regions/reactive 数据只保留在实验记录中，不描述当前运行路径。
更多结果见 [缓存与输出路径](cache.md)、[性能记录](performance.md) 和
[声明成本](immediate-diff-cost.md)。
