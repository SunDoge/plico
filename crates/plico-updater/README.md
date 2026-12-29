# plico-updater

桌面应用可以用一个 Rust SDK 检查更新、从多个源下载、验证发布者签名、还原 Anvix 差分包、安装、回滚和重启。适用于应用自己管理且可写的单文件程序或目录包。商店、系统包管理器和需要提权的安装应继续由原有分发渠道更新。

## 接入

单独依赖 `plico-updater`，不需要在窗口或渲染器中注册服务。默认启用 `https`、`delta` 和 `archives`。已有下载器的应用可以关掉 `https` 并实现 `Source::open`。关掉 `delta` 后只下载完整包。只分发裸程序时可以关掉 `archives`。

应用负责选择更新源、检查时机、确认提示和退出时机。检查、下载和文件操作是阻塞调用，应交给宿主工作线程。可以把 `Update` 和 `Staged` 分别交回应用，等用户确认后再继续。

```rust,no_run
#[cfg(feature = "https")]
fn prepare(
    install: &plico_updater::Installation,
    public_key: [u8; 32],
    cancelled: &std::sync::atomic::AtomicBool,
) -> plico_updater::Result<Option<plico_updater::Staged>> {
    use plico_updater::{Https, Updater};
    use std::{ops::ControlFlow, sync::atomic::Ordering};

    let updater = Updater::new(
        "org.example.notes",
        env!("CARGO_PKG_VERSION"),
        "linux-x86_64",
        public_key,
        Https::github("example/notes")?,
    )?
    .with_fallback(Https::new("https://cdn.example.org/notes/latest/")?)
    .with_fallback(Https::new("https://mirror.example.org/notes/")?);

    let Some(offer) = updater.check()? else { return Ok(None) };
    println!("{}  {} bytes", offer.version(), offer.download().bytes());
    let staged = offer.stage_with_progress(install, &mut |p| {
        println!("source {}  {}/{}", p.source_index, p.received, p.download.bytes());
        if cancelled.load(Ordering::Relaxed) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })?;
    Ok(Some(staged))
}
```

- `check()` 依次尝试主源和备用源。每次从同一源读取清单与签名，使用应用固定的同一把公钥验证。首份有效清单决定结果，已是最新版本时不再访问镜像。仅接受版本优先级更高的 SemVer，默认跳过预发布版，可用 `allow_prereleases(true)` 调整。
- 下载先用提供有效清单的源，再尝试尚未访问的源，最后才重试检查阶段失败的源。镜像可以只放文件。断流、长度或摘要错误时清空部分文件，从零重新下载，始终使用原先已签名的文件名、长度和摘要。`source_index` 从 0 开始，每次换源或换包都会收到 `received == 0` 的进度事件。
- 优先选取与当前版本精确匹配且小于完整包的补丁。所有源都无法提供补丁，或旧文件与补丁基线不符时，切换到完整包。若补丁下载的长度或摘要不符且其他源也未提供有效补丁，则返回校验错误。取消和本地写入失败不会触发重试。`staged.download()` 是实际采用的包。
- 不需要进度时可直接调用 `offer.stage(install)`。每个下载默认限 1 GiB，可用 `max_download_bytes` 调整，完整包也必须在限额内。取消在进度回调处生效。暂存结果被丢弃时清理临时文件。

## 安装和首启

安装路径和重启入口均由应用指定。单文件版可用 `Installation::executable(std::env::current_exe()?)`。目录版用 `Installation::bundle("/Applications/Notes.app", "Contents/MacOS/Notes")`。目录只支持普通文件和目录，安装位置应由应用独占，不包含用户数据、符号链接或运行期间写入的缓存。

```rust,no_run
use plico_updater::{FirstLaunch, Installation, Result, Staged};
use std::{io, process::Child};

fn activate(staged: Staged, before_install: impl FnOnce() -> io::Result<()>) -> Result<Child> {
    let installed = staged.install(before_install)?;
    installed.restart()
}

fn startup(install: &Installation) -> Result<Option<FirstLaunch>> {
    install.begin_launch(env!("CARGO_PKG_VERSION"))
}

fn window_ready(trial: Option<FirstLaunch>) -> Result<()> {
    if let Some(trial) = trial {
        trial.confirm()?;
    }
    Ok(())
}
```

1. 安装前应用可以保存状态、锁定敏感数据或拒绝安装。`before_install` 返回错误时保留当前版本。SDK 再次核对原安装与候选文件，保留上一版及更新凭据。临时目录位于安装路径旁的 `.<名称>.plico-update`。
2. `Installed::restart` 只启动宿主指定的程序，不转发命令行参数。启动进程失败时回滚。应用自行释放单实例锁、关闭旧窗口并退出。需要延后重启时可保留待确认状态，`Installation::pending` 支持跨进程读取、手动 `confirm` 或 `rollback`。
3. 新版启动时只调用一次 `begin_launch`，保留返回的首启凭据，等首个窗口和必要服务就绪后再 `confirm`。若此前首启未确认就退出，下次进入该方法会恢复旧版并返回 `Error::RolledBack`，此时应退出当前进程并重新打开应用。其他实例正持有安装锁时返回 `Error::Busy`。若程序在进入该方法前就无法运行，需要外部恢复入口。
4. Linux 和 macOS 需要文件系统支持路径交换。Windows 通过多次重命名和凭据恢复。若已确认或已回滚的旧程序仍在运行，Windows 会延迟清理占用的 EXE。下次检查本地安装状态时 SDK 会再次校验并尝试清理，期间暂不接受下一次安装。更新签名不代替操作系统的代码签名、公证和发行要求。

## 发布协议

在每个源发布 `update-<target>.json` 和 `update-<target>.json.sig`，`target` 与宿主配置完全一致。示例中的长度和 SHA-256 应替换为真实值。

```json
{
  "schema": 1,
  "app": "org.example.notes",
  "target": "linux-x86_64",
  "version": "1.1.0",
  "notes": "改进了搜索",
  "full": {
    "name": "notes-1.1.0-linux.tar.gz",
    "bytes": 2048000,
    "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
  },
  "member": "notes-linux/notes",
  "executable_sha256": "1111111111111111111111111111111111111111111111111111111111111111",
  "delta_base": "installation",
  "deltas": {
    "1.0.0": {
      "name": "notes-1.0.0-to-1.1.0.avdelta",
      "bytes": 512000,
      "sha256": "2222222222222222222222222222222222222222222222222222222222222222"
    }
  }
}
```

`full` 必填。裸程序省略 `member` 和 `executable_sha256`。`.tar.gz` 或 `.zip` 中的 `member` 是单文件相对路径或目录包根路径，`executable_sha256` 是解包后程序入口的摘要。请使用单个资产名和版本化包名。发布时先上传文件，再更新清单与签名。

[Anvix 的差分发布](https://github.com/SunDoge/anvix/blob/011a0f7c45bfc0167bf39ecc60f5bf12fe2b91b3/website/src/content/docs/packaging.md#差分发布)支持以下两种基线。

- `anvix delta previous/notes current/notes --algorithm zstd --output notes-1.0.0-to-1.1.0.avdelta`。默认的 `installation` 模式直接以安装的文件或目录为基线，可选 `bsdiff`。没有补丁时可省略 `deltas`。
- `anvix package :portable --delta-from previous/archive.zip --delta-algorithm bsdiff`。`package` 模式需要用 `with_previous_package` 提供旧压缩包的原始字节。SDK 校验还原出的完整包，再解压。没有旧包时直接下载完整包。

应用随包固定 Ed25519 的 32 字节原始公钥。发布端签名内容为 `plico-updater/v1`、一个 NUL 字节和清单原始 UTF-8 字节，包含末尾换行。签名文件是原始 64 字节。清单至多 1 MiB。示例使用 OpenSSL 3 和发布环境提供的 Ed25519 私钥文件。

```sh
set -eu
manifest=update-linux-x86_64.json
message=$(mktemp)
trap 'unlink "$message"' EXIT
printf 'plico-updater/v1\0' > "$message"
cat "$manifest" >> "$message"
openssl pkeyutl -sign -rawin -inkey "$SIGNING_KEY" -in "$message" -out "$manifest.sig"
```

私钥仅用于发布。SDK 不依赖 Anvix CLI、GitHub CLI 或 OpenSSL。裸校验文件和 GitHub 产物证明不能代替上面的签名。不同发布渠道如需独立的信任边界，使用独立的应用 ID 或公钥。

## 验证

```sh
mise run test:rust -- -p plico-updater --all-features
mise run test:rust -- -p plico-updater --no-default-features
```

本地可设置 `OLD`、`NEW`（两版程序路径）、`PATCH`、`ARCHIVE` 和 `MEMBER`，可选 `APP_ID`、`RELEASE_TARGET`、`BASE_VERSION` 和 `NEW_VERSION`。测试压缩包差分时额外指定 `OLD_PACKAGE`。补丁必须小于完整包才能覆盖差分路径。测试使用临时签名，模拟主源断流，从备用源获取真实包，在临时目录分别走差分和完整更新，逐字节比较新旧文件，不启动输入程序。

```sh
mise run test:rust -- -p plico-updater --test updater -- portable::portable_release_pair --ignored --nocapture
```

设计参考了 [MyGO 的应用更新](https://github.com/egoist/mygo/blob/492277accf7678376b04cc5a37d97cc55769c10f/docs/updates.md)和 [NSH 的更新流程](https://github.com/longbridge/nsh/blob/06b6d3befdf516060e279aa1264d5a782131d954/docs/dev/updater.md)。Plico 独立定义签名格式和应用接口，差分还原直接调用 `anvix-delta`。
