# 布局 API：尺寸、Flex 与 Grid


运行 `cargo run -p gallery`，进入 **Layout**。页面展示命名 Grid 区域、1fr/2fr 比例、Flex basis 动画、auto margin 和实际文字 baseline；缩窄窗口可以观察约束的结果，内容区支持滚动。

## 复用样式与节点状态

`Style` 是普通值。样式函数接收 `&mut Style`，可在函数里用普通的 `if` 决定是否设置某个属性。
布局、`Button`、`ButtonBase` 和 `Text` 的 `.style(fn)` 会直接编辑构造器准备好的样式，保留未修改的主题和继承值。
`.replace_style(style)` 用于替换完整样式。独立构造的 `Style::new()` 从框架默认值开始。

```rust
use plico::prelude::*;

fn card_chrome(s: &mut Style, selected: bool) {
    s.radius(12.).padding(12);
    if selected {
        s.border(1., Color::Accent);
    }
    s.gap(8).background(Color::Panel);
}

#[component]
fn cards(cx: &mut UiContext, selected: bool) {
    let card = cx.node_handle("details");
    column(cx)
        .handle(card)
        .style(|s| card_chrome(s, selected))
        .when_hovered(|card| card.background(Color::ControlHover))
        + |cx| {
            text(cx, "Details");
        };
    if let Some(rect) = cx.rect(card) {
        text!(cx, "Card width: {:.0}", rect[2] - rect[0]);
    }
}
```

`when_hovered` 和 `when_focused` 读取当前声明对应的 retained 节点状态。动态列表应先确定业务 key，再读状态。布局的 hover 包含后代和可见范围，按钮的 hover 对应控件自身的命中状态。

`NodeHandle` 是作用域内的布局名称。先用 `cx.node_handle(key)` 声明名称，再在同一父节点和组件作用域下通过布局、`Button`、`ButtonBase` 或 `Text` 的 `.handle(handle)` 绑定。之后可以从其他节点查询 `cx.is_hovered(handle)`、`cx.is_node_focused(handle)` 和 `cx.rect(handle)`。查不到节点时返回 `false` 或 `None`。`handle.popover_anchor()` 可传给已支持 `PopoverAnchor` 的弹层 API。

## 尺寸与四边间距

`width / height / min_width / min_height / max_width / max_height` 在容器和常用叶子 builder 上统一接受数值或 `Length`。数值表示逻辑像素，`percent(50.)` 表示 50%，`AUTO` 恢复自动值。`width_percent` 和 `height_percent` 继续保留。setter 最后一次调用生效，像素和百分比不会残留互相覆盖。

```rust
use plico::prelude::*;

#[component]
fn card(cx: &mut UiContext) {
    (column(cx)
        .width(percent(100.)).max_width(640).min_height(AUTO)
        .aspect_ratio(2.)
        .padding_edges(Edges::new(px(12.), px(20.), px(16.), px(20.)))
        .margin_left(AUTO).margin_right(AUTO)
        .background(Color::Panel)).children(|cx| {
        text(cx, "A constrained card");
    })
}
```

`Edges::new` 顺序为 top / right / bottom / left，`Edges::all` 设置四边。支持：

- `padding`、`padding_x/y`、`padding_edges`、`padding_top/right/bottom/left`。padding 支持 px / percent，不允许 auto 或负数。
- `margin`、`margin_edges`、`margin_top/right/bottom/left`。margin 支持 auto 和负值。
- `inset`、`inset_edges`、`inset_top/right/bottom/left`，结合 `position(Position::Absolute/Relative)` 使用；inset 支持 px / percent / auto 和负值。
- `gap`、`column_gap`、`row_gap`，支持 px / percent。column gap 是横轴间隔，row gap 是纵轴间隔。
- `box_sizing(BoxSizing::ContentBox/BorderBox)`、`aspect_ratio`、布局方向 `direction(Direction::Ltr/Rtl)`。

`absolute(left, top)` 保留便利用法；设置 right / bottom 时可使用 `position` 加 inset。RTL 在这里控制布局方向，不等同于完整国际化文字方向 API。百分比 padding 遵循 Taffy/CSS，以包含块宽度作为基准。

## Flex

`row / column` 默认是 Flex 容器，保留旧写法。新增：

```rust
(row(cx).width(percent(100.)).height(100.)
    .flex_direction(FlexDirection::RowReverse)
    .flex_wrap(FlexWrap::WrapReverse)
    .row_gap(12).column_gap(8)
    .align(Align::Baseline).align_content(Justify::SpaceBetween)).children(|cx| {
    text(cx, "Title").font_size(28).flex_basis(160);
    button(cx).text("Save").margin_left(AUTO).align_self(Align::End);
})
```

支持 Row / Column 的正向和反向、NoWrap / Wrap / WrapReverse，以及 Taffy 的 Balance / BalanceReverse、`flex_line_count`。`flex_basis` 支持 px / percent / auto；`grow / shrink` 保留。新增 `align_self`，容器的 `align` 增加 Baseline；`align_content` 支持 Start / Center / End / SpaceBetween / SpaceAround / SpaceEvenly / Stretch。

文字测量通过 Parley 计算第一行和最后一行 baseline，再加上 padding/border 传给 Taffy；不再简单用文字框底部作为基线。普通 Text 的不同字号和顶部 padding 已实测对齐；原生 widget 若没有提供文字测量，仍使用 Taffy 的盒子基线回退。

## Grid

`grid()` 使用拥有型 Builder，通过 `.show(ui, |ui| { … })` 声明子项。

```rust
use plico::{GridTemplate, Track, fr};
use plico_tree::prelude::*;

fn workspace(ui: &mut Ui<'_>) {
    let template = GridTemplate {
        columns: vec![Track::Px(140.), fr(1.)],
        rows: vec![Track::Px(40.), fr(1.)],
        areas: vec!["header header".into(), "nav main".into()],
        ..Default::default()
    };
    grid().width_full().height(300.)
        .grid_template(template).expect("valid workspace areas")
        .row_gap(8.).column_gap(12.)
        .show(ui, |ui| {
            row().grid_area("header").show(ui, |ui| { text("Workspace").show(ui); });
            column().grid_area("nav").show(ui, |ui| { text("Navigation").show(ui); });
            column().grid_area("main").show(ui, |ui| { text("Content").show(ui); });
        });
}
```

轨道支持 `Auto / MinContent / MaxContent / Px / Percent / Fr / MinMax / FitContent`：

```rust
.grid_columns([
    minmax(TrackSize::Px(160.), TrackSize::Fr(1.)),
    Track::FitContent(px(240.)),
])
```

固定数量的重复可用 `[fr(1.); 3]` 或动态 Vec。`grid_auto_rows / grid_auto_columns` 定义隐式轨道，`grid_flow` 支持 Row / Column / RowDense / ColumnDense。子项可通过 `grid_cell`、`grid_cell_span` 指定位置，或通过 `column_span` 跨列并交由 Grid 自动放置。

`GridTemplate::areas` 使用空格分隔的名字，`.` 表示空单元格。区域必须是矩形，且所有行宽一致。`grid_template` 校验模板并返回 `Option<Grid>`。模板总轨道数限制为 1024，区域模板最多 256×256。

## 保留、失效和动画

新增的固定大小布局属性位于 `Style.layout`，保持 Style 为无堆分配的 Copy 值；可变长 Grid 数据放在节点独立的 `GridTemplate`。重复声明相同模板不会重复写入 retained payload 或触发布局；模板变化会增加节点布局版本并请求真实 Taffy 重排。普通组件仍无需维护 changed 或手写静态 key。

原有尺寸/spacing 动画继续有效；现在同单位的百分比宽高、min/max、四边 margin/padding/inset、横纵 gap、flex-basis 和 aspect-ratio 也纳入宿主数值动画。仅同一种单位、且存在性不变的数值可插值；px ↔ percent、auto ↔ explicit 会直接切换。颜色与 transform 仍走原有通道。

Grid 模板/区域、放置、对齐、排列方向、显示模式、box-sizing 等离散配置直接切换，不会假装存在连续轨道动画。Gallery 的 Animate layout 因此让 Grid 侧栏宽度直接切换，同时让下面的 flex-basis 平滑过渡。数值动画只由宿主注入的时钟推进，不要求保存闭包。

原生热重载与 WASM split replay 都传递 Grid payload 与布局属性；模板不是全局注册表或编译器内部句柄。应用状态仍仅序列化自身数据。

## 验证与剩余边界

`cargo test -p plico-tree --test flex_layout --test grid_layout` 使用 Taffy 和 Parley 验证实际布局和绘制坐标，覆盖命名区域、比例轨道、跨列、窗口缩放、RTL、文字基线、百分比和边距动画。`cargo test -p plico --test grid_template` 验证模板 JSON 往返。

这还不是 Taffy 全量 API。以下尚未完整开放：Grid auto-fit/auto-fill/repeat 和任意命名网格线、calc 与尺寸的 min-content/max-content 值、四边独立 border 及其绘制、float/clear/contain、fixed 定位，以及完整独立 overflow-x/y 与横向滚动。`Display::Block/None` 已映射，但 Block 的更多特有属性还未整理为应用 API。

核心 `Engine::frame` 的无渲染模拟尺寸仍是简化估算，不是另一套完整 Flex/Grid 实现；真实应用布局使用 plico-desktop 的 Taffy 路径，测试高级布局也使用该路径。
