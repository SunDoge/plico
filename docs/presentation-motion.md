# 绘制阶段的 motion 与失效控制

`translate / scale / opacity` 属于呈现属性，不改变 Taffy 输入，也不改变字体大小。
位移使用逻辑像素，缩放中心为布局 border box 的中心；组合顺序是先缩放、后位移。
变换应用于整个子树，包括文字和裁剪。布局空间的 `PlacedNode.rect` 保留不变，
`Adapter::visual_bounds` 与语义树提供变换后的窗口坐标。

```rust
use plico::prelude::*;

#[component]
fn tile(cx: &mut UiContext, x: f32, y: f32, scale: f32) {
    (column(cx).width(80.).height(80.)
        .translate(x, y).scale(scale, scale).opacity(0.9)
        .motion(Motion::Smooth)).children(|cx| {
        text(cx, "128").font_size(36);
    })
}
```

传入目标值并设置 `motion`，由宿主时钟插值；正常的动画采样帧可以跳过应用声明。
也可以像 2048 一样由应用从注入时钟采样关键帧，直接声明 translate/scale，
不再通过反复修改 absolute 坐标、尺寸和字号来完成动画。应用仍不维护 changed。

有静止落点的共享元素可以用 `PinnedRect::new(rest, shown)` 和
`Layout::pinned_rect`。两个矩形都按 `[左, 上, 宽, 高]` 使用父容器的逻辑坐标。
应用从弹簧或时间轴算出当前矩形 `shown`。框架以 `rest` 为布局基准，用绘制变换保留
小数像素位移和均匀缩放。等比例缩放复用布局尺寸，比例变化时才调整裁切所需的布局高度。
有内层图片时，`PinnedRect::to_local` 可把它的当前矩形映射到无内边距、无边框的外层容器中。
Stillroom 用这套接口组合飞行中的裁切框和照片，Gallery 的 2048 方块也用它对齐落点。

## 失效分类

`Changes` 使用 u16 bitflags，区分事件请求与下游失效：

| bit | 含义 |
|---|---|
| VIEW | 请求同帧稳定化；不是属性 diff |
| ANIMATE | 请求后续帧；不是“重做全部工作” |
| STRUCTURE | 创建、移除或重排节点 |
| MEASURE | 文字/字体等测量输入变化 |
| LAYOUT | 布局几何变化 |
| PAINT | 绘制内容或呈现属性变化 |
| TRANSFORM | 呈现坐标变化，不代表布局变化 |
| HIT_TEST | 输入路由或命中几何变化 |
| SEMANTICS | 标签、状态或语义边界变化 |

`Style::changes_from` 负责属性分类，`Engine::node_changes()` 给出当前声明后每个节点的
最终失效记录。原 `dirty_nodes()` 保留兼容。结构、文字、主题、尺寸反馈也参与引擎的分类。
稳定化可能运行多次；单次 journal 不代表完整提交，Source 会合并各 pass 的 dirty 节点和失效。

例子：

- 只改 `selected`：SEMANTICS，不写 paint，不重排。
- 只改普通颜色或非零 opacity：PAINT，不重排。
- translate / scale：PAINT + TRANSFORM + HIT_TEST + SEMANTICS，不重测文字、不重排。
- 字号：MEASURE + LAYOUT + PAINT + SEMANTICS。
- 宽度、间距等：LAYOUT，并按实际几何更新呈现和语义。

原生组合控件可能有额外依赖，例如 toggle 的 gap 同时影响 indicator fragment，
不能因为 gap 属于布局就省掉其内部重绘。测量缓存失效与普通 paint 更新分别检查。
输入编辑器还保留自己的 buffer revision 与文本 shaping 路径，不能把这套标记误读为
已经对 caret、preedit、文本内容进行了完整的细粒度 shaping 缓存。

## 呈现几何的增量传播

宿主使用 renderer 相同的 affine 组合计算 world transform，缓存每个节点的呈现几何。
普通 transform/opacity 帧只从变化节点传播到受影响子树，重叠 dirty roots 合并；
布局/结构/滚动 flatten 后才重新构建整套呈现缓存。
命中测试反变换指针到布局空间，并检查祖先裁剪。零缩放不可逆，因此不参与指针命中。
slider 拖动、输入选择与 IME caret、tooltip 以及语义边界使用相应的呈现坐标。

呈现几何现在直接保存在 `PlacedNode`，不再由 runtime 维护一份
`HashMap<NodeId, Presentation>` 平行副本。局部传播范围没有扩大；变化子树仍按 preorder
连续区间更新。runtime 的 scene 路径直接复用相同的 world transform，因此命中、语义和绘制
不再分别查表或再次组合矩阵。独立使用 renderer 的低层调用者仍可走普通 scene API，由
encoder 当场解析变换；runtime 使用已解析的专用入口，两个入口有命令流一致性回归。

浮层的布局记录锚点和面板的最终位置。锚点移动、视口变化或内容尺寸更新时，运行时重新
摆放面板。Select 和居中玻璃弹层声明目标开关，由运行时按宿主时钟采样弹簧和回放轨迹。
连续采样复用节点、布局与文字测量，只更新玻璃画布、内容变换、裁剪和列表项进场。
关闭时先释放焦点，再保留浮层到退场期限。快速重开同一浮层会重新接管焦点并延续当前轨迹。

MyGO `ui/runtime.go` 的 `repaintFrame` 和 `ui/repaint.go` 的局部重绘是这里的参考，
版本为 `f651b106`。原生留存帧把每棵子树编码为带完整裁剪和混合边界的 Scene 片段。
变动节点及其祖先重新编码，未受影响的子树共享原有命令存储。视口或节点顺序变化、
或两次呈现之间累计了多个后端提交时，重新构建片段。wgpu 提交仍会展开这些片段。

`glass_popup_pose_frames_reuse_layout_and_move_the_shader_canvas` 验证两种弹层的连续
采样会复用 Scene 片段，应用声明、同步遍历、布局、flatten 和文字测量失效均为 0。
`retained_popup_fragments_match_full_encoding_through_reversal` 对比 wgpu 增量与完整
编码，覆盖背景折射、打开中关闭、退场中重开和最终卸载。

## 程序化动效

`ContentTransition` 从宿主时钟采样离散内容的替换，返回旧值、新值和线性进度。
应用决定如何绘制或映射曲线。首次声明与开启减弱动效时直接显示目标，结束后停止请求帧。
Stillroom 的筛选和选片、Gallery 的数字滚动共用这一状态。

`cx.loop_phases` 用同一个时钟提供循环编号和阶段。把同一阶段传给多个控件，它们就能在
同一帧启动。它只在阶段边界申请唤醒。需要连续插值的属性可以继续用 `cx.timeline` 或
`cx.spring`。动效时间来自宿主，测试和录制可以使用虚拟时钟。

```rust,ignore
let pulse = cx
    .loop_phases(
        "demo",
        Duration::from_millis(300),
        &[Duration::from_millis(2800), Duration::from_millis(950)],
    )
    .filter(|phase| phase.index == 0)
    .map(|phase| phase.cycle);
let response = liquid::clear_button_with_pulse(cx, "Play", play_icon, pulse);
```

`clear_button_with_pulse` 在脉冲令牌变化时播放一次按压反馈，复用真实指针的玻璃和文字
弹簧。`response.clicked` 表示实际按钮激活，`response.pulse_finished` 表示演示按压结束。
自定义控件可用 `cx.pulse` 指定时长，弹层可以用 `PopoverState::open_preview()` 播放
展开效果并保留当前焦点。这些视觉演示都可以在普通应用运行和 JSON 预览录制中调用。

## 验证与工作量

```sh
cargo test -p plico --test changes
cargo test -p plico-desktop --test presentation_motion
cargo run -p gallery --example motion_probe
```

现在的 `motion_probe` 测新树，逐帧记录节点数、构建和绘制耗时与运行次数，并断言 50、150、250 ms 三个采样点的布局次数为零。

旧运行时中，2048 固定棋盘的一次合并时钟样本见 work.json（本地生成：`../reports/presentation-motion/work.json`）：
50/150/250ms 的布局运行、Taffy style 写入和 flatten visits 均为 0。
呈现传播分别访问 12/16/6 个节点，不再访问整个约 112 节点的 gallery。
开始移动、移除 ghost、移除得分提示仍然改变结构，会运行布局，不能宣称整次操作零布局。
`text_measure_invalidations` 统计 adapter 对 Taffy 文字测量的失效，不是所有 Parley shaping 调用计数。

另有 1,000 个静态兄弟节点的测试：一个两节点子树做宿主 transform 动画，呈现传播只访问 2 个节点，
应用声明、Taffy 布局和 flatten 都保持空闲。测试同时覆盖父子变换、语义边界、移动后的点击、
祖先裁剪、零缩放、纯语义更新和动画结束停止请求帧。

这里减少的是 CPU 布局、文字缓存失效和几何传播；并不等于 GPU 独立运行，
也不等于 paint scene 编码、GPU 提交或所有应用声明都消失。

本地生成图：`../reports/presentation-motion/200.png`

## 折叠节点与绘制投影

保留树中的节点不一定进入 placed 列表：零尺寸节点与空裁剪下的后代可能被省略。局部 presentation 更新按 placed 的先序深度遍历实际绘制子树，不能沿 retained children 假定每个子节点都有绘制索引。滚动、偏移钳制和焦点显露重新 flatten 后同步重建索引。`presentation_motion_only_visits_placed_nodes_when_children_are_collapsed` 回归测试覆盖带折叠子节点的父级 transform/opacity 动画，并验证可见兄弟继续移动且不触发布局。

### 验证转场交接

Gallery 的 [Tyle 测试](../apps/gallery-tyle-tests/tests/motion-continuity.tyl)使用注入时钟。
在同一时刻读取操作前后的呈现结果，检查中途返回或改选时的第一帧。
用 `advance(ns)` 或 `tick_frame(index, fps)` 采样落位前一帧、精确终点和之后的静止帧。
几何检查同时读取语义树，确认离场控件即时失去操作能力；选中底色、下划线与
退出中的浮层须用 GPU 像素采样验证。减弱动态效果使用同一组件入口单独运行。

```sh
mise run test:gallery
mise run test:gallery:gpu
cargo test --locked --profile ci -p framebank --lib stillroom::tests
```
