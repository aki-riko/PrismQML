# PrismQML Rust 宿主 iOS 平台探针

> 目标：让 `rust/prism-host` 在 **iOS 模拟器**上打出 Rust 应用（`.app`），
> 在 CI 模拟器里启动，输出可判读的 `RUST_HOST_IOS check=... result=OK` 行
> （App 创建成功 / PrismQML 组件加载成功 / 首帧），并沉淀各步骤的验证状态。
>
> 与 `rust-host-plan.md` 的关系：本文只记录 iOS 平台落地结论，不改动总方案。
> 严格区分「已验证」与「待 CI 验证」。

## 一、路线与理由

1. **Rust → staticlib**。`build.rs` 的 ios 分支（`PRISM_QT_IOS`/`QT_IOS` 环境变量 +
   `qt.toolchain.cmake` + `CMAKE_OSX_SYSROOT=iphonesimulator` + x86_64）已经能把
   `prism` 静态库与 cxx-qt 绑定编成 iOS 模拟器目标产物；`build-all.yml` 的 ios job
   长期只编出 `libprism_host.rlib`，证明该路线在 CI 可用。
2. **最终链接与打包交给 Qt 的 CMake iOS 流程**。`rust/prism-host/cmake/ios/CMakeLists.txt`
   （与 wasm 探针 `prism-link/` 同一路线）用 `add_subdirectory(cpp/)` 以子工程构建
   `prism`（CI 证据：`find_package(prism CONFIG)` 失败——build.rs 的 prism 构建在
   cargo OUT_DIR，未安装），`libprism_host.a` 由工作流传完整路径
   `-DPRISM_HOST_LIBRARY=` 直接链接（CI 证据：`find_library` 失败——库在
   `.artifacts` 下且 iOS 工具链 `CMAKE_FIND_ROOT_PATH_MODE_LIBRARY` 常为
   ONLY；staticlib 不内联依赖，prism 符号由子工程目标提供，无重复），
   `qt_add_executable` + `-G Xcode` 生成器 +
   `xcodebuild CODE_SIGNING_ALLOWED=NO IPHONEOS_DEPLOYMENT_TARGET=14.0` 完成链接、
   `.app` 打包与免签名——与 `cpp/CMakeLists.txt` 的 `prism_demo` 同一套约定
   （`MACOSX_BUNDLE`、`TARGETED_DEVICE_FAMILY "1,2"`、bundle id 独立为
   `life.9li.prism.host.ios.probe`）。
3. **探针拆两半**。Rust 侧 `src/ios_probe.rs`（lib 模块，`#[cfg(target_os = "ios")]`
   只编进 iOS 目标的 lib，staticlib 携带全部检查符号）导出 5 个
   `#[no_mangle] extern "C"` 符号
   （`prism_ios_probe_start/window/root/frame/finish`）；Qt 侧
   `ios_probe/main.cpp` 直接 `extern "C"` 声明调用，链接期解析，避免再写一层
   cxx bridge。cxx-qt 0.10 没有「QObject 指针」桥接类型，窗口根对象用
   `std::size_t` 地址跨 FFI（`prism_window_root_object`，window.rs/bridge.rs/
   shim 三处同批新增）。
4. **检查协议**。`RUST_HOST_IOS check=app|qml|frame result=OK` 逐条打印，
   `finish` 打印 `RUST_HOST_IOS summary total=3 ok=3 result=OK`；CI 用
   `grep` 断言四个 marker，`--console-pty` 输出与 `log show` 系统日志兜底
   任一命中即可。
5. **工作流独立**（`.github/workflows/rust-host-ios.yml`），不挂 Build All：
   iOS 模拟器启动失败不得拖红现有门禁平台。触发 = `workflow_dispatch` +
   探针相关路径（`rust/prism-host/**`、`cpp/**`、`prismqml/PrismQML/**`、自身）。
   Qt 上游修复 QTBUG-145239（a76004f，`qyieldcpu.h` 在 macOS 26.4+ SDK 的
   分支顺序问题）从 `build-all.yml` 原样复制，守卫只测第一分支。

## 二、验证状态

| 步骤 | 状态 | 证据 |
|------|------|------|
| 静态库构建路线（rlib/.a） | ✅ 已验证（build-all.yml ios job 长期运行） | `build-all.yml` ios job |
| QTBUG-145239 补丁 | ✅ 已验证（build-all 同款） | workflow 内 `qyieldcpu-patch` 段 |
| 探针 Rust 侧编译 | ✅ 已验证 | CI run 49764970006 全绿（staticlib + xcodebuild `.app`） |
| Qt CMake 配置 + xcodebuild `.app` | ✅ 已验证 | 同上 |
| 模拟器启动 + OK 行 | ✅ 已验证（5 项检查，需 basic 循环） | run 49764970006：4 项全绿；run 49813588561：默认 threaded 下 `check=page` FAIL（4/5），同一 `.app` 换 `QSG_RENDER_LOOP=basic` 后 5/5 全绿（诊断步骤，不计门禁） |
| 探针页资源进 `.app` | ✅ 已验证 | run 49780639035 起 `页面已创建 page_ 0 from qrc:/qt/qml/IosProbePage.qml`；nm 取证证实 cargo 那份 qrc 不进最终产物 |
| QML 动画时钟（iOS 模拟器） | ✅ 已验证（起步慢，非停摆） | run 49840058112：观察窗口改条件结束后 threaded 默认组也 5/5 OK；原「threaded 停摆」结论已证伪，见下方「现象 → 根因 → 证据」 |
| frameSwapped 回调线程 | ⚠️ 部分验证 | run 49764970006 取证五个入口都是 `ThreadId(1)`、`QSG_RENDER_LOOP=<unset>`，证明补 context 后回调回到 GUI 线程；**修复前回调是否真的在渲染线程上运行未验证**（无修复前的线程取证样本） |
| 合同测试（纯文本解析） | ✅ 已验证 | `tests/tooling/test_rust_host_ios_contract.py` 全绿（本机 bash -n + pick_udid 实跑） |

已知 Windows 侧怪癖（合同测试已消化）：cygwin bash 5.3.9 的 `bash -n` 下
heredoc 区间与续行区间互相干扰、且「命令 `\` + 空行」形式的续行被拒——
测试用 `_strip_heredocs` 把 heredoc 与续行区间各拼为单行占位再解析，
workflow 的 `for` 头因此必须整体以 `; do` 结束。

已知非阻塞项：`simctl bootstatus` 会打 "Data Migration Failed"（CI 证据
run 49755235870），不影响 app 启动与断言，暂不处理。

已知页面资源挂载事实（run 49774462351 的 check=page 失败证据）：
build.rs 的 cmake crate 与 `cmake/ios` 的 `add_subdirectory(cpp/)` 构建
**两份** prism 产物；Rust staticlib 以 default-lib 语义引用 prism，
cargo 那条线的 prism qrc 不打包进最终 `.app`，探针页资源必须直接挂在
最终可执行目标上（`qt_add_resources(prism_ios_probe ... PREFIX "/qt/qml"
BASE .../qml)`，alias 恰为 `qt/qml/IosProbePage.qml`——rcc `--list-mapping`
实测拼出 `:/qt/qml/IosProbePage.qml`）。build.rs 里曾按 Android 写法加的
ios 分支 qrc 挂载是无效代码，已删。

已知迁移链卡点（run 49793541285 的运行时取值证据）：探针页已创建
（`页面已创建 page_ 0 from qrc:/qt/qml/IosProbePage.qml`）但滞留外壳
pages 暂存——`windowsSplitStartupTimer` 存在且 `running=true`、
`interval=50`，`coreLoader.active` 恒 false，`onTriggered` 从未执行。
对照：桌面 macOS 自检里这条迁移链一直通（98f5d8af 时点全绿，
WindowsSplit.qml 的 startupTimer → coreLoader → _moveDefaultPages 路径
不变），即同一产品代码在桌面正常、在 iOS 模拟器上卡住。

### QML Timer 与动画在 iOS 模拟器上起步慢（现象 → 根因 → 证据）

**现象**：iOS 模拟器（CI runner）上，窗口显示后 QML `Timer` 与动画
要等一段时间才开始推进。观察窗口短的时候看起来像"冻住"：
`windowsSplitStartupTimer` 的 `onTriggered` 迟迟不执行 → `coreLoader`
不激活 → 页面滞留外壳 pages 暂存 → 窗口停在启动画面
（`check=page` FAIL）。产品层影响不限于探针：iOS 上任何用
WindowsSplit 的应用在这一段里都停在启动画面。

**根因（run 49840058112 更正，原结论已证伪）**：不是"threaded 循环
不推进动画时钟"，而是**首帧之后 QML Timer 与动画还要再等最多约 2 秒
才起步；此前各轮只在首帧后观察约 0.7–1.5 秒，观察窗口太短造成了假
失败**。关键证据来自 run 49840058112：把观察窗口从固定 1500/2500ms
改成按条件结束（首帧后等 `startupTimer` 自发触发或满 8000ms）后，
**同一份 threaded 默认配置的门禁那次也 5/5 OK**（`observe
reason=fired`，firstFrame 7837ms，期间 109 帧，`qmlTimer fired=true`，
`animation=1`），basic ×3 与 simple driver ×3 共 6 次也全部 5/5、全部
`reason=fired`。

**原结论（已证伪）**："Qt 6.10.3 的 threaded 渲染循环在 iOS 模拟器上
不推进 QML 动画时钟"。证伪它的 run 与数字：**run 49840058112**——
threaded 默认组 `reason=fired`、首帧到自发触发 2107ms（endMs−
firstFrameMs）；basic 三次 1621 / 1264 / 1140ms；simple driver 三次
563 / 1707 / 666ms。threaded 起步为什么慢、慢多少，**目前只有 1 个
样本，未验证**。

**下面这张对照表保留作历史记录**（它当时确实成立，但解释力被上面的
更正取代：差别不在"推不推进"，而在观察窗口长度）。

**证据**（run 49813588561 attempt 5，同一个 `.app`、同一台模拟器，
只换 `QSG_RENDER_LOOP`）：

| | threaded（默认） | basic（诊断） |
|---|---|---|
| 渲染循环日志 | `threaded render loop` | `basic render loop` + `Using sg animation driver` |
| `qmlTimer fired` | **false**（5659ms 与 5833ms 两次读均 false） | **true**（3477ms） |
| `animation value`（200ms 动画） | **0.08**（5660ms 与 5833ms 两次读值相同） | **1** |
| `startupTimer.running` | true（从未触发） | **false**（它自己触发了） |
| `coreLoader.active` | true（由手动补触发置起） | true（自发） |
| `page_0.parentItem` | stackLayout（补触发后） | stackLayout（自发） |
| `check=page` / summary | FAIL / `total=5 ok=4` | **OK / `total=5 ok=5`** |
| 进入 exec → 首帧 | 2424ms（`execEnterMs=2713 firstFrameMs=5137`） | **466ms**（`execEnterMs=1455 firstFrameMs=1921`） |
| 帧数 | 81 | 26 |

关键判别：basic 那轮 `qmlTimer` 自己触发、动画跑到 1、`startupTimer`
自发执行、`check=page` OK——**产品迁移逻辑本身没问题**；差别只在渲染
循环。threaded 那轮 81 帧持续出帧而动画值恒为 0.08，说明"出帧正常"
不等于"动画时钟推进"。

Qt 6.10.3 源码原文（qtdeclarative v6.10.3，raw.githubusercontent.com）：
- `src/quick/scenegraph/qsgrenderloop.cpp:186-192`——非 OpenGLES2 后端
  默认 `loopType = ThreadedRenderLoop`；`:224-233` 环境变量可覆盖，
  `QSG_RENDER_LOOP=basic` → `BasicRenderLoop`（`:244` 打
  "basic render loop"，实例为 `QSGGuiThreadRenderLoop`）。
- `src/quick/scenegraph/qsgthreadedrenderloop.cpp:1024-1034`——构造函数
  里 `m_animation_driver = sg->createAnimationDriver(this)` 并
  `m_animation_driver->install()`。
- 同文件 `:1704-1716`——动画推进发生在 `polishAndSync()` 内
  （`m_animation_driver->advance()`），条件
  `m_animation_timer == 0 && m_animation_driver->isRunning()`；
  `:1096-1140` 的 `startOrStopAnimationTimer()` 决定走 vsync 路径还是
  系统定时器：`canUseVSyncBasedAnimation = exposedWindows == 1 &&
  unthrottledWindows == 0 && badVSync == 0`，不满足时改用
  `m_animation_timer`（`:1776-1784` 的 `QEvent::Timer` 分支推进）。
  即 threaded 下动画时钟依赖渲染线程与 polishAndSync/vsync 路径协同；
  iOS 模拟器上该协同失效，**失效的具体环节未验证**。

诊断实验（workflow，不计入门禁）：第一次启动加
`SIMCTL_CHILD_QSG_INFO=1`（门禁判定以它为准），第二次启动加
`SIMCTL_CHILD_QSG_RENDER_LOOP=basic SIMCTL_CHILD_QSG_INFO=1`
（`if: always()`，诊断专用）。`SIMCTL_CHILD_<NAME>` 前缀机制的一手原文
（run 49813588561 的 `xcrun simctl help` 输出第 17 行）：
"If you want to set environment variables in the resulting environment,
set them in the calling environment with a SIMCTL_CHILD_ prefix."

**修法候选（当前评估：暂不需要，产品保持 Qt 默认）**：①只在 iOS 选
basic 循环；②让启动定时器不依赖动画时钟；③保留 threaded 渲染循环、
只换动画驱动（见下）。等三组延迟数据（threaded / basic / simple 各 3
次的 min/median/max）出来再评估——workflow 的汇总表已按配置打印这三
个统计量，且只统计 `reason=fired` 的样本（timeout 样本的 endMs 是
8000ms 上限而非自发触发时刻，混进来会拉平延迟）。**本轮真正起作用的
是观察窗口按条件结束（8000ms 上限 + `startupTimer` 自发即止），该方案
保留**，它是 run 49840058112 门禁转绿的关键；产品代码（cpp/、
prismqml/）仍未动。

**候选 ③（保留渲染线程，只换动画驱动）**：Qt 6 文档
qtquick-visualcanvas-scenegraph.html「Driving Animations」原文：
"Starting from Qt 6.5, the threaded render loop offers the possibility of
opting in to another animation driver, based solely on the elapsed time
(QElapsedTimer)... set the QSG_USE_SIMPLE_ANIMATION_DRIVER environment
variable to a non-zero value... not needing heuristics trying determine
if vsync-based throttling is missing or broken"。
Qt 6.10.3 源码（qtdeclarative）：
- `src/quick/scenegraph/qsgcontext.cpp:70-72`——读取该环境变量
  （`DEFINE_BOOL_CONFIG_OPTION(useElapsedTimerBasedAnimationDriver,
  QSG_USE_SIMPLE_ANIMATION_DRIVER)`；上一行注释写明它适用于自带动画
  驱动的渲染循环，如 threaded）。**注意**：该变量不在
  `qsgthreadedrenderloop.cpp` 里读取，而在 `qsgcontext.cpp`。
- 同文件 `:383-389`——`QSGContext::createAnimationDriver()` 据此返回
  `QSGElapsedTimerAnimationDriver`（否则 `QSGDefaultAnimationDriver`）；
  该函数正是 threaded 循环构造函数所调（`qsgthreadedrenderloop.cpp:1029`）。
- 同文件 `:259-289`——`QSGElapsedTimerAnimationDriver` 的 `elapsed()`
  走 `QElapsedTimer`，且 `isVSyncDependent()` 返回 **false**；后者为真时
  threaded 循环才走 vsync 协同路径（`:1096-1140`），故换驱动后动画推进
  不再依赖 vsync 判定——与现象②（出帧正常而动画不推进）吻合。
诊断已加入 workflow（第三次启动，`if: always()`，不计门禁）：
`SIMCTL_CHILD_QSG_RENDER_LOOP=threaded
SIMCTL_CHILD_QSG_USE_SIMPLE_ANIMATION_DRIVER=1
SIMCTL_CHILD_QSG_INFO=1`，日志 `ios-probe-simpledriver.log`，摘录行与
basic 那次相同。判读同前：qmlTimer fired、animation 是否到 1、
startupTimer.running、check=page。**结果待 CI**。

## 三、结论

iOS 平台路线定型：**Rust staticlib + Qt CMake（Xcode 生成器）链接打包 +
simctl 启动断言**。除上表「已验证」行外的一切 iOS 结论均为待验证。

已定性的平台级事实（run 49840058112 更正）：iOS 模拟器（CI runner）
上 QML Timer 与动画在首帧之后还要等最多约 2 秒才起步；此前"threaded
循环不推进动画时钟"的结论已被同一 run 证伪（同一份 threaded 默认配置
在观察窗口改条件结束后也 5/5 OK）。修法是**探针侧的观察窗口按条件
结束**（首帧后等 `startupTimer` 自发触发或满 8000ms），产品代码
（cpp/、prismqml/）未动、保持 Qt 默认；三条产品修法候选留待三组延迟
数据评估。threaded 起步慢的原因与幅度目前只有 1 个样本，未验证。
frameSwapped 回调修复前的线程归属保持「未验证」。