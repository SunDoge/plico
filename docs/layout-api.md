# 布局 API

从 `plico_tree::prelude` 导入构造器。叶子控件用 `.show(ui)` 挂载，容器用
`.show(ui, |ui| { ... })` 挂载子项。`row()` 和 `column()` 使用 Flex 布局，
`grid()` 使用 Grid 布局。两者共享保留树的测量缓存。

## 复用布局

只复用一组尺寸和间距时，可以返回配置好的 `Flex`。需要封装子树时，
用 `component_view` 返回 `impl Component`，在调用点 `.show(ui)`。
`#[component]` 为静态调用点生成身份。动态列表仍需按业务标识设置 `.key(...)`。

```rust
use plico_tree::{prelude::*, widgets::Flex};

fn toolbar() -> Flex {
    control_row(8.).width_full().padding_x(12.)
}

fn actions(dirty: bool) -> impl Component<Response = bool> {
    component_view(move |ui| {
        toolbar().show(ui, |ui| {
            text("Draft").show(ui);
            button("Save").disabled(!dirty).show(ui).clicked()
        }).inner
    })
}

#[component]
fn editor(ui: &mut Ui<'_>, dirty: bool) -> bool {
    actions(dirty).show(ui)
}
```

`.show(ui, children)` 返回 `InnerResponse`。`.inner` 是子闭包的返回值，
`.response` 是容器自己的交互结果。组件可以把一次点击或一个业务动作交还给调用方。

`BuilderExt` 提供条件组合。比如 `toolbar().when(compact, |bar| bar.height(28.))`
只在紧凑模式下设置高度。带参数的可选样式用
`.when_some(hint, |btn, label| btn.tooltip(label))`，没有值时保留原有配置。
两个方法都直接返回同一个类型的构建器，可以传入自己的样式函数。

`control_row(gap)` 将一行内的控件垂直居中。它返回与 `row()` 相同的 `Flex`，
可以继续设置 `wrap`、`key` 等属性，不增加容器节点。`text()` 与 `fmt!()`
共用文字样式、截断、可访问性和段落设置。动态文字也能使用 `.line_height()`、
`.status()` 和 `.semantic_hidden()`。

## 尺寸与边距

`width`、`height`、`min_width`、`max_width`、`min_height` 和 `max_height`
接受逻辑像素、`percent(50.)`、`FULL` 或 `AUTO`。两条轴可以使用不同的单位。
例如 `.size(FULL, 44.)` 占满父容器宽度，高度为 44 个逻辑像素。
宽高相等时可以写 `.square(16.)`，图标和 SVG 也支持这一写法。它只设置尺寸，不改变圆角或 Flex 收缩规则。
`.width_full()` 等价于 `.width_percent(100.)`。
在横向容器中用 `.flex_width()` 从零宽度开始分配剩余空间，在纵向容器中用
`.flex_height()` 从零高度开始分配。它们分别组合了 `.width(0.)` 或 `.height(0.)`
与 `.grow(1.)`，保留最小尺寸约束。需要不同权重可以继续调用 `.grow(weight)`。
背景或浮层可用 `.absolute_fill()` 从父容器左上角覆盖可用区域，不占用布局空间。
后设置的尺寸覆盖同一轴的前一个值。`.aspect_ratio(2.)` 表示宽高比为 2∶1。

```rust
use plico::percent;
use plico_tree::prelude::*;

#[component]
fn summary(ui: &mut Ui<'_>) {
    row()
        .width(percent(100.))
        .max_width(640.)
        .padding([12., 20., 16., 20.])
        .align(Align::Center)
        .gap(8.)
        .show(ui, |ui| {
            text("Inbox").show(ui);
            column().margin_left(AUTO).show(ui, |ui| {
                text("12").show(ui);
            });
        });
}
```

- `padding` 和 `gap` 使用逻辑像素。传单个值可设置四边，`.padding([6., 12.])`
  表示上下 6、左右 12。四个值按上、右、下、左排列，与 `Edges::new` 一致。
  已有 `Edges<f32>` 可以直接传给 `.padding(edges)`。
  `padding_x` 和 `padding_y` 分别设置水平和垂直内边距。
- `margin_left(AUTO)` 在从左向右的行中占用剩余空间，常用来把操作区推向行尾。
- `.absolute(left, top)` 或 `.absolute_bottom_right(right, bottom)` 将子项放在容器内指定位置。
  绝对定位的子项不为其他子项预留空间。

## Flex

`.align(...)` 控制交叉轴对齐，`.justify(...)` 控制主轴分布。
子容器可用 `.align_self(...)` 覆盖父容器的对齐设置。
`.flex_basis(120.)` 指定子容器在主轴上的初始尺寸，`.grow(...)` 和
`.shrink(...)` 控制空间有余或不足时的分配。

`.wrap(true)` 允许换行，`.reverse(true)` 反转主轴方向。反转主轴不会反转换行方向。
Plico 通过 `LayoutPartialTree` 在保留节点上执行 Flex 和 Grid 算法。默认配置不创建
额外的 `TaffyTree`，也不提供 Block、浮动布局或均衡换行。

滚动控件按子项的布局计算内容范围，因此可以关闭 Taffy 的 `content_size`。
在 x86_64 Linux 上，使用 Taffy 0.17.0 单独切换该功能时，
`size_of::<NodeLayout>()` 从 680 字节降到 632 字节。这个数字只包括已分配的
布局状态，不包含子项数组、文字和绘制缓存。Grid 仍启用 `detailed_layout_info`
来定位绝对定位的子项。

## Grid

`.grid_columns([fr(1.), fr(2.)])` 按 1∶2 分配可用空间，`Track::Px(80.)`
设置固定轨道。`.grid_rows(...)` 设置行，`.column_gap(...)` 和 `.row_gap(...)`
分别设置列间距和行间距。子容器可用 `.grid_cell(column, row)` 指定起始位置，
列和行从 1 开始。`.column_span(2)` 让自动放置的子项跨两列。

```rust
use plico::{GridTemplate, Track};
use plico_tree::prelude::*;

#[component]
fn workspace(ui: &mut Ui<'_>) {
    let template = GridTemplate {
        columns: vec![Track::Px(160.), fr(1.)],
        rows: vec![Track::Px(40.), fr(1.)],
        areas: vec!["header header".into(), "side main".into()],
        ..Default::default()
    };
    grid().size_full().gap(8.)
        .grid_template(template)
        .expect("valid workspace areas")
        .show(ui, |ui| {
            row().grid_area("header").show(ui, |ui| { text("Files").show(ui); });
            column().grid_area("side").show(ui, |ui| { text("Folders").show(ui); });
            column().grid_area("main").show(ui, |ui| { text("Contents").show(ui); });
        });
}
```

命名区域必须构成矩形。`grid_template` 对无效模板返回 `None`。
模板来自外部数据时，应处理这个分支并选择备用布局。

## 过渡与验证

`.animate_layout(animation)` 让容器从旧位置过渡到新边界，子项直接使用目标布局，
避免文字被拉伸。`.animate_style(animation)` 可用于样式变化。
在不同容器间移动的同一元素可以设置窗口内唯一的 `.matched_geometry(key)`。

尺寸、基线、换行、命名区域和缩放后的重新布局由
[Flex 用例](../crates/plico-tree/tests/layout/flex.rs) 和
[Grid 用例](../crates/plico-tree/tests/layout/grid.rs) 验证。

```sh
mise run test:rust -- -p plico-tree --test layout
```
