# 显示范围与裁剪

Tree 根据实际布局和祖先裁剪范围判断节点是否可见。`Ui::rect_of` 可以查已挂载
节点的矩形，`.clip(true)` 可限制子节点的绘制范围。排版后才知道的尺寸由
Tree 保留，固定行和混合行高的虚拟化入口见[虚拟列表](virtual-list.md)。

自定义画布可用 `Ui::viewport_size` 读取窗口尺寸，并按自己的坐标变换查询要
挂载的对象。画布滚出视口的交互状态适合留在应用层。wgpu 的 damage tracking
独立跟踪局部重绘范围。

旧版即时声明 API 的 `VisibleRegion`、坐标转换和图实验见历史记录。
[原始声明期裁剪文档](https://github.com/SunDoge/plico/blob/7d578f9cb71d767034ce4bce0a4d1d951567c3fa/docs/visibility.md)。
