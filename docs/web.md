# WASM / 浏览器宿主

Plico 现在可以在 wasm32-unknown-unknown 上编译并运行 gallery。plico-web-host 使用现有
plico_tree::TreeSource，默认使用 plico-wgpu，优先选择 WebGPU，无可用 adapter 时回退 WebGL2。
组件、身份、失效分类、Taffy、SVG 与 motion 共用原生实现；普通文字由浏览器 Canvas2D
测量和光栅化，作为缓存纹理交给同一套 wgpu 管线，没有另建 DOM widget API。

## 运行时选择

构建脚本分别为完整 Gallery 和组件预览生成 WebGPU 与 WebGL2 兼容包。WebGPU 包不启用
`wgpu/webgl`。组件预览使用 `--no-default-features --features component-previews`，
省去 Parley 的复杂文字分词词典。需要验证词边界或复杂文字换行时，使用完整 Gallery
或在预览构建中添加 `portable-dictionaries`。这项裁剪不影响桌面宿主。

## 运行 gallery

需要 Rust WASM target 和与 Cargo.lock 匹配的 wasm-bindgen CLI。目前锁定的版本为 0.2.129：

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
crates/plico-web-host/web/build.sh
python3 -m http.server 8080 --directory target/plico-web-host
```

打开 http://localhost:8080 。可用 `?renderer=webgl` 强制 WebGL2，
`?renderer=webgpu` 强制 WebGPU。显式指定的后端
不可用时会显示错误；默认 `auto` 会先检测 WebGPU adapter，再选择 WebGL2。build.sh 可以通过 WASM_BINDGEN 环境变量指定 CLI 路径。
生成的 WASM、JS、字体和 HTML 全部放在已忽略的 target/plico-web-host，不提交生成文件。
带 `?component=<slug>` 的页面只加载预览专用 WASM，独立打开 Gallery
时才加载完整应用。预览之间共享同一份可缓存的 WASM。
wgpu 路径使用浏览器可用的系统/CSS 字体，初始化前等待 document.fonts.ready。

只检查核心和浏览器目标：

```sh
cargo check -p plico --target wasm32-unknown-unknown
cargo check -p plico-web-host --features gallery --target wasm32-unknown-unknown
cargo clippy -p plico-web-host --features gallery --target wasm32-unknown-unknown -- -D warnings
```

不要对原生桌面应用执行整个 workspace 的 wasm all-targets 构建。CLI、原生窗口、
后台 std::thread 示例仍是原生目标。浏览器宿主直接使用
`plico-tree`，不依赖 `plico-desktop` 。

## 应用接入

`WebHost<S: BrowserSource>` 是可复用 Rust 宿主，支持 `TreeSource`：

- `WebHost::with_source(canvas, source, clock, BrowserBackend::Auto).await` 创建 wgpu 宿主；
  `WebGpu` / `WebGl` 可显式选择后端，需要默认启用的 `wgpu` feature。
- wgpu 使用 CSS/FontFace 加载字体，
  不通过 `load_font` 入口注册二进制字体。动态替换字体后需清理文字缓存并重新声明。
- frame(timestamp_ms, logical_width, logical_height, device_scale) 提交帧，
  返回是否还有动画需要继续调度。
- dispatch(timestamp_ms, UiEvent) 在分发输入前消费上一操作并刷新必要几何。
- pointer/key/wheel 提供 DOM 事件转换的基础实现。
- source 可用于 request_rebuild、访问应用与接入 ServiceView。

应用可用 wasm-bindgen 包装自己的 WebHost。可选 gallery feature 只是这种包装的示例，
不要求把业务应用接到 Gallery 类型上。

Gallery 和 split host 在启动时读取浏览器的减少动画偏好，并跟随其变化。滚轮的行单位按每行 16 CSS 像素换算，页单位按画布宽高换算。触控板像素滚动直接跟随输入，检测到刻度的鼠标滚轮复用 Rust 平滑滚动。

浏览器宿主通过 VirtualClock 注入 performance/rAF 时间。时间倒退时钳位到已观察时间，
避免同一帧的 rAF 时间戳稍早于输入事件时间导致失败。核心 SystemClock 和后端性能/
motion 时钟使用 web-time；原生目标上的 Instant 类型保持为标准库实现。

rAF 请求合并：多个输入、resize 或 plico-wake DOM 通知只安排一个待执行回调，
有动画时连续采样，静止后停止。CSS 尺寸用于布局和输入，高 DPI 使用独立物理画布尺寸。
WebHost 的主线程服务唤醒发出 plico-wake，JS 宿主监听它并安排 rAF；
服务完成队列仍通过 Source::poll_async 消费。此入口未实现 WASM 多线程 worker 的跨线程唤醒。

## 当前范围

Gallery 已在 Chrome WebGL2（SwiftShader 软件实现）中运行；
1×/2× 的计数、主题、文本输入、2048、虚拟滚动、布局动画、resize 和空闲调度
交互检查通过；自动 WebGPU 检测在无 adapter 时回退 WebGL2。隔离层的高斯模糊
在无 compute 的 WebGL2 上走渲染管线回退（全屏三角形执行同一分离卷积），
Glass 页的模糊与移动背景交互在 WebGL2 上实测通过；CPU path/clip 光栅缓存
按视口求交分配，超出屏幕的大几何不再触发 64 MiB 分配上限。
这不是硬件 GPU、所有浏览器或移动设备兼容性的证明。Canvas 文字的段落和位图
缓存分别限制为 256 项/约 8 MiB 与 256 项/32 MiB；这是缓存自有数据预算，
不包括宿主保留的段落、GPU 纹理和浏览器内部开销。插入光标位置按需测量，避免
布局时对长行的每个前缀都重新整形。

浏览器宿主通过同一套 wgpu 路径绘制经过校验的 WGSL effect，包括动画、背景采样和 Liquid Glass。
WebGL2 通过 uniform 获取背景纹理的 mip 上限，避免 GLSL ES 3.00 不支持的层数查询。
浏览器 GPU 对着色器的后端校验仍受设备与驱动支持范围限制。

这是 Canvas 宿主的第一版，以下能力没有宣称完成：

- 新 wgpu 路径暂不支持 rich text spans、双向文字编辑、positioned glyph runs
  或自定义 widget 的字形绘制（如 editor/terminal）；普通段落支持换行、基础省略、
  对齐和 LTR 选区几何。
- 画布支持普通按键、基础字符输入和浏览器纯文本剪贴板事件。输入框复用 Rust 编辑选区，
  粘贴可以一次替换选中的多字符文本。Gallery 的 DOM 输入框跟随 Rust 光标，转发 IME 组字、提交和取消。
  Linux Chrome + Fcitx5 拼音已验证候选词提交。分离式插件协议的文本输入、移动软键盘和原生无障碍 DOM 映射仍待验证或接入。
- 浏览器下载、文件选择、多窗口等平台服务未接入。ServiceView 可复用，
  具体网络/任务服务需使用浏览器异步 API，不能直接复制原生线程服务。
- 不在浏览器中执行原生 dylib 热重载；当前修改后重建 WASM 并刷新页面。
  WASM 模块替换和状态恢复尚未接入 CLI。

## 可重复浏览器验证

在已启动上述 HTTP server、安装 Playwright 和浏览器后运行：

```sh
bun tests/bun/browser-gallery-smoke.cjs http://127.0.0.1:8080/
```

可用 CHROMIUM_PATH 指定已有 Chromium。脚本强制 WebGL2，检查画布指针和键盘输入、
视频播放、跳转和重新挂载。也可从仓库根目录运行 `bun run test:browser-gallery` 自动构建和启动测试服务器。
本机 Chromium 的 WebGL2 软件渲染验证通过，不代表跨浏览器/移动设备的完整兼容证明。

## 保存 Rust UI 后在原页面查看改动

准备好 wasm32-unknown-unknown 目标和匹配 Cargo.lock 的 wasm-bindgen CLI 后，从仓库根目录运行：

```sh
bash crates/plico-web-host/web/build-split.sh --dev
```

打开终端打印的本机地址，点击 Increment，再修改 `apps/web-demo/src/lib.rs` 里的标题。保存后浏览器会替换计数器的 WASM 模块，保留计数、画布和后台服务。编译失败时预览会展开 Rust 诊断，包括文件、行号和代码片段。可以选中复制或收起诊断，继续操作旧界面。修正并保存即可恢复。可通过 `PORT` 选择其他端口。

开发服务器监听 `apps/web-demo/src/`，使用增量编译，单独将 guest 包的开发优化级别设为 0。首次启动会构建宿主和 guest 依赖。修改宿主、协议依赖或构建配置后需重新运行命令。完整 Gallery 使用独立的浏览器构建流程。

## Split host 的异步初始化

删除旧 Vello 路径后，split host 同样通过 wgpu 创建 Canvas surface：

```js
await init();
await document.fonts.ready;
const host = await SplitHost.create(canvas, renderModule);
```

`create` 返回 Promise，替代旧同步 `new SplitHost(...)`。字体使用浏览器系统字体
或应用自己的 CSS/FontFace；示例不再把 TTF 交给旧的 Parley 字体加载入口。
`gallery` 和 `split` features 均会启用 `wgpu`；WASM 无默认 feature 的构建只提供空壳，
不导出 Canvas host。Linux CI 对 gallery/split 组合做 WASM Clippy；浏览器交互
测试保留为本地按需验证，不加入常规 CI。

计数器的三个 UI 版本都是可由浏览器直接实例化的 WASM。宿主和 UI 使用
`web-demo::protocol` 的 rkyv 请求和帧，交换上限为每方向 1 MiB。ABI 18 用带稳定 ID 的控件声明和文本增量，浏览器宿主通过 `plico-tree` 布局、绘制和分发输入。
宿主保留画布、服务和 checkpoint，兼容模块接续计数，无法读取旧 checkpoint
的模块报告重置原因。模块调用失败或返回无效树时，当前 UI 继续处理输入。
`SplitHost.stats()` 和 `semantics()` 按需生成 JSON，供调试和测试读取。

在仓库根目录运行 `bash crates/plico-web-host/web/build-split.sh`，按脚本提示启动
HTTP 服务，随后用已安装 Playwright 的 Node 运行
`node crates/plico-web-host/web/split-smoke.cjs`。可用 `CHROMIUM_PATH`
指定浏览器，`PLICO_SPLIT_URL` 指定服务地址。

同一构建目录可供 Wasmtime 验证，运行
`cargo run --locked -p web-demo --features native-probe --example counter_session -- target/plico-web-host-split`
会依次加载三个模块，检查点击计数、恢复计数和显式重置。


计数器在首次加载、模块切换或上帧版本不匹配时回传完整组件树。宿主在常规输入中
带回最近接收的版本号。节点结构、样式和其他属性一致时，模块只回传普通文字的
变更位置和内容。宿主验证整批目标后才更新文字。这个路径减少模块间复制和宿主
解码，模块内仍会运行声明并比较树。


Gallery 和分离宿主共用指针、焦点和滚轮事件绑定。滚轮行增量沿用 Plico 的离散滚动动画，
页增量按画布对应轴的 CSS 尺寸换算。两个宿主都在连续动画期间请求下一帧；
滚动条等待淡出等延时工作由定时器唤醒，期间发生输入会立即请求一帧。
