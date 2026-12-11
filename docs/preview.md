# 场景预览与开发循环

默认开发路径是静态编译、自动重启与确定性离屏截图。桌面动态库加载、stabby ABI、模块状态迁移和对应 feature 已移除。重启会重建应用；需要保留的数据由应用正常持久化。

```sh
cargo plico dev apps/gallery
cargo plico capture apps/gallery --scenario apps/gallery/scenarios/controls.json --output reports/controls.png
cargo plico capture apps/gallery --scenario apps/gallery/scenarios/controls.json --output reports/controls.png --watch
```

`dev` 监听源码，编译成功后关闭旧进程并启动新程序。编译失败保留旧程序。Ctrl+C 清理子进程。构建和正常 `cargo run` 使用相同默认 features，不再构建 UI 动态库。CLI 仍通过 PATH 中的 Cargo，沿用 mbx 等包装器。

`capture` 运行应用自己的普通可执行文件，传入 `--scenario <绝对路径> --capture <绝对路径>`。应用需要实现这两个参数；`plico new` 模板和 gallery 已实现。任意应用不一定能截图，未实现该参数的应用应由自身参数解析器报错。`--watch` 会在源文件或场景文件改变后重新生成截图；只有场景 JSON 改动时复用已编译程序，不调用 Cargo。输出宜放在忽略的 `reports/`；生成的目标截图不会触发重新构建。

直接运行 `plico dev <应用目录> -- --scenario ... --capture ...` 时，这两个路径相对于应用目录解析。原生模式下，修改 WGSL shader 或 Fluent 翻译文件（`.ftl`）也会触发增量构建。原生预览按上一次成功构建的依赖过滤其他 workspace 成员的编辑。跨成员的 `include_str!` 和 `include_bytes!` 资源由 Cargo 的依赖文件识别。Linux 在注册监听前跳过构建目录。

## 保留窗口的 Rust UI 热重载

安装编译目标后，在 Plico 根目录运行阅读器，将最后一个参数换成实际 PNG 的绝对路径。

```sh
rustup target add wasm32-unknown-unknown
cargo plico dev benchmarks/wasm-ui --wasm -- /absolute/path/to/page.png
```

点击 **Analyze image**，然后修改阅读器的 `src/tree.rs`。CLI 会编译 guest 并原子替换模块。宿主在后台准备新版，窗口、图片资源和正在执行的任务继续使用同一进程。guest 的局部状态会随实例重建；需要跨版本保留的值由宿主持有。

接入应用时，在同一 Cargo package 声明宿主和 guest 两个 bin，配置要监听的源码。路径相对于 package 根目录，可列文件或目录。

```toml
[package.metadata.plico.wasm]
host = "reader-host"
guest = "reader-ui"
features = ["reader-service", "tree-patch"]
host-features = ["wasm-host"]
watch = ["src/ui.rs", "src/tree.rs", "src/service.rs", "src/bin/guest.rs"]
```

`features` 用于两次构建。guest 关闭默认 features；宿主保留默认 features，再加上 `host-features`。宿主从 `PLICO_WASM_MODULE` 读取模块路径。guest 用 `plico_wasm::export_ui!` 导出约定版本、缓冲区容量和处理函数；宿主通过 `Module::load` 校验并实例化，`Module::call` 返回借用的响应字节。双方使用 rkyv 的小端、32 位相对偏移和 unaligned 格式。处理函数接收已校验的归档引用；宿主用 `rkyv::access` 原地读取返回字段。借用只在下一次调用之前有效。`Reloads::watch` 在后台加载候选实例，并唤醒宿主应用更新。修改宿主代码、协议或 Cargo 配置后重启开发命令。

发布时编译相同的 Rust UI 并直接调用，应用把 `plico-wasm/host` 放在可选的开发 feature 中。当前模块接口用于受信任的本地开发代码。加载外部插件的产品还需要定义服务权限、执行和内存预算、出错恢复及协议兼容策略。

## JSON 场景

```json
{
  "version": 1,
  "viewport": { "width": 1120, "height": 820, "scale": 1.0 },
  "state": { "count": 4 },
  "steps": [
    { "after_ms": 0, "command": { "action": "click", "role": "button", "label": "Increment" } }
  ],
  "time_ms": 200
}
```

`state` 是应用定义的类型，可以是 App 本身，也可以是构造 App 的专用配置。应用的普通运行接口不再要求 App 实现 Serialize/Deserialize。只有预览配置需要反序列化；线程、SDK、密钥等不放入场景。

`steps` 使用 `plico_renderer::testing::Command`，包括 click、focus、set_value、text、key、key_event、pointer_move、pointer_leave。`after_ms` 在该步前推进虚拟时钟；`time_ms` 在最后一步后再推进一次，不睡眠、不模拟中间 vsync 帧。动画需要逐帧采样时，使用多个步骤或 Rust 测试驱动器。重复 label 必须指定 occurrence，找不到目标会报错。

```rust,ignore
let scenario = plico_desktop::PreviewScenario::<PreviewConfig>::load(path)?;
let frame = scenario.render_tree(MyApp::from_preview)?;
frame.write_png(output)?;
```

工厂可注入静态服务结果，避开网络、模型加载和真实账单。框架不猜测应用的异步完成条件，也不自动序列化宿主资源。资源路径由应用工厂解释；建议相对于工程目录或由工厂显式解析为场景相对路径。时钟能保证 UI 逻辑时间可重复，但跨机器的字体、文字栅格器和 GPU 驱动仍可能产生像素差异。

目前正式支持 JSON；尚未引入 RON。离屏预览使用 wgpu 渲染布局、文字和 WGSL 效果。真实窗口继续用于验证输入、剪贴板、IME、系统窗口行为与 GPU 显示。

浏览器的 host/UI 拆分路径继续使用现有值协议与检查点。`plico-dev` 当前仍承载 App、服务、Task 和 WASM 值协议，包名暂不随本次迁移更改。

## 程序化录制

`plico record` 重放同一个 `PreviewScenario`，在虚拟时钟上以固定帧率离屏采样。
场景的 `after_ms` 决定精确的输入时刻，最后一步后的 `time_ms` 决定尾部停留时间。
分辨率和 DPI 由 `viewport` 控制，采样范围包括终态。录制复用一个 GPU 和文字会话。

### Bun 脚本并行等待

脚本式离屏录制使用同一个虚拟时钟。`Promise.all` 可以同时等待多个目标，
每个等待在对应的终态帧写入后完成。等待期间依然按输出 FPS 录下每一帧。

```ts
await recordMp4(ui, { output: "reports/buttons.mp4", fps: 60 }, async (recorder) => {
  ui.hover("Standard");
  await recorder.hold(65);
  ui.hover("Primary");
  await Promise.all([
    recorder.waitForMotion({ target: { role: "button", label: "Standard" } }),
    recorder.waitForMotion({ target: { role: "button", label: "Primary" } }),
  ]);
  await recorder.hold(250);
});
```

```sh
bun run --cwd apps/gallery-bun-tests build:gpu
bun scripts/record-gallery-motion.ts reports/buttons.mp4
```

`recordFrames` 可以接入其他帧输出。Gallery 的 `recordMp4` 使用 GPU 测试插件采样并调用 FFmpeg。
`waitForMotion` 用角色、标签和可选的 `occurrence` 固定目标身份，观察新树中目标及其子树上申请动画帧的声明和绘制，例如按钮背景、弹层和图片过渡。
同一目标被重新设定时继续等它落位，目标退出 retained tree 后完成。
如果关闭操作会立即从语义树隐藏目标，先取得等待 Promise，再触发关闭并 `await` 它。
无关的背景刷新和自主 shader 循环不会阻塞等待。目标内部持续申请动画帧时会触发超时。
`timeoutMs` 默认 5000，按虚拟时间在帧边界检查。宿主异步任务应另行等待。

### JSON 场景录制

```sh
cargo plico record apps/gallery \
  --scenario apps/gallery/scenarios/liquid-recording.json \
  --output reports/liquid-glass.mp4 --fps 60
```

MP4 输出依赖 PATH 中带 `libx264` 的 FFmpeg。`--fps` 默认 60，支持 1 到 120。
Gallery 与 `plico new` 的应用模板已接入 `--scenario`、`--record`、`--fps` 参数。
脚本或编码失败时保留已有输出。视频使用 H.264 与 4:2:0，奇数像素边缘补一列或一行。

场景可用 `"record_from_ms": 9683` 从虚拟时间 9.683 秒之后的第一个采样帧开始输出。此前帧仍按正常节奏执行输入、布局和动画，只跳过 GPU 像素读回与编码。录制终点仍是步骤间隔之和加 `time_ms`。此设置不影响 PNG 截图。

连续采样得到相同且可安全缓存的场景时，录制器复用上一帧像素，保留原定帧率和时长。

场景 JSON 可选 `"motion_blur": {"samples": 8, "shutter": 180}`。离线录制会在每个帧时刻之前的半个帧间隔内按顺序绘制 8 个子帧，按预乘 RGBA 取平均；输入仍按脚本时刻执行。支持 0–64 个样本和 0–360 度快门，角度为 0 时使用 180 度。0 或 1 个样本只绘制一次，每帧成本随样本数增加。

Rust 测试可以用 `PreviewScenario::record_tree_frames` 接收每帧的虚拟时间和原始 RGBA，
直接断言关键帧，或交给自定义编码器。这个接口不需要 FFmpeg。无窗口的录制覆盖 Plico
绘制内容，原生系统菜单等窗口宿主表面仍由真实窗口测试覆盖。带语义断言的 `RecipePlan`
仍从自己的入口执行，`plico record` 接收 PreviewScenario 格式。

## 真实窗口诊断录制

真实窗口录制由默认关闭的 `plico-desktop/recording` feature 提供。Stillroom 通过自身的
`recording` feature 启用它。启动时设置 `PLICO_RECORD_DIR`，聚焦窗口后按
**Ctrl+Shift+F9** 开始，再按一次结束。每次录制在输出目录内创建独立子目录。

```sh
PLICO_RECORD_DIR=reports/recordings PLICO_RECORD_MP4=1 \
PLICO_PROFILE=trace PLICO_TELEMETRY_FILE=reports/live-frames.json \
cargo run --locked -p stillroom --features recording,video
```

- `frame-*.png` 保存窗口内容的物理像素。`frames.json` 记录每张图的实际采样时间、
  UI 构建、场景生成和提交耗时。`telemetry_frame_id` 可关联同次运行的 `redraw.cpu`
  事件。正常退出应用后，`PLICO_TELEMETRY_FILE` 写出完整性能日志。
- `PLICO_RECORD_MP4=1` 在停止后根据采样时间生成可变帧率 MP4，需要 PATH 上带
  `libx264` 的 FFmpeg。PNG 和时间戳无需 FFmpeg。原生标题栏和系统弹窗位于窗口
  内容之外。
- 录制复用渲染器的留存画面。静止窗口记录起始帧，视频按实际时间保留静止区间。
  PNG 写入与编码在后台运行，写入跟不上时 `dropped_busy` 和帧号间隔会标记缺帧。
  最多请求 600 张图，关闭窗口或改变窗口像素尺寸也会结束该次录制。

## wgpu 离屏预览

`plico-desktop/wgpu` 提供 `capture` 与 `PreviewScenario`，桌面实时绘制与离屏预览都使用 wgpu。

```rust,ignore
let frame = scenario.render_tree(gallery::retained_gallery::ScenarioState::gallery)?;
frame.write_png(output)?;
```

低层 frame source 使用 `capture(&mut source, CaptureOptions::new(width, height))`，原生 widget source 可用
`render_source`。声明、脚本事件几何和最终绘制复用同一套文字服务。

Gallery 的截图、录制和交互窗口共用同一套 Tree 界面。应用可以调用
`RetainedGallery::scenario_state()`，把当前页面、显示偏好和支持的演示设置序列化为
`ScenarioState`。用 `ScenarioState::gallery()` 恢复时会创建新的界面实例。发布频道、着色器的
暂停状态和曝光值可随场景保存。

已有场景可以直接运行：

```sh
mkdir -p reports
cargo run --locked -p gallery --no-default-features --features wgpu -- \
  --scenario apps/gallery/scenarios/controls.json \
  --capture reports/gallery-wgpu.png
```

加 `--frames N` 可重复渲染。`--frame-budget` 打印最后一帧的
prepare/upload/encode/submit/wait/GPU、instance、draw 与上传字节。
`PLICO_GPU_TIMER=1` 请求 timestamp query。两者只用于本机测量，字段含义见
[性能](performance.md)。

本机已实际生成并检查 Controls 截图，配置计数 4 加一次脚本点击后显示 5。
GPU 测试验证 1.5× DPI 的重复像素、脚本点击与虚拟时钟 210ms；另验证 capture
保持预乘 RGBA，而 PNG 写出为直通 alpha。此前 Skia 配置的七项 capture／preview
回归通过。生成图仍属本地产物，不提交到仓库。

额外的 wgpu GPU 测试覆盖 hosted image canvas 的 1.25× 预览；Windows 仅验证
交叉编译，尚无 Windows 实机截图结论。

## 指针与视觉效果

指针坐标采用窗口逻辑像素，与鼠标事件一致，不乘 device scale。
`pointer_move` 更新 hover 和组件中的 `cx.pointer_position()`，`pointer_leave` 清除它。
非有限坐标会被拒绝；修改 JSON 后可重复渲染，无需真实移动系统鼠标。

```json
{
  "version": 1,
  "viewport": { "width": 1120, "height": 820, "scale": 1.0 },
  "state": { "black_hole": true },
  "steps": [
    { "command": { "action": "pointer_move", "x": 675, "y": 480 } }
  ],
  "time_ms": 1200
}
```

Gallery 的完整场景为 `apps/gallery/scenarios/black-hole.json`。
`state` 仍是应用定义的预览配置；它不是自动写入任意运行中 Rust 字段的反射接口。
真实窗口的外部 IPC 与运行时状态路径写入尚未实现。

## 编译一次，运行多个 recipe

实验已比较独立进程串行/并行、单进程独立 renderer、单进程共享 renderer 和仅语义断言。
Warden 七个场景的五轮测量及隔离检查见 [Recipe 批处理实验](experiments/recipe-batching.md)。
当前保留现有 JSON `state + steps + time_ms`，不引入新的场景 DSL。

框架提供 `CaptureSession` 复用后端资源。每次 `render_tree_in` 仍调用工厂创建全新 App，
重置 Source、文字上下文、输入状态和虚拟时钟；不沿用上一场景的 UI 状态。

```rust,ignore
let mut session = plico_desktop::CaptureSession::default();
for (scenario_path, output_path) in recipes {
    let scenario = plico_desktop::PreviewScenario::<PreviewConfig>::load(scenario_path)?;
    scenario.render_tree_in(&mut session, MyApp::from_preview)?
        .write_png(output_path)?;
}
```

`CaptureSession` 可用于单帧捕获、连续导出及脚本预览，统一复用 wgpu 资源。
自定义帧源可使用 `render_source_in`。批处理回归测试使用 wgpu。通用 `plico capture` 尚未增加批处理参数，
实验命令位于独立 [Plicowarden](plicowarden.md) 的 `recipe_probe` example。

新树应用使用 `PreviewScenario::render_tree`，按虚拟时钟重放 `steps` 后再截图。

## TypeScript 测试计划

需要 import 公共状态、组合交互、步骤中间断言和多个截图点时，可使用
[TypeScript recipe 开发循环](recipes.md)。TS 生成独立的 `RecipePlan<S>`，
由应用的普通 Rust executable 执行；已有 PreviewScenario 和 capture 命令不变。

```sh
cd ../plicowarden
python3 scripts/run-recipes.py
python3 scripts/run-recipes.py --no-build
```

当前应用命令位于独立 Plicowarden 仓库，已接通其合成 fixture；其他应用可使用
`plico_desktop::recipe::RecipePlan::run` 接自己的工厂和 typed 服务事件处理函数。

### 按压中间状态

`{"action":"pointer_down","x":340,"y":390}` 与对应的 `pointer_up` 分开派发主指针输入，
可以在两步之间用虚拟时间截取 pressed 状态。`pointer_move` 保留活动控件／滑杆／滚动条捕获。
坐标以窗口逻辑像素表示，非有限坐标拒绝。业务激活仍可用语义 `click`；按压截图不需要提前触发激活。
可参考 Gallery 的 `effects-glass-hover.json` 和 `effects-glass-pressed.json`。
