# 性能基准与局部结构同步

## 帧成本与验证方法

从一帧需要做的工作出发。定位输入或时钟改变了哪些状态，沿途记录声明、布局、
Scene、GPU 准备和最终呈现的工作量。纯绘制动画应复用声明和布局；局部画面变化
应尽量保留其余绘制命令与 GPU 实例。裁剪、混合和玻璃背板会把变化传给依赖它们
的区域，确定影响范围后再选择局部重绘或整帧重绘。

局部更新的验证应固定画面尺寸、动态覆盖面积与动画轨迹，仅增加静态内容。
如果成本仍随静态节点数增长，检查各阶段是否重新枚举、拷贝或转换了未变化的数据。
声明和布局跳过之后，保留的 Scene 片段还需要把稳定身份传到 GPU 准备与 damage，
才能让每帧的 CPU 工作主要由变化片段和它们的实际依赖决定。

120 Hz 的帧周期为 8.33 ms，240 Hz 为 4.17 ms。分别测量离屏 CPU 提交、
GPU 时间戳和真实窗口的呈现间隔。CPU 与 GPU 可跨帧并行，各阶段的 P95 不能相加。
定位长帧时，从同一帧的耗时、绘制次数、滤镜像素数和分配数找原因，再用同一负载
的反序 A/B 隔离一个改动，检查视觉和交互回归。普通交互、局部动画和叠层滤镜各自
留一组数据，避免用提升单个基准来替代整条呈现路径的收益。

### 单控件绘制动画的规模对照

用 800×480 的离屏场景，保持静态网格覆盖面积和动画轨迹固定。64、1024、4096
个静态节点各取 256 帧，Intel ARL / Vulkan release。各组每帧布局和树同步均为
零，局部绘制更新为一次，实例数为 3，实例与帧数据上传中位数为 704 字节。

| 静态节点 | Scene 生成中位数 | wgpu 准备 Scene 中位数（带追踪） | CPU 到提交中位数 |
| ---: | ---: | ---: | ---: |
| 64 | 10 µs | 13 µs | 98 µs |
| 1024 | 94 µs | 76 µs | 268 µs |
| 4096 | 495 µs | 343 µs | 1294 µs |

同尺寸网格的 MyGO OpenGL 对照各取 480 帧，局部 GPU 重绘命中全部样本。
其 CPU 到提交中位数为 51、253、911 µs。MyGO 的声明与重绘分部更轻，
场景转换仍随节点数增长，从 10 µs 增到 541 µs。两边保留各自的 GPU 提交路径。

在普通绘制动画上实验性开启现有 Scene 片段缓存。4096 节点时，每帧重建三个
片段、复用一个静态片段。Scene 生成中位数由 420 µs 降到 19 µs，未改动的
wgpu 路径仍逐条展开静态片段，准备中位数从 369 µs 升到 1598 µs。这个对照把
瓶颈收敛到了后端消费片段的方式。普通动画继续沿用原先的默认路径。

展开共享片段时，直接借用片段命令并写入最终缓冲区。4096 节点的片段缓存实验按旧、
新、新、旧重跑，wgpu 的准备中位数从 1603–1615 µs 降到 804–827 µs，CPU 到提交
中位数从 2281–2588 µs 降到 1330–1694 µs。默认路径同组测得 1262 µs。消除临时
副本后，静态片段仍会重新经过 wgpu 准备和 damage 计算。

另做了复用已准备根层填充的实验。连续相同的填充不再重复转换为 quad，每帧仍需
逐条核对命令并复制 quad 与边界。1024 节点时，wgpu 准备中位数由 75–77 µs 降到
47–49 µs。4096 节点时复用 4098 条填充，提交中位数仍约 1.23–1.28 ms。
实验已撤回。后续验证应让静态命令和后端 quad 共享同一段保留存储，并以共享身份
核对整段，从而跳过这两项随场景增长的工作。

后续实现让连续的大段根层简单填充在相邻帧引用同一份已准备的 quad 数据。只有
能直接转换为单个 quad 的根层填充进入共享段，遇到作用域或其他指令时继续正常处理。
按旧、新、新、旧交替测量，4096 节点时复用 4098 条已准备填充，wgpu 准备中位数
由 358–376 µs 降至 195–236 µs，CPU 到提交中位数由 1209–1214 µs 降至
1041–1119 µs。实现仍逐条核对原始指令，对共享段的 damage 检查也仍按原逻辑进行。

下一组 A/B 让 damage 跟踪器复用准备阶段已确认的填充段。只有前后命令快照与
跟踪器的历史相符，才跳过这段检查。4096 节点的 damage 中位数由 132–136 µs
降至 25–28 µs，CPU 到提交中位数由 974–1012 µs 降至 908–930 µs。1024 节点
时，damage 中位数由 29–30 µs 降至约 9 µs。各组上传中位数仍为 704 字节。
4096 节点的 Scene 生成仍约 412–428 µs，后端准备约 230–246 µs。
继续降低静态内容的成本，需要让后端直接消费保留的片段，并用稳定身份核对整段。

在同一机器上用两个后端各重复两轮 4096 节点离屏测试。Plico CPU 到提交 P50
为 0.886–0.924 ms，MyGO 为 0.903–0.948 ms，两边 P95 均约 1.08–1.10 ms。
时钟按 240 Hz 采样，测试范围止于提交，实际窗口和合成器的呈现间隔需单独测量。

根层连续四边形现在直接承载绘制顺序和 ink 边界。局部重绘先用每 64 个四边形
的合并边界排除整个块，再检查其余绘制。4096 节点的两组反序 A/B 中，绘制顺序和
ink 表的容量由约 288 KiB 降为 104 字节，另保留每块边界和共享的四边形数据。
wgpu 准备中位数由 202–235 µs 降至 157–182 µs；CPU 到提交中位数分别为
854–928 µs 和 735–918 µs，轮次仍有重叠。局部更新每帧仍生成 3 个实例，
上传中位数为 704 字节。像素回归覆盖背景部分变化、尾部内容移动和半透明重叠。

使用当前实现和 MyGO 反序运行同一离屏场景，CPU 到提交 P95 如下。

| 静态节点 | Plico Vulkan | MyGO OpenGL |
| ---: | ---: | ---: |
| 64 | 0.173–0.174 ms | 0.110–0.120 ms |
| 1024 | 0.297–0.315 ms | 0.349–0.353 ms |
| 4096 | 0.931–1.109 ms | 1.072–1.082 ms |

4096 节点的 Scene 生成中位数仍为 0.39–0.52 ms。当前实现保留的是后端已准备
的根层四边形块。Scene 仍会逐帧展开其余片段，静态指令身份也仍需要逐条核对。

随后在较大的普通绘制动画中启用 Scene 片段缓存。wgpu 根据源片段的命令存储身份和
变换识别已准备的根层填充段，直接借用其展开后存储。变化部分仍按原顺序展开，裁剪、
图层和背板依赖继续走原路径。使用独立的整帧渲染验证局部重绘像素，另覆盖共享片段改写、
变换与片段内部插入。

同一组反序 A/B 中，1024 和 4096 节点均只重建三个片段、复用一个静态子树，
Scene 生成中位数为 4–5 µs。4096 节点时 wgpu 准备中位数由 170–175 µs 降至
约 11 µs，CPU 到提交中位数由 715–761 µs 降至 119–137 µs。布局、树同步和上传量
与上一轮相同。

以当前构建与 MyGO 复测，CPU 到提交 P95 如下。负载的静态网格是一个独立子树，
测量的是离屏提交成本。

| 静态节点 | Plico Vulkan | MyGO OpenGL |
| ---: | ---: | ---: |
| 64 | 0.165–0.170 ms | 0.116–0.122 ms |
| 1024 | 0.177–0.179 ms | 0.342–0.356 ms |
| 4096 | 0.222–0.233 ms | 1.066–1.084 ms |

### 同层叶子、交错动画和裁剪

固定 800×480、4096 个静态节点，增加三种拓扑对照。平铺组把网格与单个
动画控件放在同一层；交错组将网格分成八段，每段后放一个动画控件；裁剪组
在交错组的每段网格外加圆角裁剪。每个变体分别交替运行两轮 Plico 和 MyGO。

之前平铺组每帧虽复用 4096 个叶子片段，仍花 466–469 µs 重新拼接 Scene。
现在同层叶子最多 64 个组成一段，成员变化时只使所在段和祖先失效。平铺组
每帧复用 127 个片段，Scene 编码中位数为 16–19 µs，实例上传仍为 704 字节。
四种拓扑各验证 30 帧，局部重绘与独立整帧重绘逐像素相同。

| 4096 节点场景 | Plico 修改前 CPU 到提交 P95 | Plico 修改后 CPU 到提交 P95 | MyGO CPU 到提交 P95 |
| --- | ---: | ---: | ---: |
| 同层叶子 | 1.117–1.154 ms | 0.239–0.244 ms | 1.038–1.060 ms |
| 静态网格与动画交错 | 1.959–2.009 ms | 1.466–1.476 ms | 1.317–1.436 ms |
| 交错并加圆角裁剪 | 2.165–2.172 ms | 1.561–1.712 ms | 0.869–0.903 ms |
| 独立静态子树 | 0.216–0.230 ms | 0.200–0.215 ms | 1.061–1.067 ms |

带追踪的复测中，交错与裁剪组的 wgpu 准备中位数为 657–709 µs，damage 为
254–257 µs。平铺组分别约为 14 µs 和 7 µs。交错与裁剪组剩余的 CPU 成本主要
来自后端重新处理变化指令之后的静态段。

随后让 wgpu 直接重放已经准备的根层裁剪片段。片段有独立、成对的裁剪作用域，
内部由实色填充组成；其遮罩和绘制数据一起保留，按原有绘制顺序重放。局部重绘
用片段的保守边界筛选，省去对不相交片段的逐项检查。

同一 4096 节点裁剪场景按旧、新、新、旧交替复测。CPU 到提交 P95 从
1.627–1.824 ms 降至 0.283–0.286 ms，MyGO 同机为 0.898–0.914 ms。
Plico 逐帧等待完成的 P95 从 2.150–2.329 ms 降至 0.784–0.822 ms，上传中位数
仍为 3168 字节。新版本带追踪时，wgpu 准备和 damage 的中位数分别约为
15 µs 和 8 µs。四种布局各 30 帧比较通过，另验证了重叠裁剪之间移动半透明对象。
交错组的普通静态填充段仍沿用原来的展开路径，本轮对照中耗时有重叠。

再把同一复用路径用于上一帧已存在的根层实色填充片段。运行时和后端按不可变
命令存储确认片段仍有效，动画之前适合连续重放的填充仍可复用现有前缀。交错组
有 4096 个静态节点和 8 个动画控件。按旧、新、新、旧交替复测，CPU 到提交
P95 从 1.403–1.479 ms 降至 0.275–0.282 ms，同机 MyGO 为 1.700–1.708 ms。
Plico 等待完成的 P95 从 1.902–1.951 ms 降至 0.734–0.767 ms。带追踪时
wgpu 准备和 damage 的中位数约为 15 µs 和 8 µs，上传中位数仍为 3168 字节。
裁剪、平铺与独立子树的复测接近前一轮。四种布局各取 30 帧与独立整帧重绘
比较，像素一致。

参考 MyGO 按批次边界跳过局部重绘的做法，静态四边形前缀与保留片段
混排时也会先按块筛选。准备好的片段与本地绘制按顺序写入同一个选中
列表，片段边界只定位一次。静态前缀、裁剪片段与移动内容混排的回归
继续用全量重绘逐像素比对。

Intel 上以同一 release 二进制交替筛选 4096 个静态前缀四边形和
128 个带圆角裁剪的片段内填充。脏区是片段内的 14×14 物理像素，
每轮筛选 2000 次，均得到 24 个绘制条目。单次筛选的 CPU 中位数
从 54.2 µs 降至 0.66 µs。该计时覆盖筛选与选中列表的构建。

完整 Showcase 的离屏回放共抽查 900 帧，像素哈希一致，两块 GPU
的颜色 pass、绘制与背板工作量逐帧相同。两在途回放的完成回调逾期
在 Intel ARL 120 Hz 为 63–68 → 50–58 / 480，在 RTX 5080
240 Hz 为 153–183 → 159–165 / 960。本组结果暂无跨设备的整帧
节奏收益可确认。

全流遍历同样按绘制顺序推进到下一片段。Intel 上的 release
微基准中，含 8 个保留片段的 8192 条绘制从 34.5–34.6 µs
降至约 15.7 µs。4096 条无片段的平铺绘制两组均约 6.2–6.3 µs。
该计时只覆盖读取准备后的绘制流。完整 Showcase 在 Intel ARL 与
RTX 5080 上另抽查共 900 帧，像素哈希一致。Intel 120 Hz 两轮
CPU 提交 P95 为 3.40–3.49 → 3.54–3.55 ms，RTX 240 Hz 为
4.16–4.33 → 4.18–4.20 ms。回放的完成回调逾期区间重叠，
整帧提速未确认。

## 本轮实现

结构变化不再默认触发全树后端同步。常规 Source 路径使用声明阶段积累的 dirty nodes：
更新变化节点的属性与直接孩子列表，只递归创建尚不存在的子树。共享 visited 集合确保
同一提交里的新增节点不会重复同步，集合容量跨帧复用。

首次挂载和没有 dirty journal 的兼容入口仍执行全树同步。结构提交后仍扫描 retained
节点以清理删除项；布局、flatten、tab order 和呈现树更新也可能遍历全树。
因此这不是整个结构更新过程都变成 O(变化节点数)。

回归测试在 1,000 个静态兄弟节点旁执行：
- 插入含两个节点的子树：同步 3 个节点（父容器及两个新节点）。
- 重排已有孩子：同步 1 个父节点，写一次孩子列表。
- 删除该子树：同步 1 个父节点，移除两个后端节点。
- 显式全树兼容入口仍同步超过 1,000 个节点。

SVG 卸载清理、Tab 顺序、焦点、错误声明后的恢复保留原有行为，复用现有回归测试验证。

## 服务快照

HostService 增加可选的 snapshot_revision() -> Option<u64>，默认 None。
ServiceView 的静态调用路径在版本相同时复用上一份 typed snapshot，不要求 Snapshot: Clone。
服务负责在展示数据变化时改变版本，包括 send 中同步改变的数据；poll 的返回值继续负责
通知宿主是否需要重新声明。版本必须覆盖所有影响 snapshot 的修改。

None 保持每次声明/键盘处理时重新生成快照的行为。快照不进入 UI checkpoint，消息仍在
每次调用后排空；未处理的键盘事件丢弃本次消息。任务示例已提供版本号。

此优化用于直接链接的 ServiceView。桌面动态模块路径已经移除；预览工厂会为每个
recipe 创建独立 App/Engine，批处理只复用 renderer 资源。大数据快照还可以在服务
实现中使用共享存储，但此次没有全局替换数据容器。

## 可重建 CPU / 分配探针

执行：

```sh
cargo run --locked --release -p plico-desktop --example scene_work -- --rows 1000 --samples 200 --allocations
cargo test -p plico-desktop --test structural_sync
cargo test -p services-demo --test native_services
```

探针现在通过 `TreeSource::render_frame` 测量声明、布局与 CPU Scene 编码。
每种场景先预热 20 帧。空闲样本只采样，其他样本请求重新声明。
CSV 输出构建、绘制、布局和分配数据。`--allocations` 统计分配和 realloc 的请求次数与字节数。

下表是 2026-10-20 原 `Source` 实现的历史基线。当时使用 1,000 个固定文字节点和
一个动态容器，后端同步节点计数来自旧管线。

| 场景 | P50 | P95 | P99 | 分配次数/帧 | 请求字节/帧 | 后端同步节点/帧 |
|---|---:|---:|---:|---:|---:|---:|
| 无变化重建 | 171µs | 175µs | 182µs | 0 | 0 | 0 |
| 交替插入/删除一行 | 994µs | 1020µs | 1043µs | 2225 | 3567056 | 1.5 |

时间受机器负载与构建环境影响，不作为 CI 硬阈值。这是修改后的绝对值，未宣称时间上的
前后加速比例。测试约束的是同步访问范围；探针同时断言该路径不克隆 PlacedNode 数组。
原始日志属于本地产物，不参与提交。

下一步值得分析结构更新时的布局输出、flatten 与场景重建分配。
上述插入/删除虽已局部同步，但整体帧成本依然明显高于无变化重建。

## 第二轮：复用 flatten 输出

新增保留容量的 compute_and_walk_with_scroll_into / flatten_with_scroll_into。
Plico 的布局、smooth scroll、滚动钳位、焦点滚动和 popover 重定位使用这些入口，
不再每次从空 Vec 开始构建 PlacedNode 数组。旧的返回 Vec 接口保留兼容。
元素仍会更新并克隆 Paint；没有缓存可能过期的绘制数据。

孩子已经按 (overlay_plane, z_index) 排序时直接遍历，无需临时 Vec 与排序 scratch。
乱序时仍使用稳定排序，保持相同 z 值的声明顺序。单元测试覆盖两条分支、
兄弟重排、孩子删除、Paint 更新和输出缓冲指针/容量不变。

同一探针第二轮修改前后，本机单次 release 运行的结构增删分配：

| 指标 | 修改前 | 修改后 |
|---|---:|---:|
| 分配/realloc 请求次数 / 帧 | 2225 | 2204 |
| 请求字节 / 帧 | 3567056 | 2299896 |

请求字节减少约 35.5%。次数下降较少，说明还有大量小分配，不能用这项改动宣称
已经解决结构更新成本。无变化重建仍为 0 分配。单次时延存在噪声，此处不声称 CPU 加速。

探针增加声明、同步、布局/flatten 和场景编码的平均耗时。布局计时沿用 BackendStats
的范围，还包含滚动/控件几何等后处理，并非纯 Taffy compute。分配计数目前仍为全帧
统计，没有把每阶段的分配请求单独归因。实际 GPU 时间不在测量范围内。

布局完成后的 retained layout cache 也不再先复制全部 NodeId，或在递归访问每个节点时
复制一次 children Vec。全量路径直接遍历 retained storage；局部子树路径使用一个跨帧
复用的迭代栈。这同时去掉深树递归深度风险，并避免结构 patch 为遍历本身制造按节点的
小分配。回归清空一棵实际 Taffy 树的 layout snapshot 后重复缓存两次，验证所有节点恢复
且栈的 backing allocation 保持不变。

## 资源缓存的线性存活扫描

MyGO 的 SVG picture cache 给每个条目记录最后使用帧，并在若干帧未使用后淘汰；它不会
让每个 cache entry 重新搜索整棵 element tree。Plico 原先在结构或主题变化后，对每个
image source 和每个 SVG 颜色变体调用一次 `nodes.values().any(...)`，因此维护成本是
O(资源条目数 × retained 节点数)，而且刚卸载的资源立即变冷。

现在一次遍历 retained nodes，直接命中 image/SVG cache 并刷新条目的使用 generation，
随后线性遍历 cache 淘汰过期条目，不再构造额外 live-key 集合。不再存活的资源仍保留
30 次维护，方便临时页面或主题切换快速返回。有效、无效 SVG 与 checkbox 的主题颜色使用
同一规则。维护只在结构、主题或新解析发生时运行，不给普通 paint-only 帧增加全树扫描。
`BackendStats` 分别报告此次访问的节点数与淘汰条目数。

release 同进程交替探针使用 4001 个 retained 节点和 256 个不存活资源。旧的嵌套查询为
883.78 µs/pass，线性 generation 路径为 4.62 µs/pass。它是刻意放大的 cache-maintenance
微基准，不代表普通应用整帧能减少相同比例；回归还验证 live variant 不会因年龄被删，
刚卸载资源保持 warm，超过 grace 后才释放。复现：

```sh
cargo test --release -p plico-runtime profile_linear_asset_cache_liveness -- --ignored --nocapture
```

wgpu 的不可变图片纹理采用相同原则，但同时服从原有 128 MiB / 256 entries LRU
硬上限。图片短暂不在当前 Scene 时不再立即销毁纹理；仍有 CPU owner 的条目保温
240 个实际编码帧，随后释放。缓存只保存像素 Blob 的 weak handle，不能为了 GPU
保温而延长整份 CPU RGBA 的生命周期；CPU owner 已消失的条目在下一次维护立即释放。
因此页面切换返回可避免重复 `write_texture`，而连续访问不同图片仍受字节和数量预算约束。
GPU 回归覆盖一帧离场后零重复上传、超过 grace 后重传，以及 300 source 压力下的
LRU/binding 记账；它们需要真实 wgpu adapter，默认 ignored。

prepared Scene 的当前图存活集合也保留为 renderer scratch。此前即使根 Scene 完整命中
缓存，清理历史子层时仍会为临时 HashSet 分配；现在集合容量跨帧复用。分配计数探针预热
后连续调用 100 次 `prepare_scene`，缓存命中路径为 0 次分配：

```sh
cargo run --release -p plico-wgpu --example prepared-traversal
```

## 静态图片声明的重复编码

`ImageAsset` 保留懒初始化的十六进制编码，复用资源时不再每帧遍历 PNG/JPEG 字节重新编码。
动态字节使用 `Arc<[u8]>`，已初始化的编码使用 `Arc<str>`，克隆资源不复制这两份负载。
保留原 `encoded() -> String` 接口，增加 `encoded_str() -> &str`；前者仍会复制缓存字符串，
因此这项修改没有把图片声明变成纯 ID 操作。资源应由宿主或应用长期保留，不能在每帧重建。
缓存初始化不影响图片的相等性或哈希值；静态和动态来源均按字节内容比较。

runtime 图片解码缓存改为先借用字符串查询，命中时不再构造新的 `Arc<str>` key。
内容变化仍通过原有声明通道触发更新，不改变热重载协议或渲染器接口。
代价是每个已使用资源额外保留约两倍编码字节数的十六进制缓存。

Lyrune 的 `lyric_work` 探针，1280×850、dev opt-level=1、1200 帧、60 帧预热，
相同模拟时钟与图片，关闭 tracing 录制。本地临时覆盖 Git 依赖，对比修改前后的共享层：

| 单帧 CPU 指标，中位数 | 修改前 | 修改后 |
|---|---:|---:|
| 带封面与背景的构建 | 849.6µs | 117.1µs |
| 其中应用声明 | 777µs | 46µs |
| CPU scene 生成 | 32.9µs | 33.5µs |
| 单张图片 `encoded()` | 472.6µs | 7.5µs |

封面为 265508 字节，模糊背景为 14661 字节；构建 p95 从 877.2µs 降到 139.9µs。
无图片对照组构建中位数为 73.0µs / 75.2µs，未出现同量级改善。
该结果定位的是编码开销，不包含 GPU、音频、窗口调度，也不表示整个进程 CPU 降低 86%。
原始 trace、图片和 JSON 均为本地产物，不参与提交。

富文本颜色动画另有一个独立的失效问题：同一组范围、字重、斜体只改变颜色时，
core 不再标记重新测量，runtime 比较文字 run 的度量属性时也忽略笔刷颜色。
增删范围、字号或字重变化仍重新测量。回归测试同时验证绘制指令确实改变、
矩形不变且 Taffy 不执行布局，避免用“没有更新画面”换取更低开销。

Lyrune 同时将歌词位移从逐行绝对位置改为共同容器的 translate；
测试验证持续位移和强调颜色过渡期间的非结构采样不重新布局。
非歌词页的真实播放由宿主进度快照唤醒，不再额外请求显示器频率的应用帧。
同一 CPU 探针在这组修改后，带图构建中位数为 74.0µs，p95 为 94.2µs；
这些数字仍不包含窗口呈现、GPU 或音频线程。

## 用 Perfetto 分析桌面慢帧

从仓库根目录录制。让窗口持续动画几秒后正常关闭，退出时会写完 trace。

```sh
mkdir -p reports
RUST_LOG=warn PLICO_GPU_TIMER=1 \
  PLICO_TRACE_FILTER='plico::perf::frame=trace,plico::perf::surface=trace' \
  PLICO_TRACE_FILE=reports/loading.json \
  cargo run --locked --release -p gallery --features profiling --bin gallery -- --component loading-indicators
trace_processor query -f scripts/perfetto/frame-budget.sql reports/loading.json
```

[Perfetto Trace Processor](https://perfetto.dev/docs/analysis/trace-processor) 可直接查询该 JSON。
查询按窗口排除首秒预热和跳过呈现的帧，输出帧间隔、帧耗时、GPU 耗时的统计，以及最慢十帧的时间戳与阶段明细。
GPU 计时来自后端报告的最近可用样本，缺失时结果为空。
`frame_ms` 与 HUD 的 Frame 一致，包含构建、场景和呈现的墙钟时间。
`present_ms` 包含编码、提交和显示系统等待，GPU 耗时与这些阶段可重叠。
要深入单帧，直接在 [Perfetto UI](https://ui.perfetto.dev/) 打开文件；需要嵌套的阶段时间线时将过滤器改为 `plico::perf=trace,plico::layout=trace`。
比较两次运行时使用相同过滤器、窗口尺寸和刷新率。

### Liquid Glass Showcase 真实窗口

从仓库根目录启动自动播放的原生窗口，至少运行三个动画周期后正常关闭。
窗口大小使用逻辑像素，缩放与刷新率由桌面决定。离屏模式的
`--fps`、`--seconds` 和 `--scale` 只控制虚拟时钟基准。

```sh
mkdir -p reports
RUST_LOG=warn PLICO_GPU_TIMER=1 \
  PLICO_TRACE_FILTER='plico::perf::frame=trace,plico::perf::surface=trace,plico::perf::showcase=trace' \
  PLICO_TRACE_FILE=reports/showcase-window.json \
  cargo run --locked --release -p gallery --features profiling --example showcase_profile -- \
    --window --width 1120 --height 820
trace_processor query -f scripts/perfetto/frame-budget.sql reports/showcase-window.json
```

查询将同一线程上的 surface 事件和紧随其后的帧完成事件配对。
`acquire_ms` 与 `surface_present_ms` 分别覆盖取交换链纹理和交付呈现的调用。
`surface_present_ms` 进一步拆成窗口通知 `pre_present_notify_ms` 和 wgpu 调用 `queue_present_ms`。
`backdrop_filter_pixels` 累加预过滤各 pass 写入的像素，
`backdrop_effect_pixels` 统计玻璃合成时裁剪矩形覆盖的物理像素。
应用呈现间隔超过 1.5 个刷新周期计为长间隔，只读取对应显示器 Hz 的统计行。
GPU 时间戳异步返回，适合看整段分布。动画阶段统计按本次完成帧的 phase 归组，
跨阶段的间隔也归入结束阶段。

2026-12-02 在 Intel ARL / Vulkan、Wayland、4K 60 Hz、桌面缩放 1.75×
上用上述命令采集两次，排除首秒后有 784、786 个呈现间隔。其中 12、6 个
超过 25 ms，最长连续 1、2 个。长间隔帧的 surface present 调用平均
19.20、20.60 ms，普通帧为 9.20、10.77 ms；两组 acquire 均在 0.05 ms 左右。
两轮合计，reset 阶段 332 帧中有 8 个长间隔，active 阶段 1238 帧中有 10 个。
reset 每帧平均预过滤约 25.3 万像素，active 约 15.3 万。样本表明回落阶段
值得单独复测；surface present 的墙钟时间仍不能区分 GPU 排队和合成器等待。

2026-12-04 在同一 Intel ARL/Vulkan 上使用独立 KWin 虚拟 Wayland 输出
（1920×1080、60 Hz、1×），用 release 构建对比 Showcase 的呈现模式。
两次均排除前 2 秒，FIFO 和 Mailbox 分别采集 780、815 帧。
`queue_present_ms` 的 P95 从 14.57 ms 降到 0.07 ms，`acquire_ms` 的
P95 从 0.04 ms 变为 0.05 ms，应用呈现间隔 P95 分别是 17.60、17.81 ms。
带 Wayland 帧时钟的 Vulkan 窗口在交换链支持时使用 Mailbox，合成器落后时可以合并中间帧。
实测覆盖虚拟输出上的主线程等待，实体显示器和端到端输入延迟待测。

## 文字排版诊断

`PLICO_PERFORMANCE_HUD=1` 和 `PLICO_PERFORMANCE_HUD=inline` 都显示应用构帧期间的文字统计。
内嵌模式在窗口高度达到 260 和 284 逻辑像素时依次显示计数和原因。
数字统计这一帧的段落排版请求，同一段话可能测量多次。复用静态场景时可以为零。
不含 HUD 自己的排版、绘制阶段的图集查询或编辑器自行完成的整形。

- **Native** 表示宿主成功排版的请求数。**Fallback** 表示自动转到 Parley 的请求数。
- **Cache** 按命中次数除以查询次数计算，包含原生段落和 Parley 整形、省略、行数限制缓存。单个请求可能查多个缓存，无查询时显示 n/a。
- **rejected** 表示引擎拒绝，**unsupported** 表示缺少编辑、富文本或等宽数字能力，**multiline** 表示多行省略，**no host** 表示未安装宿主引擎。**explicit** 表示主动使用便携路径或重绘已有的便携布局，不计入自动回退。

启用 profiling 并设置 `PLICO_TRACE_FILE` 后，在 Perfetto 的 `frame.complete` 事件中查看
`text_native`、`text_fallback`、`text_hit_rate`（0 到 1）、`text_native_hits`、`text_native_misses`、
`text_parley_hits`、`text_parley_misses` 以及原因计数。使用 `PLICO_PROFILE=trace` 和
`PLICO_TELEMETRY_FILE` 时，在 `redraw.cpu` 查看计数、在对应的 `build.cpu` 查看
`text_rejected`、`text_unsupported`、`text_multiline`、`text_unavailable` 和 `text_explicit`。
这些字段只含数值，不包含文字内容。

## Damage 覆盖率测量

`PLICO_PERFORMANCE_HUD=1` 打开独立的诊断窗口，采样应用第一个窗口的帧数据。
HUD 每秒最多刷新十次，关闭 HUD 不影响主窗口。主窗口的脏区统计不包含 HUD。
独立 HUD 用不透明底板。`PLICO_PERFORMANCE_HUD=inline` 将 HUD 绘制在应用窗口内，
使用半透明底板，此模式下 HUD 会计入该窗口的脏区。两种模式都绘制最近 96 个呈现间隔的瞬时 FPS，空闲超过 250 ms 后重新采样。
wgpu 先合并并扩张脏矩形，
然后用矩形覆盖的物理像素面积除以窗口目标面积。覆盖达到 50% 时，wgpu 会整帧重绘，
HUD 仍显示回退前的覆盖率。trace 中的 `wgpu scene damage` 同时输出
`damage_coverage`、`damage_rect_count` 和 `full_redraw`。

如果要测纯应用的 GPU 耗时，关闭 HUD 后再采 trace，以排除第二个窗口的 GPU 工作。

旧的 `Adapter::damage()` 与累计 partial 估计已删除：它依赖节点 dirty 队列，
不完整覆盖旧 ink、阴影和 overflow；保留两套同名统计容易造成误解。
布局运行、flatten 次数继续保留为独立成本指标，不再冒充 redraw damage。
HUD 本身会改 scene，测量正式 CPU 收益时关闭 HUD，使用 trace/外部采样。

## Frame budget 测量（CPU 阶段与 GPU 时间）

`plico_renderer::FrameBudgetSample` 记录最近一帧渲染器的工作，窗口宿主经
`FrameStats::apply_budget` 以 EMA 合并到既有诊断；计数类字段保留当帧原值。

与 MyGO 的逐帧阶段日志一致，`FrameStats` 同时保留一组不做 EMA 的相关样本：
`sample_declaration_ms`、`sample_sync_ms`、`sample_backend_ms`、
`sample_build_frame_ms`、`sample_scene_ms`、`sample_present_ms` 与
`sample_renderer`。settle pass、Taffy layout run、flatten visit、Scene command 数和
完整 Scene 复用标记也是当帧原值。retained 帧会把 declaration/sync/backend 工作明确
归零；没有成功提交 renderer 的帧会清空 `sample_renderer`，不会把上一帧误配到当前帧。
`frame.complete` 将这些字段写入同一 tracing 事件，HUD 的首行显示当前 Declare、Backend
和 Scene 样本；原有平滑字段继续用于趋势显示。

`sample_renderer` 还包含 MyGO 式 effect 成本证据：颜色 pass 数、isolated-layer 与普通
effect 纹理字节、backdrop copy/物理 texture/共享 reader/mip pass/纹理字节，以及
backdrop scissor 实际放行的物理像素数。后续缩小 effect 边界或改变离屏层复用策略时，
应比较这些原始计数和最终像素，不能只比较总 GPU 时间。

| 字段 | 含义 |
|---|---|
| `prepare_ms` | 生成有序 instance 流（scene flatten、文字/glyph 准备、damage 过滤） |
| `upload_ms` / `upload_bytes` | instance 与 frame uniform 的 `write_buffer` 时间和字节数 |
| `encode_ms` | 录制 render pass、批处理与 blit 的 CPU 时间 |
| `submit_ms` | 提交本帧全部有序 command buffers 的单次 `queue.submit` |
| `submissions` | 本帧实际调用 `queue.submit` 的次数；正常路径为 1 |
| `wait_ms` | 仅在离屏读回时阻塞等待 GPU 的时间；窗口路径为 0 |
| `instances` / `draw_calls` | 根场景与子层准备的 instance 数、含 damage scissor 重放的 draw call 数 |
| `gpu_ms` | 根帧首尾时间戳之间的 GPU 时间 |

`gpu_ms` 需要 `wgpu::Features::TIMESTAMP_QUERY`，默认不请求；设置
`PLICO_GPU_TIMER=1`（或使用 profiling renderer）后启用。它用空 compute pass
在根 encoder 首尾写入时间戳，提交后再异步映射读回，4 个 slot 轮转，
不会让窗口帧等待 GPU。子层 command buffer 与根帧作为一个有序批次提交，其 GPU
工作计入该区间；结束时间戳之前编码的呈现 blit 或读回拷贝也计入。离屏
capture 在读回后同步取得该帧数值。

`PLICO_PERFORMANCE_HUD=1` 的卡片新增 Prepare / Upload / Encode、GPU、
Draws / Instances 与上传字节行（`n/a` 表示该后端不上报 GPU 时间）。
HUD 自身的绘制会进入 scene，正式测量时关闭 HUD 或使用 trace。

离屏场景可打印同一份预算：

```sh
PLICO_GPU_TIMER=1 target/release/gallery \
  --scenario apps/gallery/scenarios/controls.json \
  --capture reports/controls.png --frames 8 --frame-budget
```

`--frames` 重复渲染，使 pipeline 和缓存预热。`--frame-budget` 打印最后一帧的数据。该数字只覆盖
渲染器阶段，不含应用声明与 scene 构建（这两项在窗口 path 由 build/scene
统计）；capture 中的 settle pass 也不属于单帧成本。结论应使用同一机器、
同一 backend 的对照，而不是跨设备比较绝对值。本机样例（默认 low-power
adapter，Intel ARL iGPU / Vulkan，1120×820，controls/effects 场景，8 帧预热）
渲染器 CPU 各阶段合计约
1–4 ms，其中 `queue.submit` 通常最大（约 0.9–2.1 ms）；GPU 约 2–7 ms。
玻璃/backdrop 场景的 submit 与 GPU 时间均最高。

## 可选的局部绘制能力

`plico_renderer::DamageRegion` 使用物理像素描述 Full / Empty / Rect，
不依赖 Taffy。后端可以随时提升为 Full，也可以忽略该提示。
LVGL 可继续使用自身布局与失效系统；Bevy 后端可使用自身渲染调度。
布局、damage 生产、保留表面绘制、swapchain 历史和平台增量提交分别接入，
不要求每个后端实现整条管线。

`SkiaSurface::draw_scene_damaged()` 是保留表面的显式实验入口：
矩形向外对齐像素，在外层 clip 内清除并重放完整 scene，保留顺序、重叠和
透明混合语义。目前仍遍历全部命令，不宣称减少 CPU scene 构建成本。
首帧、此前失败、背景改变时回退全量；非有限矩形回退全量。
调用者负责包含旧位置、新位置和全部效果的 ink bounds。
像素测试比较移动、重叠透明层的局部绘制与全量绘制，并验证区域外像素不变。

### 自动 damage 与 Skia 窗口

`SceneDamageTracker` 直接比较完整绘制指令流，和 Taffy/节点身份无关。
它同时合并新、旧和已删除指令的 ink bounds，处理 clip/layer 范围变化；
静态指令及 clip 不变时复用 ink bounds。tracked 绘制跳过脏区外的 leaf 命令，
并可跳过完全不相交的 clip/layer scope；clip/pop 顺序保持完整。仍然线性比较
命令，不宣称 O(Δ) 构建。未知 ink 使用 enclosing clip，
无 clip 则回退 full。过滤器、自定义 shader、特殊混合模式回退 full。
Skia 使用实际字体的 glyph bounds；阴影和 SVG 暂用上述保守回退。
damage 计算不依赖 Adapter 的节点 dirty 队列。

`draw_scene_tracked()` 已接入 Skia 窗口。每张 swapchain image 单独保存最后
成功绘制的 scene 与 bounds，按本次 acquire 的 image 比较，而不是按上一
显示帧比较。resize/recreate 丢弃旧目标，绘制/提交失败后重建；首次绘制与
背景变化全量绘制。Vulkan 队列同步仍走原来的路径。
这解决的是保留 surface 的局部绘制；系统 incremental-present 提示另行按需开启。

- `PLICO_SKIA_DAMAGE=1`：显式开启实验自动 damage；默认关闭。`0` 供全量对照。
- `PLICO_SKIA_PRESENT_SKIP=0`：关闭默认的完全相同 Scene 呈现跳过，用于恢复每次
  acquire/submit/present 的对照；`1`/`true` 可显式开启。局部 damage 与此开关独立。
- `PLICO_SKIA_DAMAGE_VALIDATE=1`：昂贵的窗口诊断，在同一张 GPU image 上
  比较局部绘制与全量绘制像素；不一致报错，默认关闭。
- `plico::perf` trace 的 `damage_coverage` 是实际应用到目标 image 的区域比例，
  可能比相邻显示帧的 damage 大；这是已应用区域，不是节点 dirty 的推测。

回归覆盖多目标乱序获取、移动、删除、透明层、文字小数位移/变色、stroke、
背景切换、失败恢复，以及 dense→sparse 的恢复。
本地运行 `cargo run -p plico-skia --features window --example damage_window`：
180 帧，含两次 resize；每帧都与同一 acquired image 的全量 GPU 重绘比较。
它是手动探针，不增加 CI 的窗口测试或 GPU 账单。

### 稀疏与密集更新的对照

`cargo run -p plico-skia --features raster --example damage_compare`：
1280×720、2000 条 fill 指令、40 帧预热后采样 120 帧，交替测试顺序。
scene 构建不计时，计时内不读像素；最终像素必须一致。
本机 dev（优化级别按 workspace）一次结果：

| 场景 | 全量 p50 | tracked p50 | 平均实际覆盖率 |
| --- | ---: | ---: | ---: |
| 每帧改变一个局部 | 696.8µs | 309.3µs | 0.19% |
| 每帧改变全部图元 | 691.7µs | 696.0µs | 100% |

密集更新比较本身有成本；未加回退时测得约 715µs→882µs。
当前在矩形覆盖超过 80% 时提升 full，随后 8 次绘制跳过比较，再探测一次；
这是可调整的启发式，不影响像素正确性。探测时若还没有有效历史，要先全量
建立历史，之后再判断覆盖率。测试保证切回稀疏后会重新进入局部绘制。
这些数字只说明 CPU raster 的这一组负载，不代表 GPU/窗口或真实应用收益。
Vello 的子区域能力与平台 incremental present 继续作为独立阶段验证。

### 跳过脏区外 CPU 绘制命令

加入 command/scope culling 后，同一 2000-fill 稀疏 raster 探针一次结果为
696.8µs→84.5µs p50（此前只有 outer clip 时 tracked 约 309µs）。
密集更新为 702.7µs→707.3µs；仍使用上述全量回退。
新增嵌套 clip/layer、剪裁阴影的像素回归，与全量重绘一致。

`cargo run --release -p plico-desktop --no-default-features --features skia
--example local-animation` 展示三条进度条和三个 spinner。
正常 UI 使用注入时钟；探针的 FrameSource 通过 deadline 固定约 60Hz，
防止 Xvfb 的 FIFO 不限速影响 A/B。18 秒后退出并打印实际声明帧数；
先确认实际 FPS，再解释 CPU，不能把隐藏/未更新的窗口当成优化结果。

本机 Xvfb + NVIDIA Vulkan 的一次 8 秒采样（预热 3 秒）：

| 模式 | 单核归一化进程 CPU | 18 秒声明帧数 |
| --- | ---: | ---: |
| 全量 | 10.0% | 1059 |
| 自动 damage + culling | 9.625% | 1060 |

通过 `/proc/PID/stat` 的 utime+stime 差与 `getconf CLK_TCK` 计量，包含进程线程。
这是小动画场景：没有证明单核低于 1%；也没有证明 Lyrune 达到该目标。
本机 24 逻辑核，按所有逻辑核归一化约 0.4%，应与单核百分比明确区分。
Xvfb 报告缺少 DRI3，呈现路径和真实桌面不同；真实窗口的收益仍需在持续
显示、帧率稳定的条件下测量。测量脚本和日志是本地产物，不增加 CI 窗口测试。

### Vulkan incremental present（可选）

`PLICO_SKIA_INCREMENTAL_PRESENT=1` 开启系统区域提示，默认关闭，避免未测量
收益就增加逐帧比较。创建窗口设备时查询并启用 `VK_KHR_incremental_present`；
不支持时仍按原路径提交。当前 surface transform 非 identity 时也不发送提示，
避免把 image 坐标误当成旋转后的 surface 坐标。

每张 image 的修复区域与系统提示使用两份历史。系统提示单独比较上次呈现的
scene：A→B→A 时，buffer A 本身可能无需绘制，但屏幕仍有 B→A 的变化。
背景变化、resize/recreate、绘制失败、无有效历史，以及目标需全量绘制时，
提示回退 full。Full/Empty 都省略可选 pNext；Vulkan 的零个 rectangle 表示
full 而非 empty。实际提交只附带非空、向外取整并裁到 surface 内的矩形。
所有像素仍保持完整有效，系统忽略提示也能正确显示。

约束参考 [VkPresentRegionKHR](https://docs.vulkan.org/refpages/latest/refpages/source/VkPresentRegionKHR.html)
和 [VkPresentRegionsKHR](https://docs.vulkan.org/refpages/latest/refpages/source/VkPresentRegionsKHR.html)。
窗口在 queue-present 前调用 Winit `pre_present_notify()`，供 Wayland 帧回调调度。

本机 NVIDIA/Xvfb 探针：扩展可用，180 帧中 168 次局部绘制、164 次局部提交
提示，所有 framebuffer 像素与全量重绘一致。这验证提交路径和区域计算，
不证明 compositor 采用提示或节省了多少 CPU/GPU。没有安装 Khronos validation
layer，不能把该测试当作 Vulkan validation layer 检查。
`PLICO_SKIA_INCREMENTAL_PRESENT=0` 可在同一探针中验证无提示回退路径。
trace 的 `present_damage_coverage` 是相邻呈现 scene 的估计覆盖率，与目标
buffer 的 `damage_coverage` 不同；Empty 在平台接口仍退回普通提交。

### Vello 接入难度评估（不改窗口）

本机 `vello_gpu 0.3.0` 已公开 `ClearSettings::Rects`，其 root clear pass 使用
Load 保留其他像素。需要同时给 scene 加外层 clip；仅局部 clear 后重放完整
scene 会在脏区外重复透明合成，不能直接替换现在的全量 clear。

手动 GPU 探针：

```sh
cargo test -p plico-shell --lib vello_preserved_target_partial_redraw_probe -- --ignored --nocapture --test-threads=1
```

在稳定的离屏纹理上跑 60 帧，覆盖矩形移动、移除、透明 layer、背景变透明、
以及目标尺寸重建；局部清除 + clip 的像素逐帧与全量重绘一致。
此测试默认 ignored，不增加 CI GPU 运行；正常 ImageRenderer 和窗口代码未变。
它验证 Vello API 的可行性，不证明字体、SVG、滤镜和自定义 shader 的完整性，
也没有给出性能收益。

窗口路线可复用 `wgpu_context 0.10` 的 intermediate texture：
`target_texture_view()` 在配置中间纹理时返回稳定 view，
`maybe_blit_and_present()` 会把它复制到本次获取的 surface texture；resize
会重建该纹理。Plico 目前主要在 alpha 转换需要时才启用中间纹理，不能直接
假定普通窗口的 surface texture 在下一帧仍保留内容。

因此基础接口改动不大，完整窗口接入为中等工作量：始终使用保留目标、首帧/
resize/错误回退、复用共享 damage 协议，补 Vello glyph ink 的保守范围，再
验证 layer/filter、透明窗口、不同 DPI 和设备丢失。全屏 blit 仍有带宽成本；
必须用真实负载测量，不能只看局部绘制面积。

另一个独立观察：当前 Vello 窗口配置为 `PresentMode::AutoNoVsync`；后续比较
动画 CPU 时应核实实际 FPS，并对照同步模式，避免将不同帧率误判为 renderer
差距。本轮没有修改它，也没有启用 Vello 自动 damage。


### 实验默认值与已知差异

Skia 窗口默认跳过完全相同的已显示 Scene；设置 `PLICO_SKIA_PRESENT_SKIP=0`
可强制每次呈现。局部绘制仍默认全量，设置 `PLICO_SKIA_DAMAGE=1` 才启用自动 damage；
`draw_scene_tracked()` 仍是显式实验 API。Vello 的 capability probe 继续保留，
没有删除或接管其正常窗口路径。

2026-10-30 将外层裁剪从等价的整数浮点 `clipRect(..., false)` 改为显式设备
`clipIRect` 后，最小严格回归仍有 2 个差异像素；固定外扩 glyph bounds 也没有消除
差异。这说明整数 clip 和 guard pixel 本身不是 AA 修复。随后 tracker 对任何与
damage 部分相交的 `Paragraph`、`GlyphRun`、`Stroke` 迭代扩张到完整命令 bounds，
避免 outer clip 从这些命令的 AA 光栅化中间穿过；普通 Fill 不因相交而扩张。

`PLICO_DAMAGE_STRICT=1 cargo run --release -p backend-settings --features skia
--example damage_probe` 使用 Immediate 设置页、语义点击和虚拟时钟跑 240 帧，
覆盖侧栏、导航、主题、文字修改及静止。最终严格结果为 0 个差异像素，同时文字
阶段仍有 1 帧 Partial、主题阶段有 6 帧 Partial，并非全部回退 Full。`settings_compare
--tracked-raster` 的 typing/save/notifications/theme/advanced/route/reverse/
details_motion 矩阵也全部为 0 个最终差异像素。

正确性收益有明显成本。同机 release、200 次测量（20 次预热）的 Immediate typing
平均 damage 覆盖为 27.05%，tracked raster 为 596.02µs，全量对照为 1536.88µs；
save 分别为 0.399%、19.35µs、1535.73µs。`preferences_scale` 在 1/32/128 panels、
稀疏/10%/100% typing 和 save 下也全部为 0 个最终差异像素；32 panels 单目标 typing
的覆盖为 34.75%，tracked raster 为 11.48ms，全量 Immediate 对照为 26.49ms。
这些是一次本机 CPU 测量，不是 GPU、功耗或所有场景的普遍加速结论。

当前扩张不递归嵌套 Fragment 内部，显式 `draw_scene_damaged` 也绕过 tracker；
独立透明图层的最小 dirty-clip 复现仍保留为 ignored 诊断测试。因此该策略只改善
tracked 顶层命令的已测场景，不能把 partial damage 变成无差别默认路径。


### 分阶段验收状态

- Phase 0：实际目标覆盖率已接 HUD/trace，设置页探针记录真实交互覆盖率；
  动画探针及 Lyrune 对照记录 CPU，明确区分窗口与离屏测量。
- Phase 1：共享 DamageRegion、独立 command tracker、Skia raster 保留绘制和
  命令剔除已接入；常规回归严格比较，真实设置页另有明确 AA 容差诊断。
- Phase 2：Skia swapchain 每张 image 保存独立历史，首次/resize/错误恢复回退；
  180 帧窗口 oracle 含两次 resize，逐帧和全量 GPU 绘制一致。
- Phase 3：Vello 保留目标子区 clear + clip 的离屏验证已完成；按当前范围，
  不启用其窗口局部绘制，后续按需要独立接入。
- Phase 4：Vulkan 增量提交提示已接入，支持探测及无扩展/关闭时回退；
  同一窗口 oracle 在开启/关闭提示时分别通过（164 次/0 次提示）。

上述能力全部可选，普通窗口默认全量绘制。已知透明图层 AA 差异不阻塞该实验
入口；严格诊断仍可复现它。原生 Lyrune 的进一步 CPU 收益尚未得到证明，
不以离屏收益替代原生窗口结论。下一轮应由真实负载决定是否扩展 Vello 窗口
或优化 damage 比较成本，而不是继续为微小舍入差异改变渲染架构。


### Skia 字体集合内存

`new_from_bytes` 会复制输入的完整字体文件；对 TTC 的每个 face 分别调用会
重复保留整个集合。damage 的 glyph ink 查询也会创建 Typeface，放大该成本。
修复前真实 Lyrune 进程中可识别 TTC 头的匿名映射约 547 MiB，同一字体头
出现多块副本；这不是 glyph atlas 大小的测量。

Skia 资源池现在按 Blob ID 保存一份 owned `SkData`，不同 TTC index 使用
`new_from_data` 共享它；源 Blob 已失效时清理条目，Empty 绘制也执行清理。
不通过无生命周期保证的裸字节借用实现零拷贝。常规测试验证跨字号复用与
失效清理，手动 TTC 测试验证集合内多个 face 只有一份资源池数据：

```sh
PLICO_TEST_TTC=/path/to/font.ttc cargo test -p plico-skia --features raster --lib collection_faces_share_one_font_data_allocation -- --ignored
```

`plico::perf` 的 Skia target trace 另外记录 `gpu_cache_bytes`、
`gpu_cache_purgeable_bytes`、`gpu_cache_limit_bytes`。这些是 Ganesh 缓存记账，
不包含字体文件副本、驱动分配或进程全部 RSS，不应混作进程内存。

修复后本机 Xvfb/NVIDIA 上的两个独立 Lyrune 主界面进程，5/15/30/45 秒采样：
全量 RSS 约 378 MiB、匿名约 163 MiB；damage RSS 约 336 MiB、匿名约 158 MiB，
15–45 秒未继续增长。这是启动主界面测试，不是长时间歌词播放验收；
实际播放中的旧进程需重启后再对照，不能拿不同页面/播放时长直接计算节省比例。


### Fontique 来源缓存淘汰后的重复加载

仅共享 Skia TTC 数据还不够：Parley 每次创建 layout 会推进 SourceCache 的
淘汰代数；默认非共享缓存丢弃条目后，再次访问同一字体会创建新的 Blob ID。
旧布局/glyph scene 仍可能持有之前的 Blob，Skia 因而也无法按 ID 复用资源。
`TextContext::new()` 现在调用 `font_cx.source_cache.make_shared()`；它的次级
weak 缓存可找到仍被布局持有的 Blob，不要求让来源缓存永久强持有所有字体。
这是 Plico 保留布局与来源缓存配置的配合问题，不意味着禁用 Parley 的淘汰。

回归先在旧配置下复现字体 ID 改变，修复后通过；另连续排版 600 个不同文本，
验证自然缓存老化后 ID 仍保持不变。114 项 renderer 单元测试通过。

Lyrune 的 `lyric_damage` 手动探针增加 RSS、累计字体 Blob ID 与 Ganesh 缓存
采样；`--font-cache-stress` 每 600 帧主动淘汰来源条目，
`--unshared-font-cache` 只用于恢复旧配置做对照。相同 10,000 帧、1.75 倍缩放、
Intel Vulkan、真实封面及歌词逐字高亮/滚动的一次离屏结果：

| 配置 | 累计字体 Blob ID | RSS 峰值 | 最终 RSS |
| --- | ---: | ---: | ---: |
| 旧非共享来源缓存 | 34 | 1053 MiB | 1017 MiB |
| 共享来源缓存 | 2 | 225 MiB | 225 MiB |

这是主动加速缓存淘汰的压力实验，不是用户原生窗口内存的直接测量。
未强制淘汰的 10,000 帧对照同样维持 2 个字体 ID，RSS 约 225 MiB。
原生窗口仍须重启并在实际播放中观察，不能将旧进程的保留副本视为新版结果。

## Tree 帧与 Scene 展开 profiling

```sh
cargo run --release -p gallery --features profiling --example flatten_profile
cargo run --locked --release -p plico-desktop --example wheel_work
```

`flatten_profile` 使用虚拟时钟驱动静态、重新声明、颜色、透明度、位移、尺寸、
非虚拟滚动、虚拟滚动和结构更新，并包含真实 Gallery 页面。合成场景预热 40 帧，
Gallery 预热 60 帧，默认各采样 120 帧。可以用 `--samples` 和 `--rows` 缩小范围。
`frame.declare` 和 `frame.layout` span 计入各自阶段的实际耗时，两者属于
`build_mean_us` 的一部分。Scene 克隆和显式展开在帧计时之外单独测量。
帧总时间覆盖 Tree 构建与 CPU 绘制，输入分发、GPU 和窗口呈现另计。

`wheel_work` 分开测普通滚轮分发、普通滚轮加帧、固定行高虚拟列表和可变行高虚拟列表。
两种虚拟列表都断言 100 万行时只声明当前窗口和缓冲范围，记录峰值行回调和保留节点数。
旧的 `scroll_cost` 可在提交 `3a576c82` 复测。

旧版 immediate 后端的历史 release 样本（微秒）：

| 场景 | 实际 placed 节点 | 帧构建 p50 | flatten p50 | flatten 累计占比 |
| --- | ---: | ---: | ---: | ---: |
| gallery Workspace idle | 92 | 0.17 | 0 | 0% |
| gallery Layout 连续 resize | 96 | 105.8 | 7.4 | 7.0% |
| gallery Motion 周期展开 | 78 | 33.2 | 0（多数帧不执行） | 3.8% |
| 200 行非虚拟滚动 | 402 | 172.4 | 30.1 | 17.5% |
| 2,000 行非虚拟滚动 | 4,002 | 1968.4 | 423.2 | 21.9% |
| 10,000 行非虚拟滚动 | 20,002 | 20299.2 | 5163.7 | 25.3% |
| 10,000 行虚拟滚动 | 55 | 54.7 | 4.9 | 8.8% |

无变化的重新声明、单点颜色、opacity 和 translate 场景的 flatten 调用均为 0。
对照不是说所有动画都不需要布局：尺寸与结构变化仍调用 Taffy 和 flatten。
虚拟列表窗口切换也会重建可见部分，但实际节点数保持在几十个。

另在计时循环外，对同一 placed 快照测量 `clear + extend_from_slice`：
402/4,002/20,002 个节点的热缓冲克隆 p50 约 20/222/1125µs。
这是复制代价的独立下界对照，不可用两组中位数之差断言“纯遍历”时间。
曾评估的增量 flatten 草稿仍检查节点并克隆整个复用块，不能据此宣称 O(1) 跳过；
该草稿已删除，当前只保留全量 flatten 路径及调用方缓冲区复用。

Lyrune 的 `lyric_damage` 也增加 `lyric.build` 根 span，并复用 tracing 初始化。
可在该仓库使用以下命令（封面自备，报告仍留在忽略目录）：

```sh
RUST_LOG=warn PLICO_TRACE_FILTER='plico::layout=trace,plico::perf=trace' PLICO_TRACE_FILE=reports/plico/flatten-trace.json cargo run --release -p lyrune-plico --features skia,profiling --example lyric_damage -- --cover cover.jpg --mode damage --frames 600 --scale 1.75 --device Intel
```

SkParagraph、真实封面、歌词滚动/逐字高亮，两次运行排除 60 帧预热后：
600 帧仅 25 帧调用 flatten；执行帧 p50 13.2–16.9µs，累计占 CPU 帧构建
0.45–0.49%，帧构建 p50 128–132µs。这里不包括 GPU 提交；没有证明原生窗口
总 CPU 的同等占比。即使完全移除这部分，也只消除该构建负载不到 0.5%。

更有价值的下一项是收窄选区刷新：合成 4,002 节点单点颜色更新，flatten 为零，
`backend.selection` 平均仍约 449µs；20,002 节点时约 3970µs。
这说明不能把宽泛后端更新时间归因于 flatten。当前建议先使用虚拟列表、
按依赖限制选区/其他后端扫描，再按实测决定是否需要保留块式 flatten。
阶段 profiling 保留用于后续测量，不引入子树复用缓存。

## Lyrune 歌词页面：Skia 阶段测量

SkParagraph + GPU distance-field，实际歌词 UI、逐字高亮、平滑滚动和 JPEG 封面，
1280×850 logical、1.75× device scale、Intel ARL GPU。虚拟播放时钟以 60Hz
推进，预热 60 帧。歌词为 demo fixture；没有账号网络、音频、窗口合成器或
swapchain，不能把结果当作完整播放器 CPU 或输入延迟。

关闭 trace，600 帧按 full → damage → damage → full 顺序分别测量：

| 模式 | CPU（全部 24 个逻辑核） | 构建 p50 | 绘制与提交 p50 |
| --- | ---: | ---: | ---: |
| 全量，两次 | 0.658–0.662% | 299–303µs | 2338–2350µs |
| damage，两次 | 0.450–0.471% | 343–359µs | 1580–1611µs |

CPU 是进程 user+system 时间 / 墙钟时间 / 24，相对降低约 29–32%。
CPU 包含驱动线程，提交 wall-time 不能当成 GPU 执行时间。顺序运行仍会受
频率与其他进程影响。damage 比较有成本，但构建中位数之差不能解释为 damage
阶段耗时。各组结束 RSS 约 150–152MiB，不证明长时间播放不存在泄漏。

另以 1200 帧记录 Chrome trace，damage 平均覆盖 28.2%，1179 帧局部更新。
trace 有额外开销，以下仅用于阶段定位，不与无 trace 绝对数混用：

| 阶段 | 每帧平均 wall-time | 说明 |
| --- | ---: | --- |
| Skia flush + submit | 988µs | 不含显式 GPU 同步读回 |
| Skia replay（扣除递归 replay 与段落 miss） | 833µs | 指令回放及 Skia CPU 工作 |
| 完整 UI/后端构建 | 506µs | 包含声明、布局、选区等 |
| 两个封面控件声明 | 164µs | 在声明内部，不能再次累加 |
| 段落缓存 miss | 56µs | 共 1362 次，发生在构建或回放内 |
| 选区刷新 | 38µs | 每帧执行 |
| damage 比较 | 33µs | 每帧执行 |
| flatten | 2.1µs | 共 56 次，并非每帧运行 |

嵌套 span 的 inclusive totals 不能直接求和。图片声明源码仍调用
`Cow::Owned(asset.encoded())`：虽不再重复 hex 编码，却复制整个缓存字符串。
这是优先验证的可消除成本。段落 request 包含颜色，逐字高亮可能产生新 request；
不能由 miss 数断言每个字符都重新排版，或颜色是全部 miss 的来源。

建议顺序：先去掉图片声明的重复复制并复测；再拆分 replay/flush 内部的
图片、文字和图层成本；随后验证颜色变化能否复用整形、选区刷新能否跳过。
当前数据不支持优先投入增量 flatten 或常驻响应式图。

`plico-skia/profiling` 增加 `plico::skia` spans：`skia.damage`、`skia.replay`、
`skia.paragraph_miss`、`skia.flush_submit`。shell profiling 仅在 Skia 已启用时
传播该 feature。原生窗口另有 `skia.wait_fence`、`skia.acquire`、
`skia.queue_present`；等待不等于 CPU 忙碌。不启用 profiling 时不编译这些 span。

在 Lyrune checkout 中复现：

```sh
cargo build --release -p lyrune-plico --features skia,profiling --example lyric_damage
RUST_LOG=warn PLICO_TRACE_FILTER='plico::layout=trace,plico::perf=trace,plico::skia=trace' PLICO_TRACE_FILE=reports/plico/lyrics-trace.json target/release/examples/lyric_damage --cover cover.jpg --mode damage --frames 1200 --scale 1.75 --device Intel --paced
```

省略 `PLICO_TRACE_FILE` 测无 trace 基线，`--mode full` 对照全量绘制。
`--no-highlights`、`--no-scroll`、`--paused` 分别隔离逐字高亮、平滑滚动和播放。
paused 仍强制调用帧入口，不能据此推断窗口空闲时的唤醒频率。
`--verify` 用于正确性检查，性能采样不要开启。本机 Xvfb 缺 DRI3，窗口试跑
不作为实际桌面 present 性能证据。报告保留在忽略目录，不参与提交。

同设备、同 scale，关闭 trace 的 600 帧功能对照（各一次，非统计显著性结论）：

| 场景，damage 模式 | 全机 CPU | 构建 p50 | 绘制提交 p50 | 平均 damage 覆盖 |
| --- | ---: | ---: | ---: | ---: |
| 关闭逐字高亮，保留平滑滚动 | 0.329% | 306µs | 983µs | 4.5% |
| 关闭平滑滚动，保留逐字高亮 | 0.546% | 461µs | 1654µs | 24.1% |
| 暂停，仍强制 60Hz 调用 | 0.0083% | 3.4µs | 27.5µs | 0%，600 帧 Empty |

关闭高亮同时改变文本样式更新和重绘范围，不能把全部收益归因于整形。
关闭平滑滚动改为跳转，不是从原场景简单减去一个动画；本轮反而更贵，
需单独追踪布局/跳转后才能解释。暂停结果说明保留缓存有效，不说明真实窗口
仍需要 60Hz 唤醒。后续优先拆分逐字高亮的段落缓存与 damage 范围成本。

### 图片声明的首轮优化

图片 builder 改为借用 `ImageAsset::encoded_str()`；节点内容变化时仍由 Engine
复制并持有字节，因此 asset 不需要存活到下一帧。builder 的 asset 借用只持续到
声明结束，对外 `Image` 仍是两个生命周期参数，不新增 Arc 或堆上包装。
编码、传输、内容比较和后端解码格式不变。

分配回归用 256KiB asset，预热后重复声明五帧：旧实现分配 2,621,440 字节；
新实现通过总分配小于 64KiB 的断言。测试已验证旧实现失败、新实现通过，
并沿用图片换内容/节点身份测试验证语义。

同一歌词时间段（帧 60–659）的 trace 对照：两个图片声明合计从平均
173µs/帧降至 101µs/帧；总构建均值 529→429µs。它们不是交替硬件采样，
不能把所有差异都归因于该修改。两次无 trace 的整进程 CPU 为 0.450/0.537%，
尚不能宣称 CPU 稳定降低；图片字符串的大块重复分配已经由独立回归消除。
逐字高亮与 Skia 回放/提交的进一步优化尚未实现，不混入本轮收益。

## 缓存与工作量 tracing

启用应用的 `profiling` feature 并设置 `PLICO_TRACE_FILE` 后，默认 Chrome/
Perfetto 过滤器包含 `plico::perf`、`plico::layout`、
`plico::skia`、`plico::cache`。仍不接收 winit、zbus 等依赖的 TRACE 噪声。
`RUST_LOG` 单独控制终端输出，`PLICO_TRACE_FILTER` 可覆盖文件过滤器。
例如在 Lyrune checkout 中记录真实窗口（正常关闭窗口以完整 flush 文件）：

```sh
mkdir -p reports/plico
RUST_LOG=warn PLICO_TRACE_FILE=reports/plico/player-trace.json cargo run --release -p lyrune-plico --features skia,profiling -- --renderer skia
```

这些新增计数与事件只在 profiling 构建中存在；没有设置 trace 文件时不会自动
写出报告。profile 构建仍有整数计数等成本，不能当作完全零开销的正式基线。
不记录文字、图片内容或完整请求，不为每次缓存命中单独写事件。

### 缓存快照

`plico::cache / cache.snapshot` 的 `(cache, cache_id)` 标识一个缓存生命周期。
Skia targets 共享同一套资源时使用相同 ID；多个窗口/上下文不要混算。
计数是累计值，清理时不归零；区间命中率使用
`Δhits_total / (Δhits_total + Δmisses_total)`，分母为零表示没有查询。
miss 表示未命中的查询尝试，出错的资源创建不保证最终增加 entries。

| cache | 记录的信息 |
| --- | --- |
| `skia.paragraph` | entries、capacity、命中/miss/LRU 淘汰/显式清理次数、请求载荷估算字节 |
| `skia.image` | entries、命中/miss/源失效清理次数、RGBA/BGRA 像素字节估算 |
| `skia.glyph_font_face` | GlyphRun 路径的字体 face/blob 数量、blob 字节、命中/miss/源失效清理 |
| `skia.svg` | entries、缓存命令数量、命中/miss/源失效清理 |
| `parley.shape` | entries、capacity、命中/miss/LRU 淘汰/清理次数，以及 intrinsic/ellipsis/clamp 缓存条目数 |
| `parley.glyph_scene` | entries、capacity、命中/miss/LRU 淘汰/清理次数 |

Parley 快照由 runtime 组装或复用 scene 后记录；Skia 快照由每个 target 成功
绘制后记录，Empty damage 也记录源失效清理后的状态。查询包括测量、damage
边界计算和绘制，不代表 widget 数或 GPU draw call 数。
`invalidations_total` 是清理调用次数（包括清理空缓存），与容量淘汰分开。
未显示 capacity 的 Skia 资源表沿用源生命周期清理，不表示已经有字节预算。

内存字段不是总 RSS：段落估算只包含缓存请求的文字/family/runs 载荷，共享 Arc
可能重复计入，不含 SkParagraph 内部布局、系统字体、字形图集和 GPU；图片
估算不含驱动/GPU 副本；字体 blob 字节仅属于 GlyphRun 桥接，不包含
SkParagraph FontCollection。条目被淘汰后，外部 owner 仍可能持有它。
GPU 用已有的 `gpu_cache_bytes`、`gpu_cache_purgeable_bytes`、
`gpu_cache_limit_bytes` 对照，仍不包含所有驱动分配。
估算汇总会扫描缓存元数据，只在 `plico::cache=trace` 开启时执行；要做阶段
耗时对照，可用 `PLICO_TRACE_FILTER` 排除该 target，减少观测成本。

### 声明、后端与回放

- `declaration.work`：settle passes、最后一遍声明的 visited/created/reused/
  removed/text_writes/order_changes 和整体声明时间；`stats_scope=last_pass`
  防止把这些数量误读为所有 settle pass 的和。
- `backend.work`：sync_visits、布局/paint/children 写入、layout_runs、
  flatten_visits、presentation_visits、文字测量失效、placed 数、changes bits。
  `backend_update_us` 是包含内部阶段的总时长，不能与内部 span 相加。
- `scene.work`：是否复用完整 scene、命令数量和 revision。
- `skia.draw` span：请求/实际应用的 damage、surface 尺寸、顶层命令数量。
- `replay.work`：本次流访问/裁剪掉的命令数，实际回放的 paragraph、glyph、
  image brush、layer、SVG 数。嵌套 SVG 产生子 replay span，统计各自的流，
  顶层命令数不包括展开的 SVG；这些数量均不是 GPU draw call 数。
- `skia.paragraph_miss` span：字节/run 数、request key、字号、约束宽度与字体
  revision，便于检查缓存抖动；不记录文本。key 不作为跨进程稳定身份。

已有的 fence/acquire/present 等等待 span 继续保留。耗时、工作量、缓存命中率
要结合看：缓存 miss 很少也可能是重绘范围/图层或驱动提交昂贵，不能仅凭
命中率判断一帧是否便宜。trace 文件与本地分析结果仍不参与提交。

本机用 Lyrune `lyric_damage` 运行 600 帧加 60 帧预热，验证 3,960 条缓存
快照与 7,260 条 replay 记录：累计计数单调，条目不超容量，裁剪数不超访问数。
段落容量 512、miss 791、淘汰 279；Skia 图片 miss 2、SVG miss 10。
这是固定 fixture 的接线/计数验证，不是完整播放器的 CPU 或内存基准。

## Lyrune GPU 缓存预算对照

沿用 Intel ARL、1.75×、600 帧 + 60 帧预热、60Hz paced、无 trace/读回的歌词
场景。旧二进制为 bounds/budget 改动前，后续使用新图层 bounds；每组一次，
不能将小幅差异解释为统计显著的性能改变。

| 方案 | 全机 CPU（24 逻辑核） | RSS | Skia cache | 可回收 cache |
| --- | ---: | ---: | ---: | ---: |
| 改动前 | 0.446% | 150.4MiB | 250.3MiB | 207.9MiB |
| 新 bounds，256MiB 预算 | 0.446% | 150.9MiB | 247.7MiB | 205.3MiB |
| 新 bounds，128MiB 预算 | 0.450% | 150.3MiB | 125.8MiB | 83.4MiB |
| 新 bounds，64MiB 预算 | 0.483% | 150.1MiB | 61.8MiB | 19.4MiB |

默认选择 128MiB；本轮缓存约减半，CPU 基本相同，RSS 没有明显下降。
不能把 GPU cache 下降说成 RSS 等量下降。单独 bounds 的收益未证实。
三个新预算组测量结束后调用 trim，缓存均降到约 42.4MiB、purgeable 为零，
其余为仍被持有/使用的资源。trim 在计时采样之后执行，不计入表中的 CPU。

128/256MiB 最终帧 PNG 与旧二进制字节一致；64MiB 有 127 像素发生至多
1/255 的通道变化，所以不宣称该组与旧图字节一致。新默认 128MiB 的 600 帧
逐帧 damage/full 像素 oracle 也通过（该验证不用于性能数据）。

Lyrune `lyric_damage` 增加 `--trim-at-end`，并记录实际 GPU cache limit；
可用 `PLICO_SKIA_GPU_CACHE_MB` 做预算对照。pause/occlusion 的业务时机与
后台音频/账号资源仍需在完整应用里测量，本轮不宣称完整播放器的总内存减半。

另顺序复测旧版、128、64MiB，外部低频读取进程 DRM fdinfo，按
`(drm-pdev, drm-client-id)` 去重后汇总 `drm-total-*`：排除前 3 秒后，
旧版驱动报告分配峰值/末值为 267.4/261.4MiB，128MiB 为 143.7/142.0MiB，
64MiB 为 74.4/74.4MiB。对应全机 CPU 为 0.467/0.458/0.504%。
因此预算下降也反映到驱动分配，不仅是 Skia 内部计数；这些仍不是唯一物理
驻留内存，不能与 RSS 相加。这次复测也支持默认采用 128MiB。

## 多脏矩形与 unchanged present 实验

先验证了最多八矩形的合并/覆盖不变量，以及像素间隙、删除、旧/新位置、
密集包围框但稀疏实际脏区的 CPU raster 回归。Lyrune 的平均覆盖从
26.53% 包围框降到 3.74%，平均 2.28 个矩形；600 帧 GPU damage/full 逐像素
对照通过。没有调整像素断言容差。

同一 Intel ARL、1.75×、60Hz paced 歌词 fixture，各采样 600 帧；关闭 trace、
验证读回和窗口。外部低频读取 DRM fdinfo，按设备/client ID 去重，对预热后
窗口的 `drm-engine-render` 纳秒累计值求差并除以墙钟时间。这是该进程的
GPU render-engine 活跃比例，不是整机 GPU、功耗、FPS 或硬件时间戳查询。

| 实现 | 全机 CPU（24 逻辑核） | GPU render-engine 活跃比例 | 绘制/提交 p50 |
| --- | ---: | ---: | ---: |
| 单包围框，两次 | 0.421–0.533% | 8.96–10.72% | 1220–1641µs |
| 一次回放 + 复杂区域 clip，两次 | 0.433–0.450% | 6.72–7.75% | 1262–1383µs |
| 逐矩形 scissor 回放，两次 | 0.354–0.371% | 2.42–2.45% | 786–894µs |

复杂 clip 虽然显示的覆盖面积很小，GPU 成本仍然高，因此该候选实现未保留。
最终选择独立矩形 scissor，每次仅回放与当前矩形相交的命令。不能把两个
独立运行的中位数之差当成准确阶段成本，也不把约四倍 GPU 活跃时间下降
泛化为所有应用或相同幅度的耗电下降。

`lyric_damage --multi-rect` 输出实际覆盖、包围框覆盖和平均矩形数；省略该
参数做单矩形对照。`--verify` 仅用于像素正确性，不用于性能采样。

独立窗口 oracle 使用每个视觉状态重复三次的序列，180 次接受帧中 119 次
跳过实际提交，61 次真实绘制。覆盖 A/B/A 语义的单元测试、两次 resize、
强制刷新与周期性 GPU cache trim，所有实际绘制匹配全量 GPU 像素。
重复场景用于验证 skip，不代表播放中的 Lyrune 也能跳过同样比例。

shell 增加 skip 后的自动动画限速回归，避免去掉 FIFO 等待后 CPU 忙循环。
本机完整 shell 测试串行通过；并行运行包含 GPU 的现有测试时遇到一次原生
SIGSEGV，未确认原因，不把该并行运行记为通过，也未修改 CI 或放宽断言。
多矩形和 present skip 均保持显式 opt-in，详情见 skia.md。

## 完整 flatten：复用资源存储与一次性排序键（2026-10-29）

在 `8d5e10a` 的控件对齐优化之后，继续拆查 `layout.flatten`。以下记录的是已退役的
PlacedNode 管线与其探针。当前 Tree 的性能基准使用 `bench_tree` 和 `scene_work`。

```sh
cargo run --release -p plico-renderer --example flatten_probe
```

探针先完成 Taffy 排版，再反复完整 flatten；不创建窗口、不整形文字、不生成 Scene 或
提交 GPU。固定 1,000 / 10,000 个叶节点，每 20 个叶节点一个带裁剪的父容器，另有根节点。
预热 50 次、测量 200 次；统计 alloc/realloc 请求及字节，不统计存活内存或 RSS。
另输出 `paint_clone` 对照行用于观察所有权复制成本，不能直接从 flatten 时间里减去它：
两条路径访问顺序和输出结构不同。普通节点热路径原本已经是零堆分配，不能把所有耗时
归因于 malloc。

最终保留三项改动：

- 每个节点只查询一次 style，局部 clip 计算一次，再派生祖先交集；仍保留未经交集的
  own clip，避免破坏 transform 下的裁剪。叶节点和单孩子节点无需检查兄弟排序。
- 乱序兄弟预留确切 scratch 容量，先读取 `(overlay_plane, z_index)`，排序比较直接用键，
  不在每次比较时重新查询 Paint。相同键继续稳定排序。
- 输出 Vec 不再先 `clear()`；使用写入游标，每个可见节点逐字段覆盖已有槽位，末尾 truncate。
  Paint 的 `clone_from` 复用 transform/shadow Vec 的分配；相同 Arc payload 保留原引用，
  不执行一次 clone/drop 的引用计数往返。不同 payload、空值、排序及拓扑变化仍从当前树
  覆盖。新增字段由穷尽 struct literal / destructuring 要求同时补齐初始化和刷新路径。

这不是增量 flatten：没有节点版本表、失效协议或子树缓存，每次仍访问完整布局树，刷新
全部几何及 Paint；移除和裁剪掉的尾部槽位立即析构。复用 Vec 会保留容量高水位，因此
分配请求字节下降不等于 RSS 同比例下降。

只去重查询和排序时，乱序场景已有约 50% 改善，但普通节点和真实表单几乎不变；随后才
加入槽位及 Paint 资源存储复用。最终 release 二进制与基线分别保存、核对哈希，同核
CPU 7 交错执行三轮，以下取三轮 p50 的中位数：

| 隔离 flatten 场景 | 节点数 | 改前 µs | 改后 µs | 分配请求 / 帧，前 → 后 |
| --- | ---: | ---: | ---: | ---: |
| 普通、有序 | 1,051 | 69.67 | 40.90 | 0 → 0 |
| 普通、有序 | 10,501 | 960.70 | 603.48 | 0 → 0 |
| 每叶节点一个 transform、逆序 z | 10,501 | 2384.18 | 696.25 | 12,000 → 500 |

最后一行请求字节从 520,000 降到 160,000；剩余主要是乱序兄弟排序 scratch。
这是放大相应成本的压力场景，不表示普通页面普遍快 71%。

同样关闭 profiling，用当时的 `preferences_scale` 与 `settings_compare` 复测，事件到 CPU
帧准备完成；这是已经删除的 Region 对照实验。大表单每轮预热 40 次、采样 80 次，完整设置页预热 200 次、采样 1000 次。
前后均已包含上一轮控件对齐优化，不能将两轮百分比相加：

| 已退役 Reactive 实验场景 | 改前 µs | 改后 µs |
| --- | ---: | ---: |
| 128 表单，编辑 1 个 | 824.00 | 654.42 |
| 512 表单，编辑 1 个 | 7327.51 | 6230.28 |
| 512 表单，保存 1 个 | 7552.54 | 6315.40 |
| 512 表单，切换 1 个 advanced | 9396.58 | 8488.31 |
| 普通设置页输入 | 22.34 | 20.32 |
| 普通设置页保存 | 39.07 | 36.83 |
| 普通设置页导航 | 290.12 | 290.04 |

导航及主题没有明显改善；小页面的几微秒差异仍受运行环境和编译布局影响。这轮没有
修改 Taffy 布局失效策略、presentation 更新、虚拟列表策略或 renderer。没有测量 GPU
和功耗，也没有给 CI 添加性能阈值。

新增回归将反复改色、改文字/transform/shadow、清空资源、改变 clip/scroll、重排和
缩短子树后的复用输出与全新 flatten 的几何及最终 Scene 命令逐项比较；另检查资源替换、
空输出时 Weak 引用释放和 transform 存储复用。原有布局、滚动和控件对齐继续验证。
Reactive 探针已随 API 收缩删除，数字仅保留为历史结论；原始 CSV 与二进制留在本地 reports。

## 稀疏 graph 的真实 XWayland 窗口 profiling（2026-10-30）

本轮用当时的 `graph_declaration` 实验测量真实窗口，而不是只比较孤立 declaration +
diff。 workload 为 512 张 cards、每张 12 个 ports，只持续改变第一张 card 的 dot
color。主比较是手工只声明可见 cards 的普通 Immediate 与 Region；不裁剪声明的完整
Immediate 作为补充。这些 Region 程序现已删除，表格仅保留历史测量。

测量使用 release Skia + tracing profiling，在现有 XWayland 桌面运行，并确认窗口持续
show、截图非空。每个 steady-state 窗口采样 6 秒 `/proc/<pid>/task/*/stat`，将所有线程
的 utime + stime 相加；下表 CPU 以一个逻辑核心为 100%，不是整机利用率。逐线程分解显示
可见 Immediate 主线程约 50.32%，全部线程约 52.16%，主要成本不在后台 Feed 线程。
processed updates 取 backend commit/work，physical presents 取实际成功显示事件；实际频率
由同一次 trace 的 `frame.complete` 首末时间计算，不用目标 60Hz 代替。

| 路径 | 全线程 CPU | processed updates | declarations | Scene builds / presents | 实际 present/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| 全图 Immediate | 78.31% | 421 | 422 | 420 / 420 | 55.81 |
| 可见 Immediate | 52.16% | 452 | 453 | 452 / 452 | 59.07 |
| 可见 Region | 52.98% | 455 | 2 | 455 / 455 | 59.29 |
| 可见 Immediate + opt-in damage | 38.81% | 456 | 457 | 456 / 456 | 59.29 |

每帧主要 span 均值如下。`frame.retained` 已包含 declaration、backend 与 Scene retained
路径，不能再与 `frame.declare` 或 Scene 时间相加；Scene 时间是该阶段的独立均值。

| 路径 | `frame.declare` | `frame.retained` | Scene | `skia.replay` | `skia.flush_submit` |
| --- | ---: | ---: | ---: | ---: | ---: |
| 全图 Immediate | 3995.5µs | 7074.1µs | 2136µs | 1526.5µs | 644.5µs |
| 可见 Immediate | 263.7µs | 1008.5µs | 360µs | 1704.1µs | 689.6µs |
| 可见 Region | — | 563.1µs | 108µs | 1700.5µs | 673.9µs |
| 可见 Immediate + opt-in damage | — | — | 389µs | 184.9µs | 162.3µs |

可见 Immediate 与 Region 使用相同的 1,423-node retained tree；窗口显示 24 张 cards。
三种非 damage 路径每次绘制都实际回放 835 条命令、530 个 Paragraph，因此 Region 的
CPU 不是通过少画可见内容得到的。三者使用同一 Skia 窗口、裁剪和缓存配置；unchanged
present skip 在这些持续变化帧中没有替代实际 present。Region 的两次 declaration 是初始
建立，后续是局部 replay，不能把这个计数解释成它与 Immediate 执行了相同声明工作。

damage 行只用于定位共享后端成本，默认路径没有改变。它平均只使约 5.307% surface 成为
脏区，每次访问 835 条顶层命令、剔除 786 条，只回放 28 个 Paragraph；所以其较低 CPU
不能与全量回放直接当作同工作量优化。既有严格 Immediate damage oracle 仍通过 240 帧、
0 个最终差异像素，damage 继续 opt-in。

结果只支持三个结论：完整 Immediate 的重复声明是明确热点；可见声明裁剪后，共享 Skia
全量 replay 是主要可优化成本之一；可见 Region 与可见 Immediate 的全线程 CPU 基本相同，
不能宣称 Region 更省。`skia.queue_present` 墙钟均值约 7.6–8.1ms，但包含 WSI 等待，不能
当成等量 CPU 热点。本轮检查了 Paragraph request/cache 与 Scene 编码路径，没有找到足够
小且有把握的正确性保持优化，因此没有为凑收益新增缓存、增量 flatten 或 Region 独立布局。

这些是一次本机、开启 trace 的运行，不是统计显著性实验。CPU 的 6 秒 steady-state 窗口与
完整 trace 的事件计数窗口不同，不能直接用表中的总次数除以 6 秒；各次运行实际帧率也不完全
相同。processed updates 可能合并原始 Feed tick，不等于 tick 数。trace 本身增加开销，
`frame.retained` 等嵌套 span 也不能重复求和。本轮真实 graph 截图用于确认持续显示，没有
把不同运行的动画帧当作逐像素相等 oracle；未改动画速率和输出内容。

尚未解决：全量 Immediate 声明及离屏子树 Scene 遍历成本、普通 Skia 全量 replay 成本、
present 等待中的具体 CPU/WSI 分解，以及此前 Wayland 只 show 首帧的问题。本轮只在
XWayland 验证了持续窗口 workload，没有把该结果推广到 Wayland 或其他应用。

## WGPU 单次提交与 adapter 选择

隔离子层、自定义 effect、backdrop 分段和最终呈现现在按 painter order 直接录入同一个
根 `CommandEncoder`。每个子层仍使用独立且跨帧复用的 uniform/instance buffer，因此
递归编码不会让后续 `write_buffer` 改写父层已经引用的数据。只有遍历场景时新发现的图片
mip 链保留一个必须先执行的前缀 command buffer：普通帧一个 command buffer，冷图片帧
最多两个，仍由一次 `queue.submit` 提交。`FrameBudgetSample::command_buffers` 明确报告这个数。

本机 `effects-glass-hover` 场景中，实际提交次数从 6 降到 1。Intel iGPU 离屏 capture
的 `submit_ms` 噪声较大，三组交错样本的中位数约为 1.71ms（合并）与 1.75ms（拆分），
不能据此声称显著时延收益；这次优化确定消除的是 CPU/driver 提交边界和父层重复上传。
嵌套隔离层、backdrop 与最终像素由真实 adapter 回归测试覆盖。

随后以 `0e94e77` 的“每个子层/effect 独立 command buffer”实现为基线，对 release
`effects.json` 交替运行 12 对、每次 capture 10 帧。场景的 command buffer 数从 4 降为
1；输出 PNG 的 SHA-256 完全相同。两位小数计时的中位数为：`prepare_ms` 0.34→0.25ms，
`encode_ms` 0.12→0.11ms，`submit_ms` 1.485→1.53ms。只把 prepare 的下降视为本机方向性
证据，不宣称跨机器比例；submit 没有改善。新版本的 GPU timestamp 首次真正包住子层与
effect，旧版本只包住根 command buffer，因此旧/新 `gpu_ms` 的采样范围不同，不能据此
判断 GPU 回归或收益。

### GPU adapter selection

The desktop renderer keeps `LowPower` as its default. For repeatable adapter
comparisons, select explicitly before renderer creation:

```sh
PLICO_POWER_PREFERENCE=high PLICO_GPU_TIMER=1 \
  target/release/gallery --scenario apps/gallery/scenarios/controls.json \
  --capture /tmp/controls.png --frames 10 --frame-budget
```

Accepted values are `high`/`high-performance`, `low` (the default), and
`none`. The frame-budget line reports the raw queue submission count; a normal
frame, including isolated child layers and backdrop segments, is submitted once.

### 按需异步获取交换链图像

Linux Vulkan、Windows Vulkan 和 DX12 可用 `PLICO_WGPU_ASYNC_SURFACE=1`
试用后台获取。宿主需要安装表面唤醒回调。默认仍同步获取，macOS 维持原有的
预取策略。后台线程只负责获取图像，窗口配置和提交仍在原路径。
这是为了让事件循环在等待交换链时有机会处理输入，不能由此推断 GPU 更快。

在 Xvfb 的 X11 会话中验证 Linux Vulkan 时，可执行

```bash
cargo build --locked --profile ci -p plico-wgpu --features window --example surface-lifecycle
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET PLICO_WGPU_ASYNC_SURFACE=1 xvfb-run -a target/ci/examples/surface-lifecycle
```

本地 RTX 5080 运行 65 帧，62 次等待均复用已编码帧，空闲唤醒与放弃帧均为 0。
原桌面 Wayland 同步和异步两组都在预热阶段超时。改用独立 KWin 虚拟会话，
Intel ARL Vulkan 同步、异步均通过 65 帧，异步组复用 62 帧，无放弃帧。
这些结果只验证了生命周期。Windows 后端尚未实机验证。
