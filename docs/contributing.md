# 提交规范

使用 hk 管理仓库共享 Git hooks，Cocogitto 校验 Conventional Commits。工具由根目录
`mise.toml` 声明；新 checkout 后执行：

```sh
mise install
anvix repo edit tyle
mise exec -- hk install --mise
```

Tyle 源码由 Anvix 管理在 `repos/tyle`，使用支持 `repo` 命令的 Anvix。Cargo 直接读取 checkout，`anvix.lock` 记录 CI 使用的提交。

如果 Anvix 缺少 `repo` 子命令（例如 0.3.1），新检出可以用以下命令获取 CI 锁定的版本。已有本地 Tyle 开发分支时请保留它。

```sh
git clone --branch main --single-branch https://github.com/SunDoge/tyle.git repos/tyle
git -C repos/tyle checkout --detach "$(python3 -c "import json;print(json.load(open('anvix.lock'))['sources']['tyle']['commit'])")"
```

Git hook 本身不会随 clone 自动安装，`hk.pkl` 中的共享配置会提交到仓库。pre-commit
和 pre-push 只把本次涉及的 Rust/WGSL 文件传给 Plico formatter，避免每次运行耗时较长的
全仓扫描；commit-msg 通过 Cocogitto 校验当前提交信息。完整历史使用 `cog check`
验证，不在消息 hook 中重复运行完整构建。CI 仍运行全仓格式检查作为最终兜底。
需要在提交前手动预览同一检查时运行 `mise exec -- hk check`；它只选择当前修改且
匹配的文件。

批量格式化时，Plico 会尝试解析 rustup 或 mise 代理指向的 rustfmt，核对版本后直接调用。
显式设置的 `RUSTFMT` 优先，子目录有独立工具链配置时仍从对应目录启动代理。

## 可选的 Forge 开发构建

Linux 上可选用 [Rust Forge](https://github.com/0xtlt/forge) 加速冷编译。
使用官方安装包并完成 `forge setup`，默认位置为 `~/.forge`，也可设置
`FORGE_HOME`。本地验证版本为 Forge v0.2.3 和 Rust 1.100.1。

```sh
mise run fast-build
mise run fast-build -- -p gallery --bin gallery
target/forge/debug/gallery
```

任务单独使用 `target/forge`，清空本次调用的 Rust 编译器包装器设置，复用
Forge 自己的缓存。常规 Cargo、CI 与发布配置不变。热编辑和冷编译的收益
可能不同。对比本机修改文案和布局后的重编译中位数，可在依赖下载齐全后运行

```sh
PLICO_BENCH_GROUP=forge PLICO_BENCH_OUTPUT=reports/forge-$(date +%s) python3 scripts/bench-build-performance.py
```

脚本在副本中交替修改 Gallery 文案与间距，恢复源码后比对控件页与工作区截图。
两种编译器使用独立 target。Forge 可命中已有缓存，预热时间不能当作冷编译耗时。

## UI 代码格式

在声明新版控件的函数上使用 `#[rustfmt::skip]`，并以 `&mut Ui<'_>` 声明 UI 上下文。
`plico fmt` 使用 Rust 语法树识别接收该上下文的子视图闭包。短构建链在行宽内合并，
长链在方法边界换行。当闭包与 `.show(...)` 等方法在同一行打开时，闭合的 `}`
与该方法对齐，子视图再缩进一级。参数已经纵向展开，或者进一步缩进会超过行宽时，
保留 rustfmt 的布局。这套规则也适用于按钮自定义内容、侧栏尾部内容，以及同时接收
UI 上下文与绘图区的图表闭包。分栏等接收多个子视图的调用沿用 rustfmt 的参数布局，
每个子视图内部继续使用 Plico 的排版规则。

上下文可来自函数参数、简单别名或 `Ui::local`、`Ui::keyed` 等回调。
普通 Rust 函数仍交给 rustfmt。专用排版通过 token 校验保护注释、字符串与代码内容，
允许调整调用参数的末尾逗号。`plico fmt --check` 使用同一套规则，只报告差异。

## 提交格式

```text
<type>(<scope>): <description>
```

scope 可选。常用 type 为 feat、fix、refactor、perf、test、docs、build、ci、chore、style、revert；例如：

```text
feat(ui): add controlled text input
fix(runtime): preserve focus when keyed children move
docs: explain animation lifecycle
```

可选 scope 按实际改动使用 core、ui、runtime、backend、gallery、tooling 等，不强制固定清单。存在破坏性变更时使用 Conventional Commits 的 ! 或 BREAKING CHANGE footer，Cocogitto commit 可用 --breaking-change。

```sh
git add src tests
cog commit feat "add controlled text input" ui
# 普通 git commit 也会经过已安装的 commit-msg hook
cog check
```

按独立行为组织提交，描述改动结果。只运行与改动相关的检查；代码改动可根据范围运行 cargo test、cargo clippy 与格式检查。版本更新和 Git tag 由下述 release-plz 流程管理；暂不发布到 crates.io。

## 分支与合并验证

独立任务从最新 `origin/main` 创建分支；功能合并后不继续复用原分支承载新任务。
已有长分支可以合并最新 main 后继续，不必为了修复 CI 重建全部提交。

Git 能无冲突合并 `Cargo.toml` 和 `Cargo.lock`，不代表 Cargo 的依赖解析结果一致。
尤其 main 更新 `workspace.package.version`、功能分支新增 workspace 成员时，锁文件中
新包的版本可能仍是旧版本。合并 main 后先运行一次不带 `--locked` 的 Cargo 命令，
检查并提交生成的锁文件差异，再执行 CI 相同的 `--locked` 检查。
保留 CI 的 `--locked`，避免构建时隐式修改依赖。

## CI

普通 pull request 和 main push 都会并行运行 Android、浏览器、Linux 静态检查、
Linux 桌面测试、Windows 编译检查和 Windows 原生测试。纯文档与发布配置改动由
GitHub 原生的 `paths-ignore` 跳过。手动触发会执行全部任务。

- Linux 静态任务运行 Plico 格式检查、主线 Clippy 和 X11 剪贴板回归。Bevy 单独检查库。LVGL、ESP-IDF 和 Linux NSH 不进入主线矩阵。
- Linux 桌面任务通过 Bun 共用每套 feature 的原生测试构建，用 Mesa 软件 Vulkan 检查渲染结果，再复用 Gallery 插件跑像素与交互断言。
- Windows 编译任务检查 MSVC 主线和 Bevy。Windows 原生任务运行单实例、剪贴板、媒体和 Gallery 等行为测试。
- 浏览器任务检查 WASM Clippy 和宿主互操作，再用 Chromium、Firefox 和 WebKit 检查网页场景。Android 任务检查两个架构和宿主边界，并跑框架边界、核心 Rust、音频和 recipe 测试。

Actions 固定到 commit，所有 Cargo 命令使用 `--locked`。Rust 缓存保留第三方依赖，
大体积 workspace 测试程序留在当前 runner。main 上成功的任务写入缓存，同一分支
的新提交会取消过期运行。发布与标签仍由独立的 Release workflow 管理。

## 统一版本

workspace 成员（框架、后端、CLI 和示例应用）统一使用根 `Cargo.toml` 的
`[workspace.package].version`。成员声明 `version.workspace = true`；
release-plz 负责根版本、changelog 和 Cargo.lock 更新，不另写版本同步脚本。
成员使用 Cargo 原生的版本继承；CI 的 `--locked` 构建负责拒绝过期锁文件。
旧 release PR 若早于 workspace 结构变更，应重新生成后再合并。

`plico new` 创建的独立用户应用有自己的版本，不随框架一起修改。包版本不代替热重载协议或 ABI 的兼容性检查。
统一包版本不改变协议版本；目前通过 release-plz 管理 Git-only 发布。

## Git-only release

`.github/workflows/release.yml` 在 main 上按提交等待 CI 成功。后续推送不会取消
其他 main 提交的 CI。即使 main 已前移，`release` 仍检出通过 CI 的原提交，
并确认它仍在 main 历史中。只有当前 main 的成功检查可触发下一轮 `release-pr`。
如果发版提交的 CI 被手动取消，请重跑该提交的 CI。
普通提交只创建或更新 release PR；合并 `release-plz-*` 分支的 PR 后，才创建统一的
`vX.Y.Z` tag 和 GitHub Release，说明来自根 changelog。也可在 main 手动运行
Release workflow。合并 release PR 前必须确认它已与最新 main 同步且 CI 通过；
建议 main 的分支保护要求 PR 在合并前保持最新，避免新增成员与版本更新合并后产生过期锁文件。

所有成员继承 workspace 版本，不发布 crates.io，也不需要 registry token。
只由 `plico-cli` 创建 tag 和 GitHub Release；公开标题使用 Plico，CLI 只是内部发布锚点。
已有框架包显式启用 `release = true` 与 `git_only = true`，并通过 CLI 的
`changelog_include` 汇总变更到根 `CHANGELOG.md`。即使只修改框架包，也会触发统一版本更新。

workspace 默认 `release = false`、`git_only = false`、`publish = false`。
应用、examples 和新增包自动跟随根版本，但不独立分析发布历史，无需新增排除项。
release-plz 0.4.x 会在筛选发布包前重建 git-only 基线；如果旧 tag 不含新增包，
默认对所有包启用 git-only 会导致 `cannot find package`。
因此新增框架包先保持默认配置，等首个包含它的统一 tag 创建后，再显式启用上述两项
并加入 `changelog_include`。不改写历史 tag，也不维护额外的包发现脚本。
本地验证在独立 checkout 运行 `release-plz update`，避免污染开发中的版本和 changelog。

仓库 Settings → Actions → General 必须允许 Actions 创建 PR。
workflow 默认使用 `GITHUB_TOKEN`；它创建的 release PR 不会自动触发后续 CI。
如果需要 release PR 和 tag 自动触发其他 workflow，配置仓库 secret
`RELEASE_PLZ_TOKEN`，使用仅对本仓库拥有 Contents 与 Pull requests 读写权限的
fine-grained PAT，workflow 会优先使用它。没有这个 secret 时，可由维护者手动
关闭并重新打开 release PR 以触发 CI。这里不需要设置任何 Cargo registry secret。

需要预览版本更新时，在独立 checkout 中直接运行官方命令：

```sh
mise exec -- release-plz update
cargo check --locked -p plico-cli
git diff -- Cargo.toml Cargo.lock CHANGELOG.md
```

`release-plz update` 会修改该 checkout 的版本与 changelog，但不会创建远端 PR、
推送 tag 或发布 crate。不另维护一套发布模拟器。

## 确定性的应用测试

优先使用 [Rust 测试协议](testing.md)：`plico_runtime::testing::Tester` 驱动真实声明、布局和输入路径，
以角色和名称定位控件，用虚拟时钟推进动画，不依赖桌面坐标、系统焦点或 sleep。
开发宿主的 headless 命令复用同一个 dispatcher，不另写一套事件逻辑。
修改缓存、局部布局、Scene 编码或 hit-test 时，为最小场景增加 `DifferentialTester` 回归，
让长期增量实例与冷启动完整重放实例保持一致；性能测试与该正确性 oracle 分开运行。

普通 CI 不运行桌面自动化。这些 Python 窗口脚本只保留为本地验收工具，
不提供额外的全量 CI 开关。

## Development build profiles

Workspace framework crates keep `opt-level = 1` and incremental compilation.
Gallery and Warden use application-only `opt-level = 0` for faster UI iteration.
Workspace debug information is `line-tables-only`; non-workspace dependencies keep
`opt-level = 2` with `debug = false`. The `plico new` template uses opt 0 for its
application, optimized dependencies, and the same debug-information policy.
The wildcard package rule does not affect workspace members.

The measured Gallery edit/build median fell from about 3.74 s to 1.25 s with this
combination; see [build experiments](experiments/rust-build-latency.md). These are
warm UI edits, not first-build or release-performance guarantees. Changing a
profile rebuilds affected crates. Release settings are unchanged.

Line tables retain useful source locations in backtraces, but inspecting local
variables and complex types requires full debug information. Temporarily set
`--config 'profile.dev.debug=2'` for workspace debugging, and add a package-specific
`debug=2` override when debugging a third-party dependency. Dependency optimization
can increase first-build time compared with opt level 1.
