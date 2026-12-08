# Select 与 Menu


这两个组件使用 Popover 的 portal、定位、事件隔离和退出动画。应用仍在当前调用中同步读取输入并更新普通 Rust 状态，不注册常驻回调。

```rust
use plico::prelude::*;

#[derive(Default)]
struct Settings {
    selection: PopoverState,
    commands: PopoverState,
    channel: usize,
    copies: usize,
}
impl Settings {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let options = [
            SelectOption::new("stable", 0, "Stable"),
            SelectOption::new("beta", 1, "Beta").disabled(true),
            SelectOption::new("nightly", 2, "Nightly"),
        ];
        select(cx, &mut self.selection, "Release channel", &mut self.channel, &options)
            .width(200.);
        (menu(cx, &mut self.commands, "Actions")).children(|cx| {
            if menu_item(cx, "Duplicate").icon(&plico::icons::COPY).clicked() {
                self.copies += 1;
            }
            menu_item(cx, "Unavailable").disabled(true);
        });
    }
}
```

## Select

```rust
use plico_tree::prelude::*;

fn release_channel(ui: &mut Ui<'_>, selection: &mut usize, query: &mut String) -> bool {
    let options = [
        SelectOption::new("stable", 0, "Stable"),
        SelectOption::new("beta", 1, "Beta").disabled(true),
        SelectOption::new("nightly", 2, "Nightly"),
    ];
    select("Release channel", selection, &options)
        .searchable(query)
        .width(200.)
        .show(ui)
}
```

- 应用持有选中值和可选的搜索查询。每项用业务 key 保持节点身份。`.show(ui)` 返回本次选择是否改变了值。
- 普通 Select 打开后将键盘焦点保留在触发器。方向键移动高亮，Home/End 跳到首尾，输入首字母定位。
- `.searchable(&mut String)` 打开时将焦点移入搜索框。前缀匹配排在子串匹配之前，各组保留原顺序。禁用项仍显示，方向键会跳过它们。Enter 提交高亮项，未高亮时提交首个可用匹配。
- IME 组合内容提交后才参与筛选。Escape 优先取消组合输入，再次按下时关闭面板。键盘提交或 Escape 关闭后，焦点回到触发器。Tab 或面板外点击可以离开控件。
- Gallery 的 Component browser 中可打开 **Select / search** 体验该变体。

## Menu

`menu` 返回可用 children 构建的 Popover builder，默认高度上限 320px。内容可用 separator 分组，menu_item 支持 icon、disabled、key、clicked/response，激活时自动请求关闭最近的 Popover。

菜单采用 Menu/MenuItem 语义。打开后聚焦首个启用动作；ArrowUp 打开时到最后一项。上下键、Home/End、首字母定位、Escape、Tab 与 Select 共用主机规则。指针悬停能移动动作焦点；随后按 Enter 执行该动作。禁用动作不参与导航。

这不是完整的分级 menubar：尚无标准的左右键子菜单、快捷键标签、复选/单选菜单项，也没有多选、可编辑搜索框、异步选项加载或虚拟列表。单字符定位不等于多字符搜索；所有选项仍被声明和布局。包含普通输入表单时优先用通用 Popover。

## 宿主与热重载

Style.role 是后端无关的可选 WidgetRole，随 ViewNode 序列化；旧快照默认 None。选择和命令使用已有逻辑路径 Click 协议，没有把借用值、闭包、焦点句柄或 GPU 资源塞进模块边界。

宿主持有键盘焦点和滚动位置；应用序列化选中值及 PopoverState。状态无法反序列化时仍按现有 best effort 策略重置。这里没有引入新的异步 runtime。

高度限制同时加入通用 Style.max_height、column/row 的 max_height，以及真实 Taffy max_size.height；Popover 定位重新测量时也保留这个上限。纯 opacity 动画不为此重新布局。

## 参考与验证

参考本机 MyGO `ui/base.go` 的 coreSelectBase（应用持值、trigger/popup、键盘 highlight 与 choose 分离），及 Wabou Select/Popover 的业务选项、禁用项、共享浮层和约束滚动。本实现使用显式可序列化浮层状态及业务 key，不依赖 Go runtime 或保留应用输入闭包。

```sh
cargo run -p gallery
# Controls → Release channel；Quick settings → Actions
cargo test -p plico-tree --test select --test menu
cargo test -p plico-tree --test searchable_select
cargo run -p gallery --example capture -- --page controls --select --out /tmp/select.png
cargo run -p gallery --example capture -- --page controls --menu --dark --width 640 --height 740 --out /tmp/menu.png
cargo build -p plico-cli
cargo test -p plico-desktop --test recipes
python3 scripts/check-lsp.py
```

Tree 集成测试覆盖禁用跳过、选择/取消、单次 changed、业务 key 重排、首字母导航、菜单首尾、鼠标到键盘交接、空/未知值，以及 120 项列表的选中项可见性、最大高度、缩窗和 Home 滚动。recipe 验证打开的 Select/Menu、选中值、原生语义角色和动作回传。
