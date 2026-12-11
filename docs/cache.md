# 缓存与输出路径优化


节点存储已经使用 SlotMap；本轮优化针对实际的输出克隆与快照开销。没有改变 immediate 声明模型，也没有把所有缓存改成一种容器。

## 实现

1. Scene.commands 从 Vec 改为 `CommandBuffer(Arc<Vec<PaintCommand>>)`。Scene.clone 和主题快照共享不可变命令；push/extend 等写入通过 COW 保留快照隔离。clear/reset 遇到共享存储直接丢弃引用，避免“先复制全部命令再清空”。唯一持有者清空时仍复用容量。读取、索引和迭代保持常见 Vec 用法；显式 Vec 赋值需要 `.into()`，需要拥有独立命令时使用 `.to_vec()`。
2. `FrameSource::render_frame` 负责准备布局、编码与合成主题层，返回节点数和 build/scene 毫秒数。运行时直接绘制留存场景，自定义帧源默认通过布局快照和绘制方法生成场景。原生 shell 与离屏 capture 走同一入口。
3. 原运行时将事件准备、动画推进和 backend 同步从 Vec 导出中拆开。历史报告里的 `BackendStats.placed_node_clones` 只计入该运行时导出时复制的节点，调用方自行 clone 不计入。
4. 主树和 Tooltip 分别借用为绘制根层，renderer 编码时顺序遍历，无需拼接复制。shader 的 DPI 修正也直接读取当前保留节点，避免 paint 阶段再复制一次整树。

旧的 `build_frame` / `Adapter.layout` 曾为测试和调试器返回拥有所有权的 Vec。当前 Tree 的测量使用保留 Scene 和显式的 `Scene::flattened()` 导出。

## 测量

```sh
cargo run --locked --release -p plico-desktop --example scene_work -- --rows 1000 --unculled > retained.csv
cargo run --locked --release -p plico-desktop --example scene_work -- --rows 1000 --unculled --flatten > flattened.csv
cargo test --locked -p plico-tree --test incremental
```

两个 CSV 使用同一组 Tree 工作负载。`--flatten` 把显式导出计入整帧 CPU 时间。
两组都输出原始 Scene 编码时间，以及声明、布局和绘制计数。独立的增量测试
在虚拟时钟下验证单个宽度与透明度动画在空闲、运行和收尾时的执行范围。

旧的 `cache` 和 `incremental` 探针，以及原 JSON 报告的生成方式，可在提交
`60615259` 的 `crates/plico-desktop/examples/` 下复查。

下表保留旧 immediate 后端的历史样本。该实验测量的是导出 placed 快照的开销，
与新版示例显式导出扁平场景的开销不同。

| 情况 | snapshot 路径 | retained 路径 | 节点导出克隆（80 帧） |
|---|---:|---:|---:|
| 空闲采样 | 292µs | 219µs | 80,160 → 0 |
| 单节点 opacity 动画 | 604µs | 535µs | 80,160 → 0 |
| 单节点 width 动画 | 1,214µs | 1,107µs | 80,160 → 0 |

历史报告还对 1001 条命令各测 200 次：复现旧 Vec 深拷贝操作的中位数为 55,343ns，共享 Scene 快照为 21ns。这是一个局部操作的对比，不能作为整帧或整个 GUI 的加速倍数。

reports/cache/before/report.json 是修改前运行原 incremental 示例的直接结果，after/report.json 是修改后的同一示例。它们只有单次各阶段样本，用于保留历史证据，不据此声称稳定百分比。

## 验证与边界

- renderer 单测验证共享命令指针、写入隔离、共享 reset 不复制、消费快照不破坏另一份内容。
- Plico incremental 测试断言 native 路径与事件准备导出克隆为 0，活跃 opacity 只同步一个节点、不运行主树布局，旧 Scene 仍独立可用。
- retained_frame.rs 对 Controls/Motion 的两种路径逐像素比较，包含 Tooltip、WGSL、主题转场开始/中间/结束。
- 对应版本的完整 workspace 测试、严格 Clippy、rustfmt 通过；静态 Gallery 场景覆盖浮层、标量、WGSL 与 Tooltip。历史测试数量不作为当前覆盖率承诺。

上述旧后端在 paint 变化时完整编码 Scene，在布局变化时重新 flatten。共享命令上的写入/追加可能触发整份 COW 复制，主题转场合成也没有因此变成 O(1)。这轮减少的是不必要的输出复制与不可变快照深拷贝，尚未实现按节点/子树缓存绘制片段、局部命令重编码或完整 O(活跃节点) 的渲染管线。UI 函数执行和 core 协调仍有自身开销。
