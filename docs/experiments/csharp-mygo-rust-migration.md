# C# MyGO 改进迁移到 Rust

2026-11-08。核对本仓库 C# 组件包、材质 API 和相关提交后，补齐 Rust 公开入口及示例。
不把本来已经共享的 Rust 后端工作重复移植，也不把迁移等同于完整 MyGO 产品对齐。

参考提交：`b23a75d`（材质与组件包）、`1fa3b3e`（复选框矢量标记居中）、
`8d94a28` / `3e2e0e9`（玻璃法线与四次曲面折射）、`6a471e3`（渐进模糊）。
C# 包和 ABI 已在纯 Rust 路线确定后从当前源码树移除；历史实现仍可从上述提交读取。
当前应用路径只使用 Rust 公共接口。

## 本来已共享的能力

| 原改进 | Rust 路径与判断 |
|---|---|
| MyGO 连续圆角隐式公式 | `plico-renderer::corner_shape` 已被填充、边框、轮廓和裁剪复用；没有复制第二个 CPU 几何引擎 |
| 外阴影不污染透明内容 | `scene::draw_node_box` 的反向连续轮廓切孔已经是共享实现；Rust 的双层 elevation 继续复用它 |
| CSS/MyGO blur→sigma | BoxShadow 的 blur/2 已在 runtime adapter 中统一转换 |
| 滚动条显隐、悬停/拖动保持、闲时停帧 | `plico-runtime::scrollbar_visibility`，两种前端共用 Source/adapter |
| 静态 UI 保留、普通滚动不重复声明 | Source retained frame 与 scroll observer 已供 Rust 使用；虚拟列表仍按依赖重新声明 |
| 文字度量、字形和 SVG 缓存 | 共同使用 native text/renderer；没有移植 managed 字体或按文本字形绘制图标的 workaround |
| 复选框标记居中 | Rust `toggle::paint` 已在 indicator box 内居中缩放 SVG，尺寸来自 theme spacing，不用文字勾号 |
| 帧时钟驱动 shader | Rust shader 本来就接入 native clock；不在组件中读取 Instant，也不必每个动画帧重跑 show |
| 大列表按可见行声明 | Rust VirtualList/table 已有；没有复制 C# Table<T> 的容器实现 |
| 输入/数字/时间编辑、菜单、日期、树和工具栏 | Rust 已有对应 widgets；部分语义/键盘覆盖还比 managed 组合更完整 |

这些是架构和现有实现的核对结果，不是本轮重新跑过所有历史性能实验的结论。
C# batch/FFI、GC、Interceptors 和委托分配策略不属于普通 Rust App 的执行路径。

## 本轮补齐

| C# / 原有改进 | Rust 公共 API / 结果 |
|---|---|
| BackdropBlur | `backdrop_blur(cx, BackdropBlur { .. })`；参数类型化、theme tint、无交互 overlay |
| ScrollEdge 四方向 | `scroll_edge(cx, ScrollEdgeSide::{Top,Bottom,Left,Right}, options)`；选定边最强，对边保持原场景 |
| Foreground Blur | Layout / leaf builder `.blur(sigma)`；普通 `.backdrop_blur(sigma)` 的容器背景模糊保留 |
| NoShadow | Layout / leaf builder `.no_shadow()` 清除接触与环境阴影 |
| Info / tone 颜色 | `Color::Info`、`Theme::info`、`Tone`、`badge_tone`；明暗语义色采用 managed kit 的高对比文本配色 |
| Chip / Tag | `chip`、`tag`；调用方拥有选中/删除数据，关闭图标使用矢量 X |
| 有界分页 | `pagination`；一基页码，固定数组维护最多五个数字按钮，usize::MAX 也不按总页数分配或循环 |
| Alert / Notification | `alert`、`notification`；调用方拥有错误恢复和可见性，没有隐式 IO |
| EmptyState | `empty_state`，返回可选 action 的激活结果 |
| Skeleton | `skeleton`；shader 使用 native clock，静态选项停止动画，不执行 managed 回调 |
| 圆角对照展示 | Rust Gallery Component kit → Corners：同半径填充、描边、裁剪图案及平滑度 slider |
| 玻璃与面板轮廓一致 | typed LiquidGlass 接收容器的 corner_smoothing，WGSL 使用与共享 CPU 几何相同的隐式场；曲面角落使用其梯度法线 |
| 关闭玻璃的替代面板 | opaque fallback 也继承 corner_smoothing，不再退回另一种角形 |

`backdrop_blur.wgsl` 的唯一源移入 `crates/plico/assets/materials`。原 renderer 常量改为
转发此源，managed SDK 的 EmbeddedResource 指向同一文件，原有 logical resource 名称和
uniform 合约保留。Rust App 不依赖 renderer crate 来取得这段源码。

新 Shader 返回型 helper 已登记在 `#[component]` 的 borrowing-builder 识别路径；
直接作为语句、链式 builder 或循环中的声明都可正常使用，不让 builder 逃出临时身份作用域。
宏仍只负责组件/调用点身份，不收集依赖、不改写捕获。

## 使用

```rust,ignore
use plico::prelude::*;

column(cx).radius(24.).corner_smoothing(1.)
    .material(LiquidGlass::default()).elevation(Elevation::PANEL)
    + |cx| {
        alert(cx, "Ready", "All changes are saved.", Tone::Success);
        chip(cx, "Pinned", &mut pinned);
        pagination(cx, &mut page, 1_000_000_000);
        skeleton(cx, 200., 16., !reduce_motion);
    };

// 已绘制滚动内容 → overlay → 保持清晰的标题。
scroll_edge(cx, ScrollEdgeSide::Top, BackdropBlur {
    radius: 8., tint: Color::Panel, tint_opacity: 0.8,
}).absolute(0., 0.).width_percent(100.).height(80.);
```

已有 badge / panel / field / toolbar 等接口保持兼容，不为同一功能再造完整 C# 风格层。
新增 builder 的非法 blur 值沿用 Engine 的样式校验；typed material/blur options 的
validated 方法对非有限值使用默认值，并钳位到支持范围。

## 验证

```sh
cargo test --locked -p plico --test materials
cargo test --locked -p plico-runtime --test component_kit
cargo test --locked -p plico-runtime --test text_fields focus_chrome
cargo test --locked -p plico-desktop --no-default-features --features wgpu --test materials -- --ignored
bun run test:gallery:quick -t "Gallery component kit"
cargo test --locked -p gallery --test sidebar
cargo run --locked -p gallery -- --scenario apps/gallery/scenarios/component-kit.json --capture reports/component-kit.png
cargo run --locked -p gallery -- --scenario apps/gallery/scenarios/component-kit-corners.json --capture reports/corners.png
```

本轮实际通过的关键检查：

- 普通、拥挤及中间平滑度圆角的 WGSL 隐式场与 renderer 填充几何对照，包含 1× / 2× DPI。
  只比较确定的内外像素，允许栅格器边界 AA 差异，不声称与 MyGO 完整 renderer 像素相同。
- 实际 checkerboard 在曲面边缘发生折射，平面中心不变；闲时截图重复一致。
- 四方向渐进模糊的近端发生变化，对边像素保持原值。
- 一基分页在 usize::MAX 附近前后跳转、选首页；数字按钮数量保持上限。
- 原生 chip、tag、notification、空状态 action 的交互，Gallery 切换到 Corners 后调整平滑度。
- skeleton 动画中调用 retained frame，不重跑 view；关闭动画后回到 idle。
- 四种语义文本色在默认 light/dark control 表面的对比度均不低于 4.5。
- managed-only checks 继续通过，验证共享 shader asset 搬迁不破坏原 SDK 的资源加载与序列化。

## 边界

这不是新的吞吐或启动性能排行榜；本轮没有重跑冷编译/完整应用帧率对比。
有界分页、idle、paint-only 更新与 retained declaration 的性质由回归断言验证。

启用 WGSL 的玻璃、渐进模糊和 skeleton 当前以 wgpu 为验证路径；没有新增 SkSL、
MyGO 模糊金字塔、原生 NSGlassEffectView 或系统壁纸采样。
连续阴影的内部切孔已与连续圆角统一；模糊 caster 的半影仍沿用 C# 同一后端的 rounded-box
近似，不宣称已移植 MyGO 的解析连续阴影 shader。全新的 TokenField / Outline / Chart 等，
不是先前 C# 已做的功能，仍按 [MyGO 覆盖清单](../mygo-ports.md) 的已知边界处理。

## 2026-11-09：继续对照 MyGO 原生材质

参考同一已记录 MyGO revision 的 `plugins/glass/glass.go` 和 `glass.glsl`，新增 Regular、Clear
和大面板 Clarity，并把色调／尺寸响应与材质 preset 沉淀到 Plico。使用现有 MIT 来源记录。
材质 API、明暗色调 GPU 端点、80 DIP 小控件 clarity 不变、240 DIP 面板清晰度变化均有断言。
Gallery 示例含明／暗／clear 可重建场景及模式与清晰度交互测试。禁用按钮不再创建背景 shader。
主按钮强调色提高覆盖率，三套内置主题的 on-accent 文字经过 GPU 像素对比度检查（至少 4.5:1）。

第一批结束时，交互几何、inset shadow、解析连续 caster 阴影与 blur pyramid 仍未迁移。

### 第二批：交互材质

参考 `Glass.BuildMaterial` 与 `pressed.PaintMaterial`：悬停提亮 120 ms，按压外扩 150 ms、
水平 1.1 / 垂直 0.45 DIP；通用实现为 shader scalar transition 和 paint_outset，字形和 hit box 不动。
修正了宿主对材质按钮补实色背景的推断，保留焦点、disabled 和祖先 clip。裁剪离屏背景加入 UV 映射，
避免材质画布外扩后采样偏移。Preview 增加 pointer_down/up，Gallery 提供可重建 hover/pressed 场景。

原生输入、retained clock／反向／组合目标、idle／reduced motion、焦点和 GPU 外扩／裁剪像素均验证。
inset shadow、解析连续 caster 阴影和 blur pyramid 仍待实现；本批不声称与原生 macOS 像素一致。

### 第三批：内阴影

参考 MyGO scene 的 inset shadow 孔洞补集定义，新增共享内阴影命令与控件／布局 builder。
wgpu 以 Gaussian coverage 的补集着色，Skia 以反向轮廓模糊；两者均在 caster 轮廓和祖先裁剪内绘制。
内阴影不扩大布局或外部 visual bounds，清除阴影 API 同时清除它。Gallery 提供凹陷表面对照。
孔洞模糊仍使用圆弧近似；解析连续 caster 与完整 blur pyramid 继续保留为未实现项。

### 第四批：wgpu 连续阴影

连续角现在参与内外阴影 caster／孔洞的积分，而不仅是裁剪。
复用 MyGO Illinois 逆轮廓思路，搭配 16 点 Gauss–Legendre 与长边中央解析捷径；
圆弧旧接口及正圆／胶囊继续保持原形。中间平滑度按混合后的场求根。
独立 CPU 轮廓 oracle 的 81 组配置最大灰度误差约 1.68/255（门槛 3）；
移动、祖先 clip、damage 与无离屏 layer 分配有回归，固定性能探针可重跑。
当前仍是统一阴影半径，混合半径节点沿用最大半径规则，未声称支持任意异形路径模糊。

按用户最新方向，画质和性能工作以 wgpu 为主；保留 Skia 已有兼容代码，不做专项追平。
完整 blur pyramid 仍待后续工作。

### 第五批：受 sigma 预算约束的背景预滤波

wgpu 新增 render-pass 面积预滤波金字塔，玻璃与 ScrollEdge 按物理 sigma 选 LOD，
扣除预滤波方差后用残余核模糊；ordinary backdrop 与 level-0 采样保持单层语义。
层级由最大逻辑 sigma 与 DPI 决定，临时资源无历史纹理缓存，公开本帧 payload/pass 统计。
细条纹、Gaussian CDF 阶跃、跨 LOD 连续性、透明颜色、奇数／单像素轴、clip、damage、释放
均有回归。Gallery Effects 提供两个采样路径的对照和可重建场景。

这是参考 MyGO 降采样与模糊分工后的 Plico 实现，不声称精确复制其逐层两轴 Gaussian、
HDR 或系统原生材质。较早批次中关于“金字塔未实现”的表述是当时状态；当前接口与
证据以 [Liquid Glass](../liquid-glass.md) 及状态页为准。

## 当前特效验收

目标是将 MyGO 的材质／轮廓／阴影与交互观感改进带入 Rust 公共控件；
按最新方向以 wgpu 验收，不要求复制 MyGO 全部产品组件或 Skia 特效。

| 项目 | 当前可重建证据 |
|---|---|
| 连续圆角默认与正圆／胶囊例外 | `plico/tests/corner_defaults.rs`、renderer `corner_shape` 单测；普通控件与 serde 默认、显式零、精确圆弧 |
| Regular / Clear / Clarity 与明暗 tone | `plico/tests/materials.rs`、`plico-desktop/tests/materials.rs`，含主题主按钮文字对比度和禁用 fallback |
| 悬停／按压材质、原生焦点和无额外布局 | desktop `interactive_glass`、`shader_transition`，注入时钟、retarget、idle、reduced motion、外扩但不扩大命中 |
| 双层外阴影与内阴影、连续 caster | renderer scene tests、wgpu `continuous_shadows` / `shadows` / `inset_shadows`，CPU contour Gaussian oracle、0/0.5/1 平滑度与多 DPI |
| 大半径模糊与四方向 ScrollEdge | wgpu `backdrop_prefilter` / desktop `materials`：细纹理、CDF、跨层连续性、明暗示例，受 sigma 预算限制 |
| 滚动与分组合成层级 | desktop `scroll_clip`、wgpu `effects`：祖先矩形／圆角 mask、透明隔离层、cropped target、局部重绘 |
| 临时资源边界 | prefilter budget unit test、premultiplied/odd/thin GPU tests、移除释放、帧 payload/pass 统计，prefilter 不持有纹理缓存 |
| 场景预览与真实消费 | Gallery 的 mode/clarity/press 测试及 `effects-prefilter.json`；独立 Plicowarden 通过同一 Git revision 消费框架，应用回归由其 recipe runner 重建 |

已检查 Gallery 明／暗效果截图；生成物仅放 reports，不作为文档依赖。
此验收不声称验证了 macOS 原生呈现、系统级玻璃／壁纸、HDR、任意异形路径 blur
或完整应用 RSS；这些不由此处的 Linux GPU 像素与定型探针间接证明。
