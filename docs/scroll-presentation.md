# 滚动声明与宿主表现分离

## 新声明 API 的滚轮探针

`wheel_work` 现在通过 `TreeSource` 测量像素滚轮输入，每种列表取 200 个实际移动帧。
普通列表有 1,000 行，滚动时只更新几何和绘制，应用零次重新声明。虚拟列表有 100,000 行数据，
滚动跨越行边界时更新已挂载行，同一行内的位移复用当前窗口。下一次输入到达时会先刷新滚动几何，
让命中测试看到新位置。探针覆盖事件分发到 CPU Scene 生成。

```sh
cargo run --locked --release -p plico-desktop --example wheel_work
cargo test --locked -p plico-tree --test virtual_list
```

Tree 版 `scroll_work` 覆盖偏移观察、粘滞分节标题、分栏、命中、文本选区、
开关、滑块和输入框。每个采样都先发实际移动视口的像素滚轮事件，再测 CPU 帧。
直接放在 `scroll()` 中的行或列可以用 `.sticky_header(inset)` 保持在视口的顶部
或左侧，后续标题会推开前一项。滚动时绘制、命中和语义位置共享同一份放置结果。

`scroll_work` 的旧版 CSV 使用的几何展开和控件指标来自旧运行时，下面保留为历史数据。
当前 CSV 记录应用声明、布局和绘制次数，以及 Tree 构建和命中耗时。

下文的历史样本来自旧运行时，包含直接滚动和平滑滚动两条路径。

2026-10-21。参考本机 MyGO runtime 中“重新构建 view / 仅重绘已有内容”的分层，继续使用 Plico 原有 retained 节点、增量后端和注入时钟，没有引入信号、订阅图或 memo。

## 已实现

之前平滑滚动的每个偏移变化都标记应用声明失效。现在滚动插值返回两个信息：画面是否改变、改变的容器是否在上次声明时读取了滚动几何。

- **普通滚动容器**：不读取 scroll_viewport 时，中间帧只更新宿主几何和 Scene，不执行 show，不重新运行 Taffy 布局。
- **虚拟列表或位置相关内容**：读取 UiContext::scroll_viewport 的容器，在自身偏移改变时仍重新声明。现有 VirtualList 自动通过同一读取路径登记，无需新增应用参数。
- **按容器记录**：初次读取即使还没有反馈、返回 None，也记录观察；下一次成功声明若不再读取，就清除该标记。没有“任意一处读过滚动就让所有容器失效”的全局开关。
- **事件几何**：事件准备阶段可直接提交当前滚动位置用于命中测试。最后一个滚动位置若在事件准备时完成，随后事件即使未命中控件，也会请求绘制尚未呈现的 Scene 版本，避免最终位置缺一帧。

实现为节点上的一个 Cell<bool> 元数据和 advance_scroll 的失效分类；不新增每帧分配、应用状态或运行时依赖。点击、编辑等输入仍可请求声明，不能理解成所有滚动期间的输入都不执行 UI。主动 build_frame 快照接口继续保留其显式构建语义；优化主要用于 native retained 帧。

## 验证与实验

```sh
cargo test -p plico-desktop --test scroll_presentation
cargo run --release -p plico-desktop --example scroll_work
```

六个回归覆盖：普通滚动中间帧跳过声明/布局且几何更新；读取偏移时失效并可停止观察；10000 行虚拟列表在呈现位置声明、节点数量有界；事件准备使用当前几何；首次 None 反馈和按容器观察；最终滚动帧在未命中事件下仍请求绘制。既有平滑滚动、窗口变化、输入和虚拟列表测试也通过。

性能示例使用 1000 个固定高度行容器及其文本，共 2002 个后端节点，预生成标签以免 format! 分配混淆结果。22 个往返滚动周期，前两个预热，其余各采样 10 个 16ms 虚拟时钟中间帧；每条件 200 次 CPU 样本。三轮各自 p50 的中位数：

| 条件 | p50 | 每采样 show 次数 | Taffy layout 次数 | 几何展开节点数 |
|---|---:|---:|---:|---:|
| 普通容器，仅宿主表现 | 897 µs | 0 | 0 | 2002 |
| 同场景，每帧强制 request_rebuild 对照 | 1142 µs | 1 | 0 | 2002 |
| 显式读取滚动位置 | 1143 µs | 1 | 0 | 2002 |

相对于强制声明对照，普通容器样本耗时约减少 21%。这是同一版本中的受控路径对比，不是老版本二进制对比。当时第一帧 wheel 事件后的声明不在中间帧采样内，仍会执行；下述第二轮消除了这个额外声明。没有窗口、GPU 提交或 present，不据此推断 FPS 或整体应用加速。

## 第二轮：滚轮事件本身不强制声明

2026-10-23。之前 Source 把每个 EventResponse.request_redraw 都转为 pending 声明。
即使普通滚动插值已经跳过 show，实际滚轮输入仍每次执行一次 show；平滑虚拟列表在
事件准备阶段更新可见行后，又因目标重定向执行一次相同位置的声明。

现在后端内部将事件的声明失效与重绘请求分开，公开 EventResponse 和应用 API 不变：

- 普通容器的滚轮只改变宿主滚动偏移或动画目标，不触发 show。
- 观察滚动位置的容器直接改变偏移时仍触发声明，包括关闭平滑滚动或 reduced motion。
- 平滑滚动仅改变目标时不声明；后续实际偏移变化仍按原有容器观察标记更新虚拟行。
- 直接滚动的 dirty 几何会在下一次事件准备或 retained 帧提交，即使没有进行声明。
- 已提交但尚未绘制的最终滚动位置只请求重绘，不使无关业务声明失效。
- 其他输入、待处理外部更新、逻辑动画及显式构建快照的语义不变。

下列命令在该轮的源码版本中复现表格：

```sh
cargo run --release -p plico-desktop --example wheel_work
cargo test -p plico-desktop --test scroll_presentation
```

探针包含真实 wheel 分发、shell 相同的 prepare_for_event、后端提交和 CPU scene 编码，
使用 16ms 虚拟时钟、预生成日志字符串，240 次采样中后 200 次计时。普通列表有 1000 行，
每行容器加文字；虚拟列表有 100000 行数据，仅声明可见行和 overscan。没有窗口、GPU
提交或 present。修改前后各运行三轮，以下为三轮 p50 的中位数：

| 场景 | 修改前 | 修改后 | show 次数/采样（前 → 后） |
|---|---:|---:|---:|
| 普通列表，直接滚动 | 1076 µs | 882 µs | 1 → 0 |
| 普通列表，平滑滚动 | 1224 µs | 884 µs | 1 → 0 |
| 虚拟列表，直接滚动 | 47 µs | 46 µs | 1 → 1 |
| 虚拟列表，平滑滚动 | 56 µs | 49 µs | 2 → 1 |

普通列表本机 CPU 样本下降约 18% / 28%。虚拟列表直接滚动的微小差异不视为收益，
它仍必须更新可见行。两条普通路径均无 Taffy layout；滚动几何展开和 scene 编码仍存在。
回归额外覆盖反复 wheel、观察/未观察、平滑/直接滚动组合，实际鼠标命中新位置，
虚拟行在后续输入前挂载，以及外部更新不被表现快路径吞掉。

## 边界

- 每帧仍完整展开滚动几何、更新空间/命中信息，并重新编码场景；结果不是 O(1)，未做 GPU-only scroll 或局部绘制命令片段。
- 观察只按容器和读取行为分类，未按可见行范围变化进一步跳过 VirtualList 声明。
- dev 热重载 replay 当前为传递反馈而读取所有滚动容器，仍保守地触发声明；没有更改模块协议，不能宣称 dev 获得相同收益。
- 可变高度列表、行锚点和 prepend 保持位置仍未实现。本轮优化不替代这些功能。

## 布局动画与滚动同时发生

2026-11-05。修复局部几何更新与滚动组合时的正确性问题：Taffy 的布局变化候选只
覆盖尺寸、位置变化的子树，不包含布局盒不变、但滚动偏移正在变化的其他容器。
只 patch 布局候选后，旧的 placed 滚动偏移会被回写到宿主，造成滚动冻结或跳动。

当同一帧同时有布局失效和滚动失效时，使用现有完整几何展开路径提交全部偏移，
不走局部布局 patch。纯滚动继续跳过 Taffy 和应用声明；只有布局变化时仍可局部
patch。没有增加新的应用 API、计时器或独立动画循环。

`cargo test -p plico-runtime --test scroll_layout_motion` 使用虚拟时钟覆盖应用逐帧
修改尺寸，以及宿主 `Motion::Smooth` 两种路径。修复前两者第一帧均冻结；修复后
每个采样的偏移持续前进并准确到达目标，宿主动效也不会额外执行 show。

## Overlay 滚动条自动隐藏

默认初始隐藏。滚动（包括程序设置的实际偏移变化）或鼠标进入滚动区时显示；
鼠标在区域内部停留不会无限延长可见时间。空闲 800ms 后以 smoothstep 曲线在
200ms 内淡出。鼠标停在滚动条轨道/滑块上或正在拖动时保持显示；离开/释放后
重新开始空闲计时。到达边界的滚轮输入也能重新显示滚动条。

可见性是 Adapter 按 NodeId 管理的表现状态，不写入应用状态，不使 C#/Rust show
为淡出动画重新声明，不需要 Signal 或应用级计时器。只遍历已索引的 scroll ports；
透明度变化标记对应 scene 节点和绘制修订，不触发布局。等待阶段复用同一 scene，
淡出结束或稳定悬停后不再因滚动条请求动画帧。当前空闲等待沿用宿主已有的
animation-frame 调度；没有增加线程/定时器，也尚未改为 deadline-only 唤醒。

隐藏后的滚动条不参与点击命中；几何仍可供边缘 hover 唤醒使用。已有 transform、
clip、modal 边界继续约束 hover。关闭容器滚动能力或卸载节点时清除计时状态。
reduced-motion 下保留 800ms 等待，之后直接隐藏，跳过淡出过渡。

时间来自注入的 Clock/FrameTime。虚拟时钟测试覆盖初始隐藏、进入、半程透明度、
结束后停帧、悬停/拖动、关闭滚动和卸载；同时验证缓存 scene 改变而 show 次数及
layout 次数不增加。C# Warden 的 self-test 还验证原生淡出采样没有额外进入 C#。
离屏 Capture 是冻结动画的状态快照，不用于检验半程淡出；中间帧由 runtime 的
retained-frame 测试检查。

## 纯滚动帧复用节点索引

参考 MyGO 在已有节点上改变滚动偏移的做法，Plico 在重新展开滚动几何时同步检查每个槽位的节点身份和可滚动轴。一次滚动没有同步应用节点、移除节点或触发布局变化，且所有槽位匹配时，复用节点到槽位的映射、滚动容器列表和控件对齐列表。命中测试仍会失效并读取本帧的新几何，拖动中的滚动条仍保留交互状态。节点重排、滚动轴或控件类型变化时，走完整索引更新。[布局展开](../crates/plico-renderer/src/layout.rs) · [宿主索引](../crates/plico-runtime/src/adapter/layout.rs)

重新验证 `scroll_work` 时改用离散滚轮输入，探针要求每个采样帧都实际更新滚动几何。当前的像素滚轮事件会直接滚动，旧探针在事件之后主要采到了静止帧。新对照使用 1000 行、2002 个展开节点，修改前后各运行四轮，每轮采样 200 个滚动帧，不创建窗口或提交 GPU。

| 场景 | 修改前 CPU p50 | 修改后 CPU p50 |
| --- | ---: | ---: |
| 普通滚动 | 175.9–190.1 µs | 157.2–171.2 µs |
| 每帧强制声明 | 687.9–711.3 µs | 669.7–691.5 µs |
| 应用读取滚动位置 | 688.7–710.0 µs | 666.2–695.7 µs |

普通滚动的 CPU p95 从 179.8–194.5 µs 降到 163.9–175.1 µs。三种模式每个采样帧都展开 2002 个节点，均未运行 Taffy 布局。普通滚动执行零次应用声明，另外两种每个采样帧依然执行一次应用声明。[复测代码](../crates/plico-desktop/examples/scroll_work.rs)

## 纯滚动帧复用文字对齐

参考 MyGO `434ef095` 将布局、节点同步和重绘分开，Plico 在纯滚动重新投影后，从节点 ID 缓存读取文字尺寸，并把居中偏移应用到新内容坐标。此前每次还要查找应用节点、解析控件样式并读取 Taffy 的边框和内边距。字体缓存变化、弹层定位和垂直粘性位移继续使用常规对齐流程。回归在滚动中逐帧比较常规布局的按钮文字位置和换行开关的标签与指示器，并清空字体缓存验证对齐重建。[对齐实现](../crates/plico-runtime/src/adapter/layout.rs) · [回归](../crates/plico-desktop/tests/scroll_control_alignment.rs)

`scroll_work` 的 1000 个带标签开关场景，每轮测量 200 个纯滚动帧，两版各四轮，均展开 1002 个节点并命中 1000 次控件尺寸缓存。CPU 中位数由 488.0–490.5 µs 降到 405.8–412.1 µs，p95 由 508.9–518.5 µs 降到 417.2–424.8 µs。计时覆盖运行时到 CPU Scene 编码。

当前的 Tree 回归对照纯滚动帧和强制重新布局帧，逐帧比较控件语义边界、字形坐标和滚动区域的绘制命令。清空字体缓存的帧也参与对照。两个 wgpu 像素用例在 1× 和 1.5× 下比较保留片段的增量绘制和展平后的全量绘制，并检查屏外控件在 wgpu 准备阶段减少绘制项。上面的 CPU 编码测量来自旧适配器实现。[Tree 回归](../crates/plico-desktop/tests/scroll_control_alignment.rs)

## 粘性标题局部更新变换

对照 MyGO 的 `place` 对设置了粘性定位的节点单独应用位移，Plico 复用已放置节点的索引，只遍历设置了垂直粘性的节点，也从该索引查找相邻的推挤目标。祖先齐全时，粘性位移只使受影响的子树重新计算变换，嵌套位移合并在同一范围内。缺少祖先的放置结果继续完整刷新变换。[实现](../crates/plico-runtime/src/adapter/sticky.rs) · [推挤与索引更新回归](../crates/plico-runtime/tests/sticky.rs)

`scroll_work` 的 1000 行列表每 100 行设置一个粘性标题。两版各四轮，每轮计时 200 帧。粘性标题场景的 CPU p50 从 188.6–202.6 µs 降到 163.4–177.4 µs，p95 从 193.6–207.4 µs 降到 168.0–180.8 µs。无粘性标题的对照两版中位数均约为 156–171 µs。两种场景每帧均展开 2002 个节点、跳过应用声明和 Taffy，计时截至 CPU Scene 编码。

## 分栏只重新放置滚动的子树

借鉴 MyGO `43b70acf` 保留未变化子树布局的做法，Plico 在单个垂直滚动容器发生偏移时，可以只重新展开它所在的子树。局部路径要求节点结构、父级几何和裁剪稳定，子树至多占已放置节点的一半。多个滚动容器同时变化，或涉及回弹、粘性、浮层和结构变化时，继续完整放置。局部路径刷新命中几何，另一栏的节点和绘制数据继续使用现有放置结果。回归使用完整布局作对照，逐项检查位置、变换、文字原点、裁剪和滚动条状态。[实现](../crates/plico-runtime/src/adapter/layout.rs) · [回归](../crates/plico-runtime/tests/split_scroll_projection.rs)

`scroll_work` 的分栏场景含 120 行滚动内容和 880 行静止内容。两版各四轮、每轮 200 个滚动帧。展开节点从 2004 个降到 241 个，CPU p50 从 161.9–176.9 µs 降到 71.8–74.2 µs，p95 从 165.1–180.6 µs 降到 73.3–75.9 µs。仅含单个全页滚动区的对照两版中位数均约 155–170 µs。两种场景均跳过应用声明和 Taffy，计时截至 CPU Scene 编码。

### 局部滚动后复用命中索引

对照 MyGO `124b01c7` 将变换产生的越界几何更新到祖先，Plico 在下一次命中查询时只重算滚动子树与它的祖先边界，并保留静止分栏的索引。节点拓扑变化、多个滚动区变化或其他显示变换仍触发完整刷新。回归在分数偏移下与完整放置的命中结果逐点对照，覆盖移动到父框外的按钮及滚动区的裁剪边缘。

用 `cargo run --locked --release -p plico-desktop --example scroll_work` 复测 `split_hit`。两版交替各跑两轮，每轮在 200 个实际改变滚动位置的帧后执行命中查询。首次查询和索引更新的 CPU p50 从 47.97–49.71 µs 降到 6.16–6.21 µs。此前的 Scene 编码耗时在两版中均约为 44 µs。[命中索引](../crates/plico-runtime/src/adapter/hit.rs) · [回归](../crates/plico-runtime/tests/split_scroll_projection.rs)

### 全量滚动保留命中拓扑

全量滚动投影也能复用命中索引的父子关系和遍历顺序。投影校验旧槽位的节点 ID、父节点、深度和滚动轴，首次命中查询从当前槽位直接重算边界。节点拓扑变化时重建索引。回归覆盖两个滚动容器同一帧移动、追加节点，以及节点 ID 的前序顺序相同但父节点发生变化。[运行时命中回归](../crates/plico-runtime/tests/split_scroll_projection.rs) · [布局投影回归](../crates/plico-renderer/src/layout.rs)

相同的 Release 基准用 `full_hit` 和 `split_hit` 对照这一轮修改，两版各四轮，每轮 200 个移动帧。1000 行单栏场景的首次查询 p50 从 53.32–54.00 µs 降到 14.42–14.63 µs。分栏场景从 6.16–6.19 µs 降到 2.45–2.50 µs。单栏进入命中查询前的滚动处理和 Scene 编码耗时分别为 156–170 µs 和 156–169 µs。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 沿绘制顺序逆向查询

对照 MyGO `124b01c7` 的 `hitIn`，Plico 从最后绘制的子节点开始，沿前一个兄弟和父节点继续查询，不再为每次查找构造待检查栈。索引复用父节点的最后一个子节点链接来记录兄弟顺序，构建拓扑时也省去按节点大小分配的临时数组。回归覆盖重叠的交互节点、顶层非交互节点以及禁用后命中下一层。[遍历](../crates/plico-runtime/src/adapter/hit.rs) · [绘制优先级测试](../crates/plico-runtime/tests/hover.rs)

两版各四轮，每轮 200 帧。行内只有文本的 1000 行单栏样本用同一坐标连续查询两次。包含索引更新的首次查询 p50 从 14.50–14.63 µs 降到 13.67–13.90 µs，第二次查询从 2.89–2.98 µs 降到 2.30–2.32 µs。分栏第二次查询从 0.85 µs 降到 0.70–0.72 µs。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 绘制顺序标记实验

对照 MyGO `124b01c7` 的 `zUsed`，试验在节点同步时统计非默认绘制顺序，计数为零时直接按 Taffy 子节点顺序展开。选择路径的运行时分支和编译期特化都做了 Release 对照。孤立的 2000 同级节点投影由约 105 µs 降到约 103 µs，但固定 CPU、交替采样的 1000 行正式滚动场景中，编译期特化版的滚动到 Scene 编码中位数为 175.05–175.09 µs，原实现为 167.11–169.94 µs。运行时分支版在相同场景也略慢。实验结束后恢复原来的同级顺序检查。[滚动探针](../crates/plico-desktop/examples/scroll_work.rs)

探针增加 `backend_p50_us`，读取适配器已有的工作计时，包含投影、滚动状态对齐和后续表现更新。恢复原路径后的一轮基准中，1000 行单栏从滚动采样到 Scene 编码的中位数为 172 µs，其中适配器更新的中位数为 128 µs。两者分别采样取中位数。[计时位置](../crates/plico-runtime/src/adapter/mod.rs)

### 只为滚动容器查询偏移

参考 MyGO `e577a4d7` 的 `place`，普通布局节点直接使用父级位置，不再查询滚动偏移表。滚动容器只应用仍开启的轴，关闭某个轴后，本帧布局就会忽略该轴的残留偏移。回归覆盖垂直滚动容器忽略横向偏移，以及关闭滚动后子节点恢复自然位置和裁剪。[放置实现与回归](../crates/plico-renderer/src/layout.rs)

固定 CPU，Release 基准每版四轮，每轮 200 个移动帧。1000 行单栏的滚动至 CPU Scene 编码 p50 从 163.0–166.2 µs 降到 163.0–163.6 µs，1000 个输入框从 197.6–199.9 µs 降到 194.5–197.3 µs。两版展开相同数量的节点，并跳过 Taffy 和应用声明。单栏收益较小，两组范围有重叠。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 可选择文本保留段落排版

对照 MyGO `1cda950d` 将段落排版与视口绘制分离的做法，Plico 在节点槽位、布局和绘制声明保持稳定的纯滚动帧复用段落排版及局部选区矩形。选区命中读取滚动后的内容原点和裁剪。文本、字体和挂载结构变化仍会触发段落更新。回归覆盖已有选区滚动、滚动后重新拖选，以及修改已选段落。[实现](../crates/plico-runtime/src/adapter/mod.rs) · [回归](../crates/plico-runtime/tests/adapter_work.rs)

`scroll_work` 的 `selectable` 场景启用文本选择，计时期间没有拖选。固定 CPU、两版各四轮，每轮 200 个移动帧。1000 行滚动至 CPU Scene 编码的中位数从 577.61–587.49 µs 降到 170.37–172.79 µs。适配器阶段从 534–544 µs 降到 127–130 µs。两版都展开 2002 个节点，均跳过应用声明和 Taffy 排版。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 跨段落选区顺序遍历

对照 MyGO `1cda950d` 的段落顺序绘制和范围复制，Plico 以同一个段落范围迭代器更新高亮、构造复制内容和判断菜单落点。更新高亮时按已放置节点顺序消耗范围，普通文本复制直接拼接借用的切片。反向选择、嵌套的独立选择区和聚焦链接有回归覆盖。[选区实现](../crates/plico-runtime/src/selection.rs) · [Markdown 复制回归](../crates/plico-markdown/tests/copy_selection.rs)

`select_all` 场景在 1000 段滚动中每帧触发全选并更新高亮。固定 CPU，两版各四轮，每轮计时 200 帧。滚动至 CPU Scene 编码的中位数从 1.546–1.589 ms 降到 1.202–1.239 ms。随后生成全选纯文本的中位数从 95.42–96.51 µs 降到 5.93–6.26 µs。复制计时覆盖文本构造，系统剪贴板交互另计。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 只在段落失效时刷新排版

对照 MyGO `1cda950d` 独立维护段落排版与选区的做法，Plico 在拖选、全选和链接焦点变化时直接使用现有段落排版来更新选区矩形。布局、文字内容、节点可选择性和模态输入范围变化时继续刷新段落。同一 `select_all` 对照中，四轮各 200 帧，滚动至 CPU Scene 编码的中位数从 1.207–1.229 ms 降到 0.793–0.854 ms。测试确认拖选和纯滚动均可跳过段落扫描，修改已选段落仍会使旧选区失效。[选区刷新](../crates/plico-runtime/src/selection.rs) · [交互回归](../crates/plico-runtime/tests/adapter_work.rs)

### 复用未变段落的选区矩形

已有高亮且字节范围相同的段落保留放置节点中的局部矩形。选区端点移动时，只为范围变化的段落生成矩形。清除再选中会重建已删除的矩形，段落重新排版后也会重新生成。回归覆盖反向选区只移动一端、清除后重选和窗口尺寸变化。[高亮实现与测试](../crates/plico-runtime/src/selection.rs)

相同的 `select_all` 场景两版各四轮，每轮 200 帧，包含滚动和重复全选同一范围。CPU 至 Scene 编码的中位数从 793–809 µs 降到 195–197 µs。稳定后每帧生成的选区矩形段落数从 1000 个降到 0 个。基准没有计入 GPU 和屏幕呈现。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 减少拖选命中的裁剪查询

对照 MyGO `1cda950d` 先用段落高度定位候选再读取文字布局的做法，Plico 直接索引已放置的段落节点，先用矩形判断候选，再解析真实变换和祖先裁剪。拖出视口时用未裁剪边界估算距离下界，保留最近可见段落。候选距离相同仍按原始绘制顺序决定优先级。[命中实现](../crates/plico-runtime/src/selection.rs)

固定 CPU，1000 段滚到中间的小数偏移，两版各四轮，每种坐标每轮计时 500 次。点中段落的查询中位数从 107.5–109.8 µs 降到 5.98–6.08 µs，视口内拖选从 110.1–113.4 µs 降到 46.5–47.4 µs，拖出上边缘从 111.3–114.2 µs 降到 54.2–55.1 µs。探针同时核对上下边缘的目标段落和横向视口外的空结果。可运行 `cargo test --locked --release -p plico-runtime --lib profile_selection_point -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 只更新有选区或链接焦点的段落

参考 MyGO `e577a4d7` 按段落投影选区，Plico 直接访问当前高亮范围，并按节点 ID 清除之前的高亮。曾被高亮的段落即使暂时没有放置，也会清掉缓存绘制数据。输入事件未移动选区端点时跳过此次高亮刷新，布局和链接焦点仍通过各自的失效路径更新。回归覆盖反向选区、嵌套选择区及清除后重新选中。[实现与回归](../crates/plico-runtime/src/selection.rs)

Release `select_all` 场景固定 CPU，各四轮、每轮 200 帧。滚动中重复全选同一范围时，CPU 至 Scene 编码的 p50 从 186.4–189.5 µs 降到 161.5–165.0 µs，适配器从 143–146 µs 降到 119–122 µs。随后构造剪贴板纯文本的 p50 从 5.59–5.68 µs 变为 6.48–6.64 µs。该对照测量重复全选，拖动端点时仍会更新选区。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 拖选先确定段落，再查字符位置

参考 MyGO `e577a4d7` 在确定最近段落后才调用编辑器字符命中的做法，Plico 在选区命中时复用段落对应的放置槽位，候选按边界和裁剪筛选，最后只在选定段落中定位字符。槽位身份对不上时按节点 ID 重新定位。回归覆盖旧槽位下的反向按词拖选。[命中实现](../crates/plico-runtime/src/selection.rs)

固定 CPU，1000 段文档滚到中段，两版各四轮、每种坐标每轮采样 500 次。普通点击的查询 p50 从 5.95–6.01 µs 降到 1.67–1.80 µs，视口内拖选从 45.3–46.7 µs 降到 39.5–40.1 µs，拖出上缘从 52.8–54.2 µs 降到 42.6–43.4 µs。该探针只计命中查询，滚动更新和高亮重绘另计。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 一次拖选查询中复用同级段落的裁剪

参考 MyGO `e577a4d7` 使用已求得的可见矩形筛选段落的做法，同级段落在一次 Plico 命中查询中共用父级的裁剪交集。段落自身裁剪或共享元素转场仍按节点计算。回归把复用路径和逐节点计算逐项对照，覆盖平移后的单轴滚动裁剪、部分可见段落和父节点切换。[实现](../crates/plico-runtime/src/presentation.rs) · [回归](../crates/plico-runtime/src/selection.rs)

沿用 1000 段基准，各四轮、每个坐标每轮 500 次。视口内拖选的查询 p50 从 39.51–40.18 µs 降到 3.83–3.86 µs，拖出上缘从 41.04–42.62 µs 降到 5.65–5.69 µs，拖出下缘从 40.07–41.79 µs 降到 5.45–5.46 µs。普通点击约 1.6 µs。测量范围为命中查询。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 拖到视口边缘时继续滚动和选字

参考 MyGO `e577a4d7` 的 `scrollTextSelection`，按住鼠标拖至滚动容器的上下边缘时，Plico 用帧时钟推进离起始段落最近的垂直滚动区。指针停在边缘也会继续滚动。每次放置更新后按新几何定位选区端点，抬起鼠标或取消即停止。虚拟时钟回归验证八个无新指针事件的帧持续延伸选区，释放后偏移保持稳定。该场景未触发应用声明或 Taffy 排版。[实现与回归](../crates/plico-runtime/src/selection/edge_scroll.rs)

固定 CPU，1000 段文档以 8 毫秒步长输入指针事件并逐帧滚动，四轮各计时 200 帧。从处理指针事件到 CPU Scene 编码的 p50 为 90.7–92.2 µs，p95 为 99.6–101.1 µs。基准检查每帧实际更新滚动位置，并确认选区跨过 60 段。用 `cargo test --locked --release -p plico-runtime --lib profile_text_selection_edge_scroll -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 用键盘跨段落移动和扩展选区

参考 MyGO `e577a4d7` 的 `textSelectionKey`，已激活的只读选区支持方向键、Home/End、文档首尾及 Shift 扩展。上下移动保留目标列，段落间移动限制在同一个选择区，滚动区会让目标端点进入视口。横向移动复用绘制布局的视觉字符边界，几何只在键盘用到的段落中建立。回归通过正常指针和键盘入口检查短行、嵌套选择区、Unicode 组合字和滚动揭示。[实现与回归](../crates/plico-runtime/src/selection/keyboard.rs)

按词移动与可编辑输入框共用快捷键和分词规则。macOS 使用 Option 加左右方向键，其他平台使用 Ctrl；Shift 扩展当前选区。回归覆盖下划线分词、组合字符、中日韩独立字、反向书写段落，以及跨段落时跳过独立选择区。[分词实现](../crates/plico/src/input/word.rs) · [快捷键回归](../crates/plico-runtime/src/selection/keyboard.rs)

### 按段落索引复制短选区

参考 MyGO `e577a4d7` 的 `selectedTexts` 直接遍历选中的段落范围，Plico 在刷新段落布局时记录节点到文档顺序的索引，并记录段落在所属选择区内的序号。端点排序、菜单的选区判断和富文本复制跳过无关段落。自定义复制回调收到的序号仍按所属选择区计算，嵌套选择区内的段落独立编号。[选区代码](../crates/plico-runtime/src/selection.rs)

固定 CPU，Release 下从 1000 段文档的倒数第二段复制三个字符，每版交替四轮、每轮计时 2000 次。构造富文本剪贴板请求的 p50 从 2.480–2.492 µs 降到 0.103–0.106 µs。该测量包含回调和数据构造，系统剪贴板操作及首次段落索引构建另计。用 `cargo test --locked --release -p plico-runtime --lib profile_selection_copy -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 声明顺序和绘制层级独立

对照 MyGO `e577a4d7` 的 `collectSelectable`，Plico 按声明顺序为每个选择区索引段落。复制、全选、键盘跨段落和菜单默认端点共用这个索引。指针命中继续按绘制层级处理重叠。回归反转两个段落的绘制层级，并确认复制和键盘定位仍按声明顺序。[选区实现与回归](../crates/plico-runtime/src/selection.rs)

两个外层段落之间插入包含 1000 段文字的独立选择区。固定 CPU，两版各四轮，每轮计时 2000 次外层选区纯文本构造，p50 从 347–368 ns 降到 72–79 ns。计时只覆盖复制内容构造，索引重建和系统剪贴板写入另计。用 `cargo test --locked --release -p plico-runtime --lib profile_nested_selection_copy -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 拖选只查询所属选择区

对照 MyGO `e577a4d7` 按选择区过滤拖选候选，Plico 在多选择区的文档里为每个区保留绘制顺序。拖选只查询它起始的选择区，并继续让重叠段落中绘制在最上层的候选优先。单选择区复用现有的段落数组。回归让同一区的两个段落发生重叠，验证绘制顺序仍决定拖选命中，而复制遵循声明顺序。[实现与回归](../crates/plico-runtime/src/selection.rs)

两个外层段落之间插入含 1000 段的独立选择区。固定 CPU，四轮各 2000 次在内层区域查询外层选区的拖选端点，p50 从 0.692–0.850 µs 降到 0.304–0.305 µs。单选择区的对照约为 4.7 µs，两版测量范围重叠。计时只覆盖命中查询。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 局部编辑复用其他段落的排版

参考 MyGO `e577a4d7` 按段落保留编辑器与排版状态的做法，Plico 刷新选区索引时会复用未改段落的局部布局和已生成的光标几何。节点身份、内容宽度、文字来源、绘制失效状态及字体缓存版本共同决定复用。回归验证修改一段文字会使该段失效，并验证字体缓存变化会使原先稳定的段落重新计算。[实现与回归](../crates/plico-runtime/src/selection.rs)

固定 CPU，1000 段文档中交替修改首段文字，两版各四轮、每轮 100 帧。更新到 CPU Scene 编码的 p50 从 1.030–1.039 ms 降到 0.956–0.960 ms，适配器阶段从 610–616 µs 降到 531–534 µs。索引仍检查全部段落的归属和顺序。可运行 `cargo test --locked --release -p plico-runtime --lib profile_selectable_paragraph_edit -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 原地更新固定宽度段落的选区索引

参考 MyGO `e577a4d7` 按段落更新文本状态的做法。布局确认叶子节点的槽位、父节点和内容宽度稳定，且当帧只同步已索引的纯文本叶子时，Plico 原地更新这些条目。归属、结构、字体版本或这次布局后的再次投影有变化时，仍重新检查索引。已选中段落的末尾追加会保留选区，替换中间的原有文字会清除旧选区。[实现与回归](../crates/plico-runtime/src/selection/refresh.rs)

沿用 1000 段文档修改首段的基准，固定 CPU，两版各四轮、每轮 100 帧。选区索引每帧访问节点数从 1002 降到 1。更新到 CPU Scene 编码的 p50 从 0.966–1.005 ms 降到 0.626–0.640 ms，适配器阶段从 543–575 µs 降到 191–198 µs。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 同槽位的布局更新复用放置索引和命中拓扑

参考 MyGO `e577a4d7` 保留稳定节点状态、局部更新界面几何的做法。Plico 在局部布局更新保持节点槽位、父子关系、内容宽度和滚动轴时复用放置索引。控件或编辑器的对齐索引成员变化时会重建索引。指针查询会更新命中边界，并保留原有的父子和兄弟关系。回归验证按钮移走后旧位置不再命中，新位置仍指向同一个节点。[布局实现](../crates/plico-runtime/src/adapter/layout.rs) · [命中回归](../crates/plico-runtime/tests/hover.rs)

1000 段文档固定宽度的首段编辑基准中，两版各四轮，每轮 100 帧。CPU 至 Scene 编码 p50 从 618–630 µs 降到 604–613 µs，适配器阶段从 189–192 µs 降到 175–178 µs。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 从变化的子树重新组合变换

参考 MyGO `e577a4d7` 的 `repose`，局部布局保持放置槽位时，Plico 从最外层的变更子树重新计算窗口坐标和累积透明度。父节点同时发生变换时，它的子树只更新一次。回归验证单独移动按钮只组合其子树，并检查父级平移和子级布局同时变化时，按钮及相邻控件的命中位置都正确。[变换更新](../crates/plico-runtime/src/presentation.rs) · [命中回归](../crates/plico-runtime/tests/hover.rs)

1000 段文档固定宽度的首段编辑基准，两版各四轮，每轮 100 帧。CPU 至 Scene 编码的 p50 从 597–608 µs 降到 587–594 µs，适配器从 172–174 µs 降到 157–160 µs。单段更新的回归确认只重新组合一个段落。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 局部变换后增量刷新命中边界

参考 MyGO 保留未变节点命中边界的做法，Plico 的滚动投影和局部变换共用子树失效路径。首次命中查询只刷新变动子树与祖先的边界。连续更新的范围互相包含时保留外层。结构变化仍会重建命中拓扑。[命中缓存与回归](../crates/plico-runtime/src/adapter/hit.rs)

1000 段文档的固定宽度首段编辑，两版各四轮、每轮 100 帧。更新后的第一次命中查询 p50 从 10.26–10.29 µs 降到 4.77–4.82 µs。首次查询计入边界刷新，前一帧的更新和 Scene 编码另计。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 合并独立子树的命中边界刷新

多个小区域同时移动时，先更新各自子树，再按自底向上的顺序更新它们的祖先，共享祖先只处理一次。队列最多保留八个独立子树，累计范围较大时回退到批量边界刷新。[实现](../crates/plico-runtime/src/adapter/hit.rs)

在 1000 个静止行旁同时移动两个按钮，两版固定 CPU 各四轮，每轮 200 帧。移动后的首次命中查询 p50 从 8.18–8.26 µs 降到 0.467–0.519 µs。探针逐帧验证两个按钮在新位置都能命中，旧位置停止命中。可运行 `cargo test --locked --release -p plico-runtime --lib profile_disjoint_hit_updates -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 宽列表按同级绘制顺序分组筛选命中

沿用 MyGO `e577a4d7` 的逆绘制顺序，Plico 给宽父节点的连续同级子树每 16 个缓存一个边界并集。指针在并集外时跳过整组，进入组内仍按原来的层级和裁剪规则判断。变换和局部布局会重新计算受影响的边界。回归验证列表末尾的控件移到首行上方时能优先命中，移走后首行恢复命中。[实现](../crates/plico-runtime/src/adapter/hit.rs) · [重叠回归](../crates/plico-runtime/tests/hover.rs)

在 1000 个按钮的滚动列表中，两版各四轮、每轮 200 个实际滚动帧。首行命中首次查询的 p50 从 17.38–17.44 µs 降到 15.34–15.46 µs，同帧第二次查询从 2.08–2.12 µs 降到 0.392–0.436 µs。两按钮独立移动的对照从 0.510–0.513 µs 变为 0.517–0.537 µs。可运行 `cargo test --locked --release -p plico-runtime --lib profile_wide_hit_walk -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 命中直接复用节点和简单坐标变换

像 MyGO 的命中函数一样，Plico 在检查自身和祖先裁剪时直接使用已取得的节点。单位变换可复用布局边界，平移坐标只需相减，其他仿射变换继续求逆。回归覆盖父子同时平移时的命中和祖先裁剪。[坐标与裁剪实现](../crates/plico-runtime/src/presentation.rs) · [回归](../crates/plico-runtime/tests/hover.rs)

沿用千按钮列表，每版各四轮、每轮 200 个滚动帧，首次查询 p50 从 15.45–15.51 µs 降到 9.84–10.69 µs，同帧第二次查询从 0.400–0.429 µs 降到 0.338–0.389 µs。独立移动两个按钮的对照从 0.483–0.599 µs 变为 0.426–0.502 µs。计时只覆盖命中查询。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 命中遍历提前排除裁剪区外的子树

参考 MyGO `e577a4d7` 在精确命中前用裁剪范围排除不可交互内容的做法。Plico 在进入有裁剪的父节点时，先用该节点的实际变换检查指针。指针在裁剪之外时跳过整棵子树，继续查找后面的命中候选。共享元素飞行动画或放置祖先链缺失时继续逐候选检查。回归覆盖平移后切换裁剪和恢复子节点溢出命中。[实现](../crates/plico-runtime/src/adapter/hit.rs) · [回归](../crates/plico-runtime/tests/hover.rs)

Release 下四轮、每轮 2000 次暖缓存查询。指针在千行滚动区外并命中其后的按钮时，普通列表 p50 从 522–539 ns 降到 173–183 ns。若裁剪区外有 1000 个重叠控件，p50 从 57.5–61.9 µs 降到 169–190 ns。滚动区内的千行命中对照基本持平，首次命中的边界刷新另计。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 纯滚动复用绘制顺序

参考 MyGO `e577a4d7` 的滚动投影沿用节点关系和已有布局盒的做法，Plico 在纯滚动且每个节点都已放置时，直接按上一帧的绘制顺序访问节点，避免逐个读取兄弟节点的排序键。几何、裁剪和表现变换仍由同一个投影函数计算。声明变化、浮层重新定位以及放置列表不完整时走常规路径。[投影实现与回归](../crates/plico-renderer/src/layout.rs)

Release 下用 `cargo run --locked --release -p plico-desktop --example scroll_work` 交替测两版，各四轮、每轮 200 帧。千行普通列表的 CPU 帧 p50 的跨轮中位数从 183.8 µs 降到 176.0 µs，粘滞标题列表从 194.0 µs 降到 179.1 µs。输入框和分栏对照基本持平。计时包含 Scene 编码，未计 GPU 提交和窗口呈现。回归逐帧比对嵌套双轴滚动、RTL、小数弹性偏移、绘制层级和缩放下的布局几何与 Scene。

### 局部移动时复用同级分组边界

沿用 MyGO `124b01c7` 在节点位置改变后向祖先标记溢出的做法。Plico 的宽列表按绘制顺序缓存分组边界，局部移动时标记所属分组。祖先合并时只重新计算有变化的分组，其他分组复用原边界。整表滚动仍走批量更新。回归覆盖不同组的按钮同时移动，一个覆盖较早绘制的兄弟节点，一个移到父节点边界外，随后两者恢复原位。[实现](../crates/plico-runtime/src/adapter/hit.rs) · [回归](../crates/plico-runtime/tests/hover.rs)

千按钮列表每帧移动两个按钮，两版各四轮、每轮 200 帧，移动后首次命中查询 p50 从 4.74–4.92 µs 降到 1.38–1.39 µs。整表滚动对照从 9.85–9.94 µs 变为 9.51–9.97 µs。可运行 `cargo test --locked --release -p plico-runtime --lib profile_wide_hit_updates -- --ignored --nocapture` 复测。[基准](../crates/plico-runtime/src/selection/point_profile.rs)

### 剔除屏外开关和复选框

对照 MyGO 按控件外框和阴影范围判定可见性的做法，内置开关和复选框在绘制片段上记录保守范围，包含旋钮阴影。命令缓冲区发生修改时丢弃记录。对有文字的控件，标签测量后能放入内容框才启用剔除，绘制范围也给标签留出外伸余量。可能溢出的控件走原先的保守路径。[指示器绘制](../crates/plico-runtime/src/toggle.rs) · [编码器](../crates/plico-renderer/src/scene.rs)

固定 CPU，`scroll_work` 的 1000 个带标签开关场景，两版各四轮，每轮 200 个运动帧。滚动至 CPU Scene 编码的 p50 从 414–446 µs 降到 96–101 µs，两版都展开 1002 个节点并复用控件对齐指标。1× 和 1.5× 的 wgpu 回归把小数滚动帧逐像素与移除范围记录后的编码比对，同时确认离开视口后的开关确实不再发出绘制命令。[基准](../crates/plico-desktop/examples/scroll_work.rs) · [像素回归](../crates/plico-desktop/tests/scroll_control_alignment.rs)

### 剔除屏外滑块和跳过无关热区更新

滑块沿用同一套绘制范围记录，覆盖轨道、离散刻度、按住时放大的滑块、描边和阴影。区间滑块使用独立的所属节点索引更新两个语义热区。单滑块列表不会进入这段遍历。像素回归在 1× 和 1.5× 对照水平、垂直、区间滑块，以及按住滑块后的小数滚动，验证屏外绘制被省略。[滑块实现](../crates/plico-runtime/src/slider.rs) · [像素回归](../crates/plico-desktop/tests/scroll_control_alignment.rs)

固定 CPU，`scroll_work` 的 `sliders` 场景含 1000 个带刻度的单滑块。两版各四轮，每轮计时 200 帧，滚动至 CPU Scene 编码的 p50 从 255–267 µs 降到 108–116 µs，适配器更新阶段从 172–180 µs 降到 75–83 µs。两版均跳过 Taffy 排版和应用声明。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 复用滚动表单的输入框片段

对照 MyGO `3ae2de0d` 的输入框塑形缓存和局部原点，纯滚动时 Plico 直接校验稳定输入框的缓冲区版本、占位文字、字体缓存版本和局部裁剪，复用现有绘图片段。焦点变化和待处理的内部滚动走常规更新，内部可滚动的编辑器重新投影滚动条位置。小数滚动回归确认 19 个未聚焦输入框走复用路径，同时聚焦输入框的 IME 光标正确跟随滚动。[输入框实现](../crates/plico-runtime/src/input.rs) · [回归](../crates/plico-runtime/tests/adapter_work.rs)

固定 CPU，1000 个带占位文字的输入框，两版各四轮，每轮 200 帧。滚动至 CPU Scene 编码的中位数从 317–321 µs 降到 203–211 µs，适配器更新阶段从 242–244 µs 降到 128–135 µs。两版都展开 1002 个节点，并跳过 Taffy 排版和应用声明。[基准](../crates/plico-desktop/examples/scroll_work.rs)

### 指针移动只检查已有滚动条的节点

参考 MyGO `e577a4d7` 先按滚动轴标记过滤互动候选，Plico 在处理指针移动时直接遍历已有滚动条可见性状态。内容可以放进视口的输入框没有这类状态。编辑器内容缩短后会移除状态，重新溢出时会恢复悬停、拖动和淡出逻辑。[可见性检查](../crates/plico-runtime/src/scrollbar_visibility.rs) · [编辑器回归](../crates/plico-runtime/src/input.rs)

同一个千输入框场景，两版各四轮，每轮计时 200 次走正常入口的指针移动。事件处理 p50 从 17.79–17.93 µs 降到 10.35–10.44 µs，滚动帧的 CPU p50 均约 0.20 ms。`scroll_work` 的 `pointer_p50_us` 列记录这段耗时。[基准](../crates/plico-desktop/examples/scroll_work.rs)

## 分栏滚动复用静止栏的绘制片段

参考 MyGO `a5300f2b` 在相同裁剪下复用绘制内容，Plico 对局部放置的分栏滚动保留静止栏的绘制片段。滚动栏和它的祖先仍直接编码，保留像素拷贝使用的滚动区信息。视口尺寸和缩放变化会使缓存失效，侧栏的样式变化走已有的绘制失效路径。GPU 回归比对 1× 和 1.5× 缩放下的滚动、侧栏改色和窗口宽度变化。[Scene 编码](../crates/plico-renderer/src/scene.rs) · [像素回归](../crates/plico-desktop/tests/split_scroll_scene.rs)

相同的分栏基准中，两版都只放置 241 个节点，每轮采样 200 帧，各四轮。复用静止栏 Scene 后，CPU p50 从 71.5–72.7 µs 降到 43.6–45.1 µs，p95 从 73.3–74.4 µs 降到 44.8–46.2 µs。单个全页滚动区中位数两版均约 155–167 µs。该对照计时截至 CPU Scene 编码。

### 带 GPU 提交的分栏对照

同一类分栏场景接入正式的 wgpu 损伤计算和提交路径。1280×800 视口中，左栏有 120 行，右栏有 880 行并保持静止。前 48 帧的输出逐帧与全量重绘比对，同一适配器上两版的像素哈希一致。之后采样 192 帧，每个 GPU 交替执行 `223d9ae2` 和当前工作树各两轮。下表以毫秒记录两轮各自的中位数，计时起点为应用接收滚轮事件。[历史基准代码](https://github.com/SunDoge/plico/blob/7d578f9cb71d767034ce4bce0a4d1d951567c3fa/crates/plico-desktop/tests/split-scroll-scene/profile.rs)

| Vulkan 适配器 | 应用处理到 Scene 编码 | 应用处理到离屏提交 | 应用处理到 GPU 完成 |
| --- | ---: | ---: | ---: |
| Intel ARL 核显 | 0.364–0.380 → 0.166–0.173 | 0.570–0.583 → 0.329–0.374 | 1.977–2.014 → 1.674–1.866 |
| RTX 5080 | 0.321–0.330 → 0.136–0.140 | 0.418–0.432 → 0.227–0.233 | 0.472–0.483 → 0.278–0.285 |

四组的重绘覆盖中位数均为 37.088%。探针测量到 GPU 完成，窗口合成和屏幕呈现另计。检出 `7d578f9c` 后运行 `cargo test --locked --release -p plico-desktop --test split_scroll_scene profile_split_scroll_scene_end_to_end -- --ignored --nocapture --test-threads=1` 复测。用基线对照时，在独立工作树复制测试和基准文件，并使用独立的 Cargo target 目录。
