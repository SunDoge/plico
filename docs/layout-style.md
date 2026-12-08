# 布局与样式过渡

`column()`、`row()` 和 `button()` 可以声明样式目标及动画参数。应用只维护目标状态，宿主按帧时钟采样中间值。

```rust
use plico::{Animation, Easing};
use plico_tree::prelude::*;
use std::time::Duration;

#[component]
fn card(ui: &mut Ui<'_>, expanded: bool) {
    column()
        .width(if expanded { 480. } else { 240. })
        .padding(if expanded { 16. } else { 8. })
        .gap(if expanded { 12. } else { 4. })
        .radius(if expanded { 20. } else { 6. })
        .opacity(if expanded { 1. } else { 0.75 })
        .background(Color::Literal(if expanded { 0x6352c7 } else { 0x2266bb }))
        .animate_style(Animation::tween(Duration::from_millis(280), Easing::EaseInOut))
        .show(ui, |ui| {
            text("Layout + style").color(Color::Literal(0xffffff)).show(ui);
        });
}
```

| 属性 | 处理方式 |
| --- | --- |
| 同单位的宽高、最小与最大尺寸、定位距离 | 每帧更新实际布局，支持像素和百分比 |
| 四边内外边距、间距、边框宽度 | 每帧更新实际布局 |
| 圆角、平滑度、透明度、已有背景和边框颜色 | 只更新绘制。颜色使用预乘 sRGB 插值。容器透明度作用于整棵子树 |
| `auto` 与显式长度互换、背景有无切换、字体和对齐 | 即时切换 |

首次挂载直接显示目标值。重新声明相同目标会延续现有动画，新目标从当前呈现值开始。删除节点会释放动画。系统开启减少动态效果时，样式立即落到目标。中间帧的绘制、命中和无障碍边界共用布局结果。

只需移动、缩放或淡化整体时，可以使用 [布局 API](layout-api.md) 中的呈现动画，保留现有布局和绘制片段。

## 验证与运行

```sh
cargo plico dev
# 点击 Animate layout；修改宿主后需要退出重启 dev。
cargo run -p plico-desktop --example layout-style
cargo test -p plico-tree --test style_motion --test style_geometry
```

模拟时钟测试覆盖中间几何/语义/命中一致、间距和内边距、连续 retarget、卸载、结束休眠、reduced motion 和长时间 idle。核心测试覆盖显式高度缓存更新和非法属性拒绝。

示例通过 Tree 和离屏 wgpu 生成 `reports/layout-style` 下 0、70、140、280、4000 ms 的 PNG。
`report.json` 记录 CPU 构建与场景编码耗时。`batch.json` 记录 100 和 1000 行同时改变宽度时的 CPU 采样，
并验证动画结束后没有额外声明或布局。两份报告的耗时均不含 GPU 渲染、PNG 编码和呈现。

Gallery 的 JSON 场景覆盖两次展开/收起和中间动画采样；它验证静态应用、虚拟时钟与真实 renderer 的开发通路，不替代真实桌面逐帧流畅度检查。

## Flex 布局展示

Layout 新增 grow/shrink、width_percent/height_percent（单位为百分数）、min_width/max_width、align、justify 和 wrap。默认不换行，列 stretch、行 center；显式 Align/Justify 映射到 Taffy。百分比 setter 与固定尺寸 setter 相互覆盖，grow 负责分配主轴剩余空间。Text/Button 的 weight 设置数值字重并使测量缓存失效。

Tree 使用 Taffy 计算实际 Flex 和 Grid 几何。`grow`、`align` 和 `wrap` 等约束即时切换。

内置 gallery 默认 Layout 页面展示固定两侧栏与弹性画布、对齐和换行；Controls 和 Motion 独立页面使用应用状态切换。参见 [Gallery 与路由](gallery.md)。

Grid 模板和区域等配置直接切换。需要动画 Grid 轨道或 Flex basis 时，可以通过 `ui.animate_to` 显式采样标量。
