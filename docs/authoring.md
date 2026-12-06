# Plico 编写方式

新应用使用 `plico-tree` 的 `TreeView`。每次声明都从普通 Rust 状态读取数据。控件把本次输入结果返回给
调用方，保留树复用节点、布局、文字和绘制缓存。

```rust
use plico_tree::prelude::*;

#[derive(Default)]
pub struct Application {
    count: u32,
}

impl TreeView for Application {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(24.).gap(12.).show(ui, |ui| {
            if button("Increment").primary().show(ui).clicked() {
                self.count += 1;
            }
            fmt!("Count: {}", self.count).show(ui);
        });
    }
}
```

`plico new PATH` 生成普通的 `main.rs` 和 `lib.rs`。桌面应用用
`plico_desktop::run_tree(Application::default(), options)` 启动。应用需要持久化的数据可以通过自己的
存储层保存。局部状态可用 `ui.local(init, |state, ui| { … })`，节点卸载时随之释放。

控件由普通函数创建。叶子控件用 `.show(ui)` 提交，容器用 `.show(ui, |ui| { … })` 声明子节点。
静态控件的身份来自调用位置，动态列表使用业务 key。已有字符串可以直接借用，格式化文字可用 `fmt!`。

```rust
if button("Save").primary().show(ui).clicked() {
    save();
}
let input = text_input("Name", &mut name).show(ui);
if input.changed() {
    validate();
}
```

时间从宿主的 `Clock` 注入，组件通过 `ui.now()` 或 `ui.time()` 读取。异步任务留在宿主服务中，通过
快照和消息把结果交回界面。

参见 [调用点与列表身份](identity.md)、[CLI 与格式化](cli.md)、[场景预览](preview.md)和[图标](icons.md)。
