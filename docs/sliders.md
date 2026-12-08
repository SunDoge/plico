# 兼容路径说明


# Slider 与数值事件

```rust
slider(cx, "Exposure", &mut self.exposure, -1.0..=1.0)
    .step(0.05)
    .width(180.);
```

Context 首参，直接借用应用的 f64。默认连续拖动，方向键以范围的 1/100 调整，step 指定离散步长。垂直滑块的较大值在上方。横向单值和双值滑块设置 `.direction(Direction::Rtl)` 后，较大值在左侧，点击位置与左右方向键都沿该方向映射。`.reversed(true)` 切换单值滑块从哪一端填充轨道。

response().changed 只表示本次消费的输入改变了规范化后的值，不把程序更新或范围规范化当成用户动作。应用无需维护全局 changed。外部值会被限制到范围并按步长取整；端点可准确到达，即使最大值不在步进网格上。范围、步长和值必须有限，步长非负、上界不小于下界；无效声明返回 FrameError。

## 交互与呈现

- 点击轨道、拖动胶囊形 thumb；拖出控件后继续捕获并限制到端点。主键释放或取消停止拖动，次键不改值。
- Left/Down 减少，Right/Up 增加；PageUp/PageDown 调整十个步长，Home/End 到达端点；Tab/Shift+Tab 使用正常焦点顺序。
- 父容器禁用、modal 输入边界与 focus/IME 切换同样适用。背景滑块不能通过语义动作绕过 modal。
- 主题配色、默认桌面尺寸和 disabled/focus 外观来自同一套控件规则。几何参照 MyGO：轨道厚 1.5 个单位、圆角为厚度的一半；thumb 是 5×4 个单位的胶囊，中心距离两端半个 thumb；按住时放大到 1.35 倍并转为玻璃透镜。thumb 位置直接跟随受控值；按压时的轻微增大由宿主 Motion 采样，不重新声明 UI。motion(Motion::None) 可关闭该反馈。
- 语义节点包含 Slider role、label、当前值和上下界。AccessKit 发布 SetValue / Increment / Decrement 并回送数值事件，不把无效 Click 作为滑块动作。

尚未提供双 thumb 范围选择、tick label、自定义 value-text、本地化数字输入或 RTL 专门策略；不将它们视为已经实现。

## 稳定身份与测试命令

Tree 按声明 key 匹配滑块。控件消费鼠标、键盘或语义事件后更新应用提供的受控值。
静态调用使用 `#[component]` 生成身份，动态列表使用业务 key。测试可通过控件语义和输入事件定位滑块。

## 例子和验证

Gallery → Motion 的 Exposure 控制实时 WGSL 的 uniform。静态场景通过 `SetValue` 改变滑块，校验步进、应用状态和 shader payload。

```sh
cargo run -p gallery
cargo test -p plico-desktop --test slider
cargo test -p plico --test slider
```

只读参考 MyGO ui/base.go / ui/widgets.go 的 SliderBase、连续/步进数值绑定，以及 Wabou slider.tsx 的键盘、orientation、reversed 和范围规范化。未修改原仓库，也未复制其实现。测试覆盖拖动捕获、键盘累积、AT 设值与增减、禁用继承、端点、极端步长、非法配置和同帧值。语义桥接测试不等同于实机屏幕阅读器验收。
