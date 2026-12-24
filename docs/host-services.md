# 宿主服务与 UI

`main.rs` 创建 actor、网络客户端或任务执行器，UI 通过类型化消息和展示快照使用它们。所有调用是静态 Rust 调用，不加载动态模块。`plico dev` 重编译后重启整个应用，包括服务；需要恢复的业务数据由应用正常保存。

使用类型化快照和命令的应用直接依赖 `plico-app-host`。只依赖 `plico-desktop` 的应用可以开启
`app-host` feature，从 `plico_desktop` 导入相同的类型和 `tasks` 模块。
普通 `TreeView`、剪贴板、系统对话框等 `DesktopServices` 能力无需开启这个 feature。

```sh
cargo run -p services-demo
cargo plico dev apps/services-demo
```

示例点击 Start task 后，后台 worker 分步推进，完成时唤醒 UI。Cancel task 通过消息取消工作。服务层不借用 UI 状态，不阻塞 UI 线程。

```rust,ignore
use plico_app_host::{Services, TreeServiceApp};

impl TreeServiceApp for Application {
    type Snapshot = TaskSnapshot;
    type Command = TaskCommand;
    fn show(&mut self, ui: &mut Ui<'_>, services: &mut Services<TaskSnapshot, TaskCommand>) {
        if button("Start task").show(ui).clicked() {
            services.send(TaskCommand::Start);
        }
    }
}
```

`TreeServiceApp` 可以使用普通 Rust 快照和命令类型。服务对象可以持有 SDK 客户端、channel 和线程。拆分式 WASM 自行定义需要序列化的值协议。

| HostService 方法 | 职责 |
|---|---|
| snapshot() | 提供展示数据 |
| snapshot_revision() | 可选版本号；避免无变化时重建快照 |
| send(command) | 快速投递消息；IO 留给 worker/executor |
| poll() | 消费完成结果，报告快照变化 |
| set_wake_callback(wake) | 异步完成后唤醒事件循环 |

读取大快照并发送消息时，`snapshot_shared()` 返回本地 Arc，避免深拷贝。快照替换不影响旧读句柄。`TreeServiceView` 负责快照更新、命令投递和唤醒。可将 `TreeServiceView::new(app, service)` 传给下面的桌面入口。

Future 任务使用 `plico_app_host::tasks::Task` / `TaskService` 和调用方执行器，暴露 Idle、Pending、Ready(Result)、Cancelled 等状态。原生阻塞工作可使用 `plico_platform::background::Worker`，保留 worker-local 模型或客户端，支持替换请求、过期结果过滤和合并唤醒。取消是合作式的，不代表已发出的网络请求或磁盘操作已撤销。

预览时通过 `PreviewScenario` 的工厂构造假服务或固定结果，不必加载真实模型、重新登录或调用付费 API。详见[场景预览](preview.md)。

## 按需注册桌面服务

使用 `plico-desktop` 时，`run_tree`、`run_source` 和 `run_windows` 自动使用 `DesktopServices::full()`。默认 feature 为 `wgpu`、`clipboard` 和 `open-url`。如需系统对话框和通知，在应用的依赖声明中启用它们即可。

```toml
[dependencies]
plico-desktop = { path = "../plico/crates/plico-desktop", features = ["dialogs", "notifications"] }
```

Cargo 会合并依赖启用的 feature。要严格限定某个事件循环可以使用的服务，从 `DesktopServices::new()` 开始显式选择，或从包含系统偏好和辅助技术的 `interactive()` 开始。以下示例只添加剪贴板和对话框。

```rust,ignore
use plico_desktop::{DesktopServices, run_tree_with_services};

let services = DesktopServices::interactive().clipboard().dialogs();
run_tree_with_services(app, options, services)?;
```

自定义帧源用 `services.run_source(source, options)`，多窗口用 `services.run_windows(windows, loop_options)`。后续创建的窗口和从托盘恢复的窗口使用同一组注册。未注册的请求由扩展处理或返回 `Unsupported`。

| 注册方法 | 作用 |
| --- | --- |
| `accessibility()` | 发布语义树并处理辅助技术操作 |
| `system_preferences()` | 订阅主题、对比度和减弱动态效果等偏好，Windows 由窗口指标提供 |
| `clipboard()` | 剪贴板请求和键盘复制、剪切、粘贴 |
| `dialogs()` | 打开、保存、选择目录及消息对话框 |
| `context_menus()` | 内置右键菜单，已注册扩展优先处理 |
| `open_url()` | 检查外部 URL 并交给系统打开 |
| `notifications()` | 系统通知 |
| `drag_previews()` | 拖动时的图片或窗口内容预览 |
| `display_idle()` | Linux 合成器不支持阻止息屏时的 Portal 回退 |

注册仅安装函数指针。启用 `file-watch`、`single-instance`、`global-hotkeys`、`desktop-integration` 或各平台 WebView 后，应用仍须显式创建监听器、获取实例锁、绑定快捷键、配置托盘或挂载网页。`desktop-integration` 包含可操作通知，会同时启用 `notifications`。

Linux 下运行 `python3 scripts/check-desktop-services.py` 可构建独立的 Release 消费端，检查各服务的入口符号并打印 strip 后体积。需要 GNU nm 和 strip。体积受工具链和依赖版本影响，检查以服务入口是否出现为准。

### 按需编译依赖

Cargo feature 决定哪些实现会参与编译。启动时的服务注册决定实际使用哪些实现。默认的 `wgpu` 包含 `wgpu-core` 和 `linux-dbus`。一般桌面应用建议保留默认配置。

如果部署环境只运行 Wayland，可在 `plico-desktop` 依赖上设置 `default-features = false, features = ["wayland", "linux-dbus"]`。此时可用 `DesktopServices::interactive().clipboard()` 显式选择 Wayland 原生剪贴板，不编译 X11 驱动和备用剪贴板库。仅运行 X11 时将 `wayland` 换为 `x11`，需要剪贴板则添加 `clipboard`。两种配置都保留 Vulkan 和桌面总线服务。需要在不同桌面之间切换时保留默认配置。启用 `recording`、`gles` 或 `linux-webview` 会通过 `wgpu` 重新引入两个驱动。

在不使用 Linux 桌面总线的专用设备上，可在 `plico-desktop` 依赖中设置 `default-features = false, features = ["wgpu-core"]`。这仍然使用 Vulkan，支持 X11 和 Wayland。Linux 上将没有 AT-SPI 无障碍桥、系统偏好订阅、通知、文件选择门户和门户防休眠。文件选择仍可尝试 GTK。`interactive()` 和 `full()` 仅注册已编译的服务。`desktop-integration` 会重新启用总线依赖。其他依赖如果启用了 `wgpu`，Cargo 也会合并这些功能。

普通 JPEG 解码与缩略图默认可用。大量显示 JPEG 封面的应用可为 `plico-desktop` 或 `plico-renderer` 启用 `jpeg-thumbnails`，通过缩放 IDCT 减少大图解码耗时和中间像素内存。

### 仅使用系统排版

Linux、Windows 和 macOS 上，内容可控的小程序可以显式关闭普通段落的自动回退。

```rust,ignore
let services = DesktopServices::new().native_text_only();
run_tree_with_services(app, options, services)?;
```

系统字体引擎不可用或段落无法排版时，窗口运行函数会返回错误。例如，带换行的省略文本需要回退。展示用户输入或富文本的应用建议保留默认策略。密码明文显示等显式请求仍使用便携排版，详见[文字服务](native-text.md#requiring-native-layout-for-desktop-windows)。
