# Framebank

Framebank 是用 Plico 和 wgpu 构建的本地图片与视频素材库。支持多选导入、搜索、收藏、大图预览、缩放、胶片条、文件属性、取色和按颜色查找相似素材。

```sh
cargo run --locked -p framebank
cargo run --locked -p framebank --features video
```

默认可预览图片和视频封面，也能用系统播放器打开视频。启用 `video` 后，Framebank 和 Stillroom 使用 GStreamer 内嵌播放，支持暂停、拖动进度和静音。系统需安装 [GStreamer 开发包、运行时和对应的解码插件](../../docs/video.md#desktop-gstreamer)。导入视频仍使用 PATH 中的 `ffprobe` 和 `ffmpeg` 提取元数据和封面。程序可从命令行接收一组本地文件路径。导入保留原始文件位置，收藏和路径记录写入平台应用数据目录的 `library.json`。

用 Ctrl 或 Command 加 O 导入，Ctrl 或 Command 加 F 搜索。预览中用左右方向键切换素材、Esc 返回、F 切换收藏、空格播放或暂停视频。放大照片后可用工具栏按钮向左右平移，用滚轮查看超出预览区的上下部分。

## 预览与录制

```sh
mkdir -p reports/framebank
cargo run --locked -p framebank -- --capture reports/framebank/library.png
cargo run --locked -p framebank -- \
  --scenario apps/framebank/scenarios/inspect.json --capture reports/framebank/inspect.png
cargo run --locked -p framebank -- \
  --scenario apps/framebank/scenarios/showcase.json --record reports/framebank/showcase.mp4
```

离屏录制需要 PATH 中的 FFmpeg。默认 30 FPS，可用 `--fps` 调整。

## 样片来源

图库样片来自 [Unsplash](https://unsplash.com/license)。视频样片由树林照片生成。

- [Quiet elevations](https://images.unsplash.com/photo-1470770841072-f978cf4d019e)
- [Into the still](https://images.unsplash.com/photo-1473448912268-2022ce9509d8)
- [Tidal study](https://images.unsplash.com/photo-1500375592092-40eb2168fd21)
- [Glass city](https://images.unsplash.com/photo-1511818966892-d7d671e672a2)
- [Road to red rock](https://images.unsplash.com/photo-1500530855697-b586d89ba3ee)
- [After the blue hour](https://images.unsplash.com/photo-1519681393784-d120267933ba)
- [Dune geometry](https://images.unsplash.com/photo-1473580044384-7ba9967e16a0)
- [The understory](https://images.unsplash.com/photo-1441974231531-c6227db76b6e)
