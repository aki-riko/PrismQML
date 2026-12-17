# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

# Rust 宿主 Android 平台说明
# Rust host Android platform notes

> 本文记录 Rust 宿主（`rust/prism-host`）在 Android arm64-v8a 上的路线选择、
> 打包方式与验证边界。总方案见 `docs/rust-host-plan.md`（该文件不改，
> 平台细节单独成文）。
> 本文严格区分「已验证」与「待 CI 验证」。

## 一、路线选择：Rust staticlib + CMake 链接（否掉 ABI 后缀路线）

### 1.1 问题

`docs/rust-host-plan.md` 第六节第 1 条：cxx-qt 0.10 的 bin/测试链接受
`-lQt6*` 不带 Android ABI 后缀的限制。源码证据（qt-build-utils 0.10）：

- `src/installation/shared.rs` 的 `link_for_qt_modules` 对每个模块
  `println!("cargo::rustc-link-lib={link_lib}")`，`link_lib` 形如
  `Qt{major}{module}`（如 `Qt6Core`），**没有任何可配置入口**追加
  `_arm64-v8a` 后缀；
- `find_prl_for_qt_module` 只在**找 .prl 文件**时按
  `_arm64-v8a/_armeabi-v7a/_x86/_x86_64/""` 顺序回退——说明上游知道
  ABI 后缀的存在，但链接名生成处（同一函数）没有做同样的事；
- 唯一的 feature `link_qt_object_files` 只影响 cc 侧对象链接，不改
  rustc 链接名。

Qt for Android 的库名带 ABI 后缀（`libQt6Core_arm64-v8a.so`），因此
**cargo 直接链接 bin 在 Android 上必然失败**，路线 (b)（让 cxx-qt 链接名
带后缀）在 0.10 里没有入口，除非 fork。

### 1.2 选择：路线 (a)

Rust 宿主编为 **staticlib**（`cargo rustc --lib --crate-type staticlib`，
build-all.yml android job 已有该产物），最终链接交给 Qt 的 CMake Android
打包流程：`qt_add_executable` + androiddeployqt，与 `prism_demo_make_apk`
同一流程。CMake 侧持有全部 ABI 后缀知识，Rust 侧零改动。

实现位于 `rust/prism-host/cmake/PrismRustAndroid.cmake`，最小 CMake 入口为
`rust/prism-host/cmake/android/CMakeLists.txt`（独立子目录，cargo/rustc 与
Windows 构建路径都不会误用），由新工作流
`.github/workflows/rust-host-android.yml` 以
`qt-cmake -S rust/prism-host/cmake/android` 驱动：

1. `prism_host_android_rust` 自定义目标：经 cargo 编 staticlib，
   `CARGO_TARGET_DIR` 钉到构建目录下固定目录，
   `BYPRODUCTS` 声明 `libprism_host.a`；
2. `prism_host_android` 可执行：`src/prism_host_android_main.cpp`（入口
   包装器，Java 侧 QtActivityLoader → `prism_host_android_main` →
   Rust `prism_app_main`）+ 两个静态归档（Rust cxx-qt 归档 + prism 归档）；
   探针 bin 在 Windows 上也必须干净编过（crate 级
   `cfg_attr(not(target_os="android"), allow(dead_code))` + 非 Android 占位
   main，参考 iOS 会话的做法）；
3. `prism_host_android_make_apk`：Qt 6.5+ 对 Android 可执行自动提供的
   androiddeployqt 打包目标，产出 APK。

### 1.3 三个已核实的坑（源码/既有 CI 证据）

- **prism 的 qrc 资源保留**：`prism` 静态库内嵌 `prismqml_components`
  qrc（`cpp/src/Registry.cpp` 的 `QT_DECLARE_EXTERN_RESOURCE` +
  `QT_KEEP_RESOURCE`）。qrc 资源只有在其 TU 被链接器保留时才注册。cxx-qt
  以 `+whole-archive` 链接 call-init TU（cxx-qt-build 0.10
  `build_initializers`），因此 Rust bin 链接时该 TU 保留、prism 资源在
  APK 内注册成立；CMake 最终链接同样把两个归档整链进去。
- **default-lib 语义**：cxx-qt 归档以 default-lib 方式引用 prism
  （build.rs 的 `rustc-link-lib=static=prism`）。最终链接由 CMake 重排
  归档顺序时该机制可能失配，故 CMake 侧显式
  `target_link_libraries(prism_host_android PRIVATE prism)` 补回。
  曾考虑在 build.rs 发 `rustc-link-arg=/nodefaultlib:prism`，查证 cargo
  文档后删除：`rustc-link-arg` 只作用于 benchmarks、binaries、cdylib、
  examples 与 tests，staticlib 不经过该步骤，参数本就不生效；且
  `/nodefaultlib:` 是 link.exe 语法，ld.lld 不认。
- **探针检查的采样方式（CI run 49381062593 教训）**：类型化 API
  （`window.rs`/`app.rs`）**没有**根对象访问器，也没有
  `on_status_change`/`on_exposed_change`/`on_app_quit` 之类的回调——首版
  android_probe 凭空编了这三个方法，Windows `cargo build --release`（编所有
  bin）直接红。现有回调只有 `App::on_pause/on_resume` 与
  `Window::on_bottom_item_clicked/on_current_page_changed/
  on_caption_action_triggered/on_closing`（grep 验证）。因此探针改为：
  `on_resume`（AppLifecycleBridge，Android 切回前台即触发）里轮询
  `qmlLoaded`（C++ `rootObject()`，未暴露前以 `Window::is_valid` 代替）与
  `windowVisible`（C++ `rootObject()->visibility`，移动端 show() 以全屏
  可见性呈现），`exec()` 返回后按计数输出 summary。TODO：暴露
  `rootObject()`/错误列表后换成真实采样。
- **宿主 qmake**：android kit 的 `bin/qmake` 是构建机包装脚本；与
  build-all.yml android job 相同，给 cargo 宿主 qmake + 绝对路径
  qt.conf（host moc/rcc）。

### 1.4 探针页面

`rust/prism-host/qml/AndroidProbePage.qml`（`Fluent.Enums`/`Fluent.Button`）
随 `prism` 生成的 qrc 打包，alias `qt/qml/AndroidProbePage.qml`，探针以
`qrc:/qt/qml/AndroidProbePage.qml` 加载。`build.rs` android 分支
（`ANDROID_PROBE_QML` 常量）与合同测试双向钉死该路径。

## 二、CI 门禁

`.github/workflows/rust-host-android.yml`（`workflow_dispatch` + push paths
`rust/prism-host/**`、`cpp/**`、`prismqml/PrismQML/**` 与该文件本身；
build-all.yml 的 android job 不动，仍负责库产物与 C++ demo APK）：

1. Qt 6.10.3 desktop host + android_arm64_v8a kit（与 build-all.yml 相同
   的 all_os 安装方式）；
2. `qt-cmake -S rust/prism-host` configure；
3. `prism_host_android_make_apk` 打 APK（artifact
   `rust-host-android-rust-apk`）；
4. `reactivecircus/android-emulator-runner@v2`（API 34）启动模拟器，
   `adb install` + `monkey` 启动，logcat 判读。

检查行（tag `RUST_HOST_ANDROID`，logcat）：

```text
RUST_HOST_ANDROID check=app result=OK      # prism::App 创建成功
RUST_HOST_ANDROID check=qml result=OK      # QML 引擎无加载错误且根窗口已创建
RUST_HOST_ANDROID check=window result=OK   # 窗口 exposed（首帧语义）
RUST_HOST_ANDROID check=summary result=OK total=3 passed=3
```

合同测试：`tests/tooling/test_rust_host_android_contract.py`（纯文本解析，
不依赖 PyYAML）。

## 三、验证状态

### 3.1 最终状态（2026-12-16，CI run 49810449977 全绿）

| 平台/形态 | 状态 | 证据 |
|---|---|---|
| x86_64 模拟器实跑 | ✅ 通过 | run 49810449977：`check=app/page/qml/window result=OK`、`summary result=OK total=4 passed=4`，job success |
| arm64-v8a 构建 | ✅ 通过 | 同 run 的 arm64 matrix 分支打出 APK 并上传 artifact |
| arm64-v8a 真机实跑 | ✅ 通过（2026-12-17，手动） | main ac396d44 的 run 50004136676 产出的 arm64-v8a APK，一次性 debug 密钥签名后装到 OnePlus PKG110（Android 17 / API 37，`ro.product.cpu.abilist=arm64-v8a`）；冷启动 3 次均 `check=app/qml/window/page result=OK`、`summary result=OK total=4 passed=4`，每次启动后约 4 秒出 summary，crash 缓冲区 0 行，前台 Activity 为 `QtActivity`；截图可见标题栏、"Rust host on Android" 页面与底部导航。非门禁：CI 无真机，此结论不随后续提交自动复验 |
| `armeabi-v7a` | 未验证 | — |

### 3.2 这一路踩过的坑（现象 → 根因 → 证据）

| 现象 | 根因 | 证据 |
|---|---|---|
| Windows `cargo build --bins` 报 LNK1181 android.lib | 未门控的 `#[link(name="android")]` 使链接器找 android.lib；`cargo check` 不做链接所以此前全绿 | CI run（Build All Windows）；本机 `cargo build --release --bins` 真链接复验 |
| `undefined symbol: prism_app_main` | CMake 最终链接只链了 prism 子工程，Rust staticlib 只在 BYPRODUCTS | CI run 49521972076；llvm-nm 证实归档内符号状态 |
| `undefined symbol: android_log_print` | 符号名错（NDK 真名 `__android_log_write`）且库错（liblog 而非 libandroid） | CI run 49521972076；android/log.h:102 原文 |
| Gradle `Unsupported class file major version 69` | runner 默认 JDK 25，Gradle 8.14.3 的 Groovy 不认 | CI run 49527045701；对齐 build-all.yml 的 setup-java temurin 17 |
| `Failed to find package system-images;android-34;default;x86` | API 34 无 x86 系统镜像 | CI run 49531385892；改 `arch: x86_64` |
| arm64 APK 装不进 x86_64 模拟器 | API 34 default 镜像无 ARM 翻译 | CI run 49535064130：`ro.product.cpu.abilist=x86_64`、`ro.dalvik.vm.native.bridge=0` |
| `INSTALL_PARSE_FAILED_NO_CERTIFICATES` | release APK 无签名 | CI run 49755235428；cpp/ANDROID.md:193-194 同款记录；一次性 debug keystore 签名 |
| Qt main-loop 线程 SIGSEGV rip=0 | Qt Android 插件 dlsym 字面 `main`，包装器入口却叫 `prism_host_android_main` | CI run 49764969455；qtbase v6.10.3 androidjnimain.cpp:411/414/468 原文 |
| `module "QtQuick.Window" is not installed` | androiddeployqt 的 qmlimportscanner 只扫目标源码目录（cmake/android 无 .qml） | CI run 49774462507；Qt6QmlMacros.cmake:4584-4594；`QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS` 指向 cpp/demo |
| qml/window FAIL 但 summary passed=3 | `poll_checks` 里 window 检查 FAIL 也无条件置满 | CI run 49774462507；改严格判定 + 单测 |
| `页面加载失败 page_ 0` 无原因行 | 多行消息被压成一条 logcat 条目；原因在 WindowNavigation.cpp:318-320 的独立 qWarning | CI run 49780639019/49784815456；消息处理器按 \n 拆行后原因行出现 |
| `diag qrc exists=false`、`/qt/qml` 下只有 PrismQML | `set_source_files_properties` 设在绝对路径而 FILES 是相对路径，alias 没对上，资源落到相对路径对应的 qrc 路径 | CI run 49789353995；照 iOS 14700703 写法（PREFIX "/qt/qml" + 绝对 BASE/FILES）后 `rcc --list-mapping` 实测 `:/qt/qml/AndroidProbePage.qml`，run 49810449977 全绿 |

### 3.3 历史验证记录（保留）

- **本机静态**：Windows `cargo check --release --example basic --features selfcheck`
  通过；`CARGO_CFG_TARGET_OS=android` 模拟下 `cargo check --lib` 通过；合同测试
  通过；qt-build-utils 0.10 源码证据（第一节）与 cxx-qt-build 0.10
  whole-archive 证据。
- **本机 Android target（2026-12-15）**：`cargo build --release --target
  aarch64-linux-android --lib` 全链路通过（libprism_host.rlib 32.7MB）。本机
  qmake 需 android kit qt.conf（DevicePaths 段在 Qt 6.10 的 qmake 下不生效，
  只留 [Paths] 指向 android kit、Host* 指向 host kit）；"Neither mold, lld,
  nor gold" 警告为本机 Windows 现象，CI Linux 用 NDK lld。
- **对照记录**：Android 上 WindowsSplit 的 50ms 启动定时器正常触发、页面已迁入
  （run 49810449977）——iOS 侧卡在同类定时器问题时可作对照证据（协调会话记录，
  本会话未做额外工作）。
