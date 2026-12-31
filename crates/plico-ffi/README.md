# plico-ffi

通过 C ABI 在其他语言中实现组件。应用持有节点、状态、命中测试和交互逻辑。库提供 Taffy 布局、wgpu 绘制和 Plico 的原生窗口驱动。它独立于 Tree、桌面 Shell、设计系统和脚本 VM。

[include/plico.h](include/plico.h) 是 v1 调用契约。函数只接收标量或指针，结构体通过指针传递。除版本和错误查询外，入口名带 `_v1`。调用前检查 `plico_abi_version() >= PLICO_ABI_V1`。不兼容的记录布局或函数签名应使用新版本的入口。

## 构建 Linux SDK

在 Plico 工作区根目录运行以下命令。使用和原生 Plico 应用相同的系统开发库及 Vulkan 环境。

```sh
mise run build:ffi
mise run test:ffi
```

第一条命令在 Cargo 目标目录下生成可移动的 `plico-ffi/`，默认是 `target/plico-ffi/`。目录包含头文件、Release 动态库和静态库、pkg-config 元数据、示例及许可证。第二条命令还会验证动态、静态两种链接方式，运行 GPU、布局和窗口测试。需要 C11、C++17 编译器、binutils、pkg-config、Xvfb、xauth、xdotool 和可用的 Vulkan 驱动。无独显的 Linux 机器可以使用 Mesa Lavapipe。

单独运行 `cargo build --locked --release -p plico-ffi` 也能得到这两种库。普通 Rust 应用无需依赖本 crate。

## 在其他项目中使用

以下命令从已生成的 SDK 编译示例。可以把整个目录移到另一台 ABI 和系统库兼容的 Linux 机器上，消费端无需安装 Rust。把 `sdk` 设为该目录的绝对路径。

```sh
sdk="$PWD/target/plico-ffi"
export PKG_CONFIG_PATH="$sdk/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"

cc -std=c11 "$sdk/examples/window.c" $(pkg-config --cflags --libs plico-ffi) \
    -Wl,-rpath,"$sdk/lib" -o window
./window

cc -std=c11 "$sdk/examples/offscreen.c" $(pkg-config --cflags plico-ffi) \
    "$sdk/lib/libplico_ffi.a" $(pkg-config --variable=native_libs plico-ffi) -o offscreen
./offscreen
```

静态示例显式指定归档文件，以便同一目录存在两种库时仍选中 `.a`。系统库依然按平台链接。构建脚本从 rustc 提取本次构建所需的库和顺序。分发动态库时可按应用目录结构设置相对 `$ORIGIN` 运行路径。SDK 和应用不要混用两份 Plico 动态库或把句柄跨库传递。

| 示例 | 验证内容 |
| --- | --- |
| [window.c](examples/window.c) | 在 C 中组合开关。点击或按空格切换，Esc 退出，动画结束后按事件唤醒 |
| [offscreen.c](examples/offscreen.c) | 原生文字测量、Taffy 布局缓存、裁剪、WGSL、RGBA 像素回读 |
| [passes.c](examples/passes.c) | wgpu 存储缓冲区、计算、渲染到纹理、合成和像素验证。加 `-DWINDOW_TEST` 可验证窗口共享设备 |
| [deox](examples/deox/src/main.dx) | 可选。DeoX 直接从头文件导入类型和函数，绘制矩形并核对像素 |
| [window.dx](examples/deox/src/window.dx) | 可选。DeoX 在原生窗口中计算布局、绘制、响应点击和缩放，按任意键退出 |

已安装 DeoX 时，在上述 pkg-config 环境中运行以下命令。

```sh
deox build "$sdk/examples/deox/src/main.dx" -o deox-ffi
LD_LIBRARY_PATH="$sdk/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ./deox-ffi
deox build "$sdk/examples/deox/src/window.dx" -o deox-window
LD_LIBRARY_PATH="$sdk/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ./deox-window
```

## 调用模型

1. 每个布局上下文持有一棵 Taffy 树。按父节点在前的顺序填充 `PlicoNode[]`，一次调用 `plico_layout_compute_v1` 得到窗口逻辑坐标。支持 Flex、等分列 Grid、绝对定位和尺寸约束。需要固有尺寸的叶子设置非零 `measure_revision`，在内容、字号、缩放或测量逻辑变化时更新它。稳定的拓扑会复用节点和未失效的测量。
2. 用 `plico_gpu_create_v1` 创建上下文。原生文字、路径、RGBA、SVG 和 WGSL 资源由句柄引用。用 `PlicoDraw[]` 批量提交场景。窗口使用帧回调提供的比例。离屏读取时传物理像素尺寸和能容纳 `width * height * 4` 字节的输出空间。读回会等待 GPU 完成。
3. 自定义 wgpu 管线可在 `plico_gpu_execute_v1` 中批量执行计算和渲染。v1 支持 group 0 连续绑定、uniform/storage 缓冲区、线性采样器、RGBA8Unorm 纹理和三角形列表。入口与约束见头文件。渲染结果用 `PLICO_TEXTURE` 直接合成。纹理更新后重新提交引用该纹理的场景。无需每帧回读像素。
4. 在平台主线程调用 `plico_window_run_v1`，每个进程同时运行一个顶层窗口。Linux 根据 `WAYLAND_DISPLAY` 或 `WAYLAND_SOCKET` 选择 Wayland，否则使用 X11。Win32 和 AppKit 使用相应平台驱动。事件回调处理输入并按需返回 `PLICO_REDRAW`。帧回调写入下一帧延时，默认休眠，零表示继续动画。后台线程仅通过 `plico_window_command_v1` 唤醒或控制窗口。
5. 窗口模式下需要自定义计算或渲染 pass 时设置 `PLICO_DIRECT_GPU`，在首帧创建取决于设备的资源。离屏和窗口分别使用上下文。设备重置和窗口退出会释放设备资源，此时旧句柄失效。普通绘制和 WGSL 效果无需开启该标志。

## 所有权和错误

- 调用方负责所有输入和输出缓冲区，输入在本次调用期间保持不变，输出独占。字符串使用 UTF-8 指针和字节长度。窗口配置、回调和用户指针须在事件循环返回前保持有效。只在回调期间使用事件和帧指针，按需复制内容。
- 句柄属于创建线程。测量回调可使用另一个布局或 GPU 上下文，同一布局不可重入。窗口运行时不可销毁它的 GPU 上下文。
- 资源可以在场景提交后释放。已提交的场景会保留它依赖的数据。资源句柄无法继续用于新命令。销毁上下文也会回收未释放的资源。
- 状态码为零表示成功。失败后用 `plico_last_error()` 读取线程局部诊断。下一次失败或线程退出前复制所需信息。禁止跨 ABI 抛出异常、展开栈或 longjmp。无效指针和不足的实际分配空间仍由调用方负责。
