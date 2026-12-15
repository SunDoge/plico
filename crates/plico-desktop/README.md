# plico-desktop

Plico 的原生桌面宿主接收 `TreeSource`，通过 wgpu 绘制保留场景。
应用使用 `run_tree(view, options)` 启动实现 `TreeView` 的业务结构体。
高级宿主可以把自定义帧源传给 `run_source`。开发模式重新编译并重启应用。

```sh
cargo run -p gallery
cargo plico dev apps/gallery
cargo run -p gallery --example capture -- --out /tmp/gallery.png
cargo test -p plico-desktop --all-features
```

原名 plico-wabou；当前 package、目录、Rust 模块和通用宿主 binary 名称均已改为
plico-desktop / plico_desktop。来源清单、许可证以及可选 Solid 对照 reference 继续保留，
不把参考应用作为正常 Rust 构建的前提。见 [后端来源](../../backend/README.md)。
