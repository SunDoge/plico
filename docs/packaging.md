# 使用 Anvix 打包桌面应用

Plico 在 [mise.toml](../mise.toml) 中锁定了 [Anvix 0.2.2](https://github.com/SunDoge/anvix/releases/tag/v0.2.2)。
在仓库根目录安装发布版并检查 [BUILD.ts](../BUILD.ts)，然后打包 Gallery。

```sh
mise install github:SunDoge/anvix
mise exec -- anvix check
mise exec -- anvix package :gallery-archive
```

默认使用 Cargo 的 release 配置，并将 Gallery 可执行文件和许可证放入
`dist/gallery-archive-<平台>.zip`，同时生成同名的 `.sha256` 文件。
可加 `--debug` 快速验证，或用 `--out-dir <目录>` 指定输出目录。
归档依赖目标系统提供运行时动态库。构建和运行普通 Plico 应用无需安装 Anvix。

## 迁移已有应用

原来的 `plico bundle` 已移除。将打包规则放在应用自己的 `BUILD.ts` 中。

- 在 `cargoBinary` 指定 Cargo 包名、二进制目标、features 和锁文件策略。
- 将原 `[package.metadata.plico.bundle]` 中的外部资源改为 `archive.files` 映射。
  例如 `"resources/logo.png": "assets/logo.png"` 将源文件放在归档的指定位置。
  编译进二进制的资源无需再复制。
- 示例归档直接运行可执行文件，不生成 `launch`、`bundle.json` 或 Linux 桌面入口。
  应用可从 `std::env::current_exe()` 的父目录定位资源。依赖原工作目录或
  `PLICO_RESOURCE_DIR` 的应用需要自行提供启动脚本，并将脚本加入归档。
