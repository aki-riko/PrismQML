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
| 模拟器启动 + OK 行 | ✅ 已验证（4 项检查） | run 49764970006：`check=app/window/qml/frame` 全 OK，`summary total=4 ok=4`；check=page 与 total=5 待下一次 CI |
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
不变），即同一产品代码在桌面正常、在 iOS 模拟器上卡住。QML Timer 与
动画时钟同源（Qt 文档 qml-qtqml-timer.html："The Timer type is
synchronized with the animation timer."）；动画时钟在 iOS 模拟器上是否
推进未验证，区分性实验（cppTimer/qmlTimer/动画值/手动补触发四项对照）
已加入探针，等下一轮 CI 判读。

动画时钟停摆已定性（run 49809724367 的时刻取证）：
```
cppTimer 设定 4174 → 进入 exec 4182 → 首帧 7326 → cppTimer 触发 7882
qmlTimer fired=false（7882 与 8005 两次读均 false）
animation value=0.08（7884 与 8005 两次读值相同：200ms 动画只走一小步）
frameCount=76、sceneGraphInitialized=1、exposed=1（持续出帧）
```
两个现象：①进入 exec 到首帧之间约 3.1 秒事件循环未处理任何事件
（50ms 的 cppTimer 直到首帧后才触发）；②持续出帧但动画时钟不推进，
依赖它的 startupTimer 与 qmlTimer 从不触发。手动补触发后迁移成功，
再次证明产品迁移逻辑本身没问题。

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
  即 threaded 循环下动画时钟的推进依赖渲染线程与 polishAndSync/vsync
  路径的协同——iOS 模拟器上出帧正常而动画不推进，与该协同失效一致
  （**具体失效环节未验证**，需 basic 循环对照实验确认）。

诊断实验（workflow 已加，未计入既有门禁）：第一次启动加
`SIMCTL_CHILD_QSG_INFO=1`（门禁判定仍以它为准），第二次启动加
`SIMCTL_CHILD_QSG_RENDER_LOOP=basic SIMCTL_CHILD_QSG_INFO=1`
（`if: always()`，诊断专用）。`SIMCTL_CHILD_<NAME>` 前缀机制在
runner 上现取 `xcrun simctl help launch/spawn` 文本作证据，不凭记忆
断言。判读：basic 那次 qmlTimer fired=true 且动画值能到 1 → 锁定
threaded 渲染循环在 iOS 上的动画驱动问题。修法候选（都会改变产品
行为，须先报协调会话/用户）：只在 iOS 选 basic 循环，或让启动定时器
不依赖动画时钟。

## 三、结论

iOS 平台路线定型：**Rust staticlib + Qt CMake（Xcode 生成器）链接打包 +
simctl 启动断言**（run 49764970006 模拟器 4 项检查全绿）。除上表
「已验证」行外的一切 iOS 结论均为待验证；frameSwapped 回调修复前的线程
归属保持「未验证」。