# Crate 命名与迁移

框架 package 放在 `crates/`，完整示例应用放在 `apps/`。后端按实际实现命名，
宿主与可加载示例分开。框架库使用 `plico-` 前缀，`apps/` 的应用 package 和
默认可执行文件使用目录名，不带此前缀：`gallery`、`backend-settings`、`launcher`、
`services-demo`、`terminal`、`web-demo`、`lvgl-esp32p4`。

终端控件库位于 `crates/plico-terminal`，package 为 `plico-terminal`，Rust 导入为
`plico_terminal`；终端应用使用 `cargo run -p terminal`，库测试使用
`cargo test -p plico-terminal --lib`。

已有后端迁移关系：

| 旧 package / Rust 名称 | 新 package / Rust 名称 | 目录 |
| --- | --- | --- |
| plico-backend / plico_backend | plico-desktop / plico_desktop | crates/plico-desktop |
| plico-web / plico_web | plico-web-host / plico_web_host | crates/plico-web-host |
| plico-web-ui / plico_web_ui | web-demo / web_demo | apps/web-demo |
| `plico_dev::services::{HostService, Services}` | `plico_app_host::{HostService, Services}` | crates/plico-app-host |
| `plico_dev::services::Wake` | `plico_app_host::WakeCallback` | crates/plico-app-host |
| `plico_dev::tasks` | `plico_app_host::tasks` | crates/plico-app-host |
| `plico_dev::{StateSnapshot, Error, Result}` | `web_demo::protocol::{StateSnapshot, Error, Result}` | apps/web-demo |

`plico-dev` 已移除。类型化服务和异步任务归入 [`plico-app-host`](host-services.md)。
使用 `plico_desktop::TreeServiceApp` 或 `plico_desktop::TreeServiceView` 的应用需要开启
`plico-desktop` 的 `app-host` feature。普通 `TreeView` 应用无需修改。
检查点编解码随拆分式 WASM 示例维护，外部应用可按自己的协议定义快照。

原先使用 `plico-backend` 的应用需要更新 Cargo.toml 中的包名和路径，并将
`plico_backend::` 改为 `plico_desktop::`。以下配置同时启用类型化服务。

```toml
[dependencies]
plico-desktop = { path = "../plico/crates/plico-desktop", features = ["app-host"] }
```

桌面应用使用 `plico_desktop::run_tree` 启动。`plico dev` 命令仍由 `plico-cli` 提供。

浏览器构建脚本位于 `crates/plico-web-host/web/`，输出目录为
`target/plico-web-host` 或 `target/plico-web-host-split`。重新执行构建脚本会生成
新的 wasm-bindgen 文件名并匹配仓库内 JS import；不要混用旧构建产物。

原 Wabou 的来源清单、原始文件哈希和许可证保留原名，不把历史来源重写成 Plico。
可选 reference 工程仍排除在 workspace 之外，正常构建不依赖它。
