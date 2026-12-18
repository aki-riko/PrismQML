# PrismQML 发布指南

本文档保存发布操作细节；开发与架构铁律见 `AGENTS.md`。发布前必须同时遵守两份文档。

## 版本与远程

- `pyproject.toml` 的 `version` 与 `prismqml/__init__.py` 的 `__version__` 必须同步。
- 默认只递增四段版本号 `x.y.z.n` 的最后一段；前三段变更必须由维护者明确决定。
- Rust crate `prismqml` 的版本由 Python 版本换算，同一 `x.y` 内 `n` 不归零，见「Rust crate」一节。
- `prism` 指向 GitHub `git@github.com:aki-riko/PrismQML.git`，CI 与 PyPI 发布在此运行。
- `origin` 指向自建 Gitea `git@git.9li.life:Aquila/PrismQML.git`，不运行发布 CI。
- 发布提交和 tag 必须显式推送到 `prism`；需要同步 Gitea 时再显式推送 `origin`。

## 发布前验证

自动测试必须经 `scripts/test_process.py` 启动，不得直接启动原生失败夹具：

```powershell
.\.venv\Scripts\python.exe scripts\test_process.py --qt-platform offscreen --timeout 1500 -- .\.venv\Scripts\python.exe scripts\run_test_shards.py --full-suite --timeout 1200 --supervisor-timeout 1500
.\.venv\Scripts\python.exe scripts\test_process.py --qt-platform offscreen --timeout 180 -- .\.venv\Scripts\python.exe tests\qml\probe_all_components.py
ctest --test-dir .artifacts\cpp\desktop -L headless --interactive-debug-mode 0 --output-on-failure --no-tests=error
```

QML probe 的稳定合同是：

- 退出码为 0，错误数为 0。
- singleton 必须经真实 QML 引擎创建并读取，创建期 Qt warning、critical、fatal 为 0。
- required-property 跳过项必须与 probe 中声明的允许集合完全一致；不得在本文写死会随组件注册变化的 OK 数或总数。
- 出现非零结果时必须分析具体错误；需要判定新增回归时，在改动前基线 worktree 运行同一 probe 对比结果。
- 触摸适配改动必须额外运行 `--touch` 模式（注入 `isTouch=true` 的 `PlatformInfo`，让
  `Touch` 与 `Enums.controlSize` 走真实触摸分支）：

  ```powershell
  .\.venv\Scripts\python.exe scripts\test_process.py --qt-platform offscreen --timeout 180 -- .\.venv\Scripts\python.exe tests\qml\probe_all_components.py --touch
  ```

  同一条合同生效：退出码 0、错误数 0、required-property 跳过集合与默认模式完全一致。

Windows 原生 Mica 仅在显式配置 `-DPRISM_BUILD_NATIVE_TESTS=ON` 后运行：

```powershell
ctest --test-dir .artifacts\cpp\desktop -L native --interactive-debug-mode 0 --output-on-failure --no-tests=error
```

`tests/test_window_buttons.py`、QML 性能基准和 FPS 探针属于人工可视测试，不得混入自动门禁。Windows 可视性能验收只接受 D3D11，并必须核验实际图形 API；offscreen 仅用于零交互正确性回归。

### 设备像素比门禁（必跑）

`scripts/test_process.py` 默认的 `--qt-platform offscreen` 把设备像素比固定为 1.0，此时
`Math.round(value * dpr) / dpr` 等物理像素对齐全部退化为恒等操作，`dpr` 缩放也是空操作。
这会系统性掩盖一整类缺陷。已实测到的三个真实缺陷全部属于此类：150px 的越界预算以
152.67px 上屏、`syncPosition` 把采纳的 75 改写成 75.3333、滚轮命中坐标整体偏离目标。
它们在 offscreen 全部通过，仅在真实 1.5 设备像素比窗口上失败。

因此每个运行完整 offscreen 套件的门禁都必须额外运行该门禁，它以保证非整数设备像素比的
方式重跑物理像素相关文件：

```powershell
.\.venv\Scripts\python.exe scripts\test_process.py --qt-platform offscreen --timeout 900 -- .\.venv\Scripts\python.exe scripts\device_pixel_ratio_gate.py
```

- `QT_SCALE_FACTOR` 是宿主比例的**乘数**而非绝对值：1.5 dpr 桌面上设 1.5 得到 2.25。
  因此门禁只保证结果不可能落回 1.0，不承诺某个具体比例。
- 覆盖文件清单在 `scripts/device_pixel_ratio_gate.py` 的 `PHYSICAL_PIXEL_FILES`。新增以
  物理像素、dpr 缩放坐标或小数像素对齐表达合同的测试文件必须登记进去，否则会重新落入
  该盲区。
- 该门禁是增量覆盖：offscreen 套件照旧运行，二者不可互相替代。

## 提交、Tag 与 Release

```bash
git add -A
git commit -m "release: vx.y.z.n"
git tag vx.y.z.n
git push prism main
git push prism vx.y.z.n
gh release create vx.y.z.n --repo aki-riko/PrismQML --title "vx.y.z.n" --notes "..."
```

如需同步 Gitea：

```bash
git push origin main
git push origin vx.y.z.n
```

`git push` 使用 SSH 公钥；`gh release` 使用 GitHub token。不得在对话、命令记录或仓库中写入明文 PAT。使用 `gh auth login` 或进程环境中的 `GH_TOKEN`。

## CI 失败后的版本号处理

tag 推送后 `release.yml` 只有在 `quality_gate` 通过后才会执行 `publish`，因此质量门禁失败时
PyPI 上不会留下任何文件——这是判断能否复用版本号的唯一依据：

```bash
# 404 = 该版本在 PyPI 无任何文件, 允许复用; 200 = 已发布, 只能跳过该构建号
curl -s -o /dev/null -w "%{http_code}\n" https://pypi.org/pypi/prismqml/x.y.z.n/json
```

- **允许复用（不跳号）**：删除 Release 页与本地、两个远程的 tag，修复并推到 `main`，
  在同一版本号上重新打 tag 并推送，`release.yml` 会重新执行。只要 PyPI 仍为 404，
  同一次 tag 可以反复重打。
- **必须跳号**：PyPI 上已存在该版本的任何文件（含只上传成功一部分）时，同名版本与同名
  文件不可重复上传，只能递增构建号后重发；失败 tag 保留，不创建 Release 页。
- 重打 tag 属于 force push 类破坏性操作，必须由维护者明确决定；重打后需通知已抓取过该
  tag 的克隆执行 `git fetch --tags --force`，避免残留"同一版本号指向两个提交"。
- 门禁失败必须先修复根因，禁止用跳号或重打 tag 掩盖未修复的缺陷。

`build-all.yml` 的 `python_quality_linux` 在 `main` 推送时执行与 tag 门禁相同的 ubuntu
全量 Python 套件与 QML probe，使 Linux 专属缺陷在打 tag 之前暴露；新增平台相关断言时
必须保持该 job 与 `release.yml` 的 `quality_gate` 覆盖一致。

## CI 与 abi3

`.github/workflows/release.yml` 是正式构建与发布入口：推送 `v*` tag 后，三平台使用 cibuildwheel 构建 wheel 和 sdist，publish job 通过 PyPI Trusted Publishing 上传。普通提交不发布；`workflow_dispatch` 只构建不发布。

abi3 配置缺一不可：

1. `rust/Cargo.toml`：Pyo3 使用 `abi3-py39`。
2. `pyproject.toml` 的 setuptools-rust 扩展：`py-limited-api = "auto"`。
3. `pyproject.toml` 的 bdist_wheel：`py-limited-api = "cp39"`。

wheel 内 Windows 扩展应为无 Python 小版本后缀的 `prismqml_rs.pyd`；出现 `prismqml_rs.cp3XX-win_amd64.pyd` 表示退化成单版本 wheel。本地构建只用于诊断，正式产物由 CI 生成和发布。

### 崩溃运行时

三平台 wheel 都内置 sentry-native（Crashpad）崩溃运行时，位于 `prismqml/_native/crash/`：

- cibuildwheel 的 `CIBW_BEFORE_BUILD` 先运行 `scripts/build_crash_runtime.py`，按
  `scripts/crash_runtime_pin.json` 固定的提交构建；`PRISM_REQUIRE_CRASH_RUNTIME=1` 使 `setup.py`
  在运行时缺失时直接失败，不会产出缺运行时的 wheel。
- `validate_dist.py --expect-crash-runtime` 在单平台构建后和 publish 前各校验一次文件清单与 POSIX
  handler 可执行位；`tests/crash_reporter_probe.py` 在安装后的 wheel 上让两个应用各崩溃一次，
  要求各自目录留下且仅留下 1 份 dump。
- Linux 上 Crashpad 即使 `SENTRY_TRANSPORT=none` 也链接 libcurl，auditwheel 会把 libcurl 及其依赖
  （含 manylinux_2_28 的 OpenSSL 1.1.1）打进 wheel。运行时不发起网络请求，但安全扫描会报告这些库；这是
  已评审的取舍，不要用 `--exclude` 静默改变。
- 升级 sentry-native 时同时修改 pin 文件的 tag 与完整 commit。sdist 不含运行时，从 sdist 安装时
  `install_crash_reporter()` 返回 `False`。

## Rust crate

`rust/prism-host/` 以 crate 名 `prismqml` 发布到 crates.io。它的 `build.rs` 编译
`cpp/` 下的 C++ prism 库并内嵌 `prismqml/PrismQML`，二者都在 crate 目录之外，因此
不能在 `rust/prism-host/` 里直接 `cargo publish`：

```bash
python scripts/stage_rust_crate.py --print-dir   # 输出暂存目录
cd .artifacts/rust/crate-stage/prismqml
cargo package --locked                           # 隔离编译打出的包
```

- `scripts/stage_rust_crate.py` 只复制 git 跟踪文件，把 C++ 与 QML 源码放进
  `vendor/`；`build.rs` 在 `vendor/` 存在时优先使用它。
- `rust-host-desktop.yml` 的 Linux job 每次推送都跑上面的 `cargo package`，失败即说明
  vendor 文件集缺漏；`tests/tooling/test_rust_crate_publish_contract.py` 锁定文件集与
  `build.rs`、`cpp/CMakeLists.txt` 的对应关系。
- crate 版本跟随 Python 版本：SemVer 只有三段，Python 版本 `x.y.z.n` 对应 crate 版本
  `x.y.n`（如 `0.9.0.7` → `0.9.7`）。每次改 `pyproject.toml` 版本时同步改
  `rust/prism-host/Cargo.toml` 与 `rust/prism-host/Cargo.lock`、`rust/prism-host/wasm/Cargo.lock`
  里 `prismqml` 的版本；`test_rust_crate_publish_contract.py` 校验三处一致。
- 因此**同一 `x.y` 内构建号 `n` 只增不归零**（升 `z` 时 `n` 继续累加，如 `0.9.0.7` 之后是
  `0.9.1.8`），否则 crate 版本会倒退或撞号。升 `x` 或 `y` 时 `n` 可以从 0 重新开始。
- `publish_crate` 排在 PyPI `publish` 之后：PyPI 失败时不发 crate。若 PyPI 成功而 crate
  失败，修复后在 Actions 里重跑失败的 job，不改版本号。
- `release.yml` 的 `publish_crate` 在 `v*` tag 上用 crates.io Trusted Publishing 发布，
  不保存长期 token。首次发布前必须由维护者完成：
  1. 在 crates.io 用 GitHub 账号登录，本机 `cargo login` 后在暂存目录执行一次
     `cargo publish --locked`（Trusted Publishing 只能在 crate 已存在后配置）。
  2. 在 crates.io 的 `prismqml` 设置里添加 Trusted Publisher：仓库
     `aki-riko/PrismQML`、workflow `release.yml`、environment `crates-io`。
  3. 在 GitHub 仓库设置里创建 environment `crates-io`。

## 下游生效

发布 PrismQML 不会自动更新下游应用。Gitora、quicksketch、Kaleidos 等各自使用独立虚拟环境，必须升级依赖并重新打包：

```bash
pip install -U prismqml==x.y.z.n
```

打包应用会把 PrismQML 嵌入产物，旧产物不会自动获得修复。若曾为热修直接修改下游虚拟环境中的包副本，发布前必须检查并对齐所有副本。

## 包命名

- PyPI 分发名和 Python 导入名：`prismqml`
- QML 模块名：`PrismQML`
- Rust 扩展名：`prismqml_rs`（Python 加速扩展，不发布到 crates.io）
- Rust 宿主 crate 名：`prismqml`（目录 `rust/prism-host/`，发布到 crates.io）
- 旧名 `fqml`、`fluentqml`、`FluentQML` 不得重新引入；图标集路径、`as Fluent` 别名和 Fluent Design 致谢除外。
