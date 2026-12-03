# 预编译桌面 SDK

Linux x86-64 的 SDK 归档包含 `lib/libplico.so`、`lib/libplico.a`、`include/plico.h` 和 `sdk.json`。C ABI 用于提交批量视图、返回动作及注册 WGSL。应用可以从归档取用二进制，自己的 Cargo 工程无需依赖 Plico 源码或构建 wgpu。

## 获取 SDK

发布流程先创建 GitHub Release 草稿，再用该 tag 对应的源码构建 SDK。归档和 SHA-256 校验文件上传成功后，Release 才会公开。CLI 默认安装与自身版本一致的 SDK，可用 `--version` 固定其他已发布版本。

```sh
plico sdk install
plico sdk path
plico -C examples/precompiled-sdk sdk exec -- cargo build --locked -p counter-ui -p sdk-counter
```

CLI 校验归档后按版本写入用户缓存。Linux 默认目录是 `~/.cache/plico/sdk/x86_64-unknown-linux-gnu/<版本>`，设置 `XDG_CACHE_HOME` 时使用该目录。 `sdk exec` 只为启动的命令设置 `PLICO_SDK_DIR`，`sdk path` 可以在脚本中取得路径。GitHub 构建机为 Ubuntu 22.04。SDK 需要相应的 Linux 系统库，例如 Pango、Cairo 和 Fontconfig，以及可用的显示和 Vulkan 环境。

也可以手动运行 **Native SDK**。在 `main` 上填入包含 SDK 构建脚本的 release tag 可以重试发布，留空则只生成 Actions artifact。下载到本地后，将归档和同名 `.sha256` 文件放在一起，再运行 `plico sdk install --archive /path/to/plico-sdk-<版本>-x86_64-unknown-linux-gnu.tar.zst`。本地归档版本与 CLI 不同则加 `--version`。

也可在 Linux x86-64 的 Plico checkout 构建归档。构建脚本使用 Rust 1.100.1、Python 3.11 及以上和 zstd。

```sh
rustup toolchain install 1.100.1
archive=$(python3 scripts/package-native-sdk.py --out-dir reports/native-sdk)
(cd "$(dirname "$archive")" && sha256sum "$(basename "$archive")" > "$(basename "$archive").sha256")
plico sdk install --archive "$archive"
export PLICO_SDK_DIR="$(plico sdk path)"
```

`sdk.json` 记录 ABI、目标平台、源码提交、源码是否包含未提交改动、编译器及静态链接所需的系统库参数。给应用或 CI 固定 SDK 产物时，应同时固定构建版本和校验值。

## Rust 客户端

`plico-sdk-client` 提供 Rust 端的 SDK 加载、ABI 检查和窗口动作回调。它只依赖工具库，应用可用它提交 JSON 视图，交给预编译宿主开窗。

`examples/precompiled-sdk` 是一个独立的 Cargo workspace。视图用 Rust 声明并生成 Plico 的批量视图，xabi trait 交换状态和视图。Xabi 只用于样例的应用与 UI 模块边界，底层调用使用 SDK 的 C ABI。

```sh
cd examples/precompiled-sdk
cargo +1.100.1 build --locked -p counter-ui -p sdk-counter
./target/debug/sdk-counter
```

启动时，客户端从自身旁边加载 `libcounter_ui.so`，再用预编译的 `libplico.so` 开窗。修改 `view/` 后只需重新构建 UI 模块并重启客户端。

```sh
cargo +1.100.1 build --locked -p counter-ui
./target/debug/sdk-counter
```

发布验证使用同一份视图代码和静态 SDK。Rust 客户端需使用 `sdk.json` 记录的同一编译器版本，因为 Linux 静态归档包含其 Rust 运行时。产物仍依赖系统动态库。

```sh
cargo +1.100.1 build --locked --release -p sdk-counter --features static
./target/release/sdk-counter
```

客户端启动时检查 C ABI 版本，xabi 校验 UI 契约版本。调整 Rust 契约时，运行 `cargo test --locked -p counter-contract` 检查 ABI 快照，故意修改 ABI 时应先升级契约版本。此样例覆盖 Linux 原生窗口与按钮，`UiContext` 应用仍走原有 Rust 构建入口。
