# NSH 最小后端实验

`plico-nsh` 将 Plico 的 retained Tree 投影到 [NSH](https://github.com/longbridge/nsh) 0.5.1。应用实现 `plico_tree::TreeView`，由 Plico 保留节点身份和应用状态。NSH 负责自己的布局、文字、绘制和平台窗口。

## 运行

Linux 的 native 示例需要 GTK 4.14+ 和 GStreamer 1.0 base plugins 的开发包。macOS 和 Windows 使用对应的 `nsh-platform-*` crate。

```sh
cargo test --locked -p plico-nsh
cargo run --locked -p plico-nsh --features native --example counter
```

## 投影与事件

- 投影普通文字、行列容器和按钮，包括带自定义子元素的 `button_base`。支持常用盒子样式，以及文字的字体、字号和截断。
- NSH key 使用 `NodeId::raw()`。动态列表使用业务 ID 声明，重排时保留节点身份。
- 原生按钮回调只将节点 ID 放入队列。下一次 NSH 声明先分发这些激活事件，再更新 Plico Tree 并投影。已卸载或禁用的按钮不会激活。
- 遇到未支持的 widget、富文本、变换、玻璃材质和其他未支持的样式时，投影会报告错误。投影视口在启动时设置，窗口缩放由 NSH 处理。

测试覆盖重复声明、业务 key 重排、过时与禁用事件、memo 子树和未支持的控件。旧的 NSH signal 与 Plico diff 对照探针可从 [固定版本的探针和 Xvfb 脚本](https://github.com/SunDoge/plico/tree/0cffd785/benchmarks/nsh-vault) 复测。
