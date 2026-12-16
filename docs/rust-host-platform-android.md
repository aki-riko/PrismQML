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

- **已验证（本机静态）**：
  - Windows 侧 `cargo check --release --example basic --features selfcheck`
    通过（build.rs 改动不回归 Windows/iOS 分支；`cargo check` 会完整执行
    build.rs，含 prism CMake 构建）；
  - 以 `CARGO_CFG_TARGET_OS=android CARGO_CFG_TARGET_ARCH=aarch64` 模拟
    android 分支后 `cargo check --lib` 通过（android_probe 编译与 build.rs
    android 分支语法/断言成立；链接期验证仍只能由 CI 完成）；
  - 合同测试 12 项通过；
  - qt-build-utils 0.10 源码证据（第一节）与 cxx-qt-build 0.10
    whole-archive 证据。
- **待 CI 验证**：APK 打包、模拟器启动与四条 check= 行。首轮 CI：
  run 49381062593（Windows bins 因 android_probe 编造方法红）、
  run 49381062981（`-S rust/prism-host` 无 CMakeLists.txt 红）——两处已修，
  第二轮待协调会话推送后跟踪。
- **已验证（本机 Android target，2026-12-15）**：`cargo build --release --target
  aarch64-linux-android --lib` 全链路通过（build.rs 经 cmake crate 构建
  prism + cxx-qt 生成 + android_probe 编译，产出 libprism_host.rlib 32.7MB）。
  本机 qmake 需 android kit qt.conf（DevicePaths 段在 Qt 6.10 的 qmake 下
  不生效，只留 [Paths] 指向 android kit、Host* 指向 host kit）；链接器警告
  "Neither mold, lld, nor gold" 为本机 Windows 现象，CI Linux 用 NDK lld。
  Windows 侧 `--lib`/`--bins`/`test --lib` 与合同测试同轮零警告。
- **Android 运行时取证（CI run 49774462507 后修复，待下轮 CI 验证）**：
  - Qt Android 插件 dlsym 字面 `main`（qtbase v6.10.3 androidjnimain.cpp:411/414）——包装器入口已改 `main`（758a3111），Qt 启动成功、`check=app` 过；
  - androiddeployqt 的 qmlimportscanner 扫描根 = 目标源码目录 + `QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS`（Qt6QmlMacros.cmake:4584-4594 原文；审查建议的 `QT_QML_ROOT_PATH` 属性在 6.10.3 不存在，与 iOS 同一结论）——已指向 `cpp/demo` 复用 `_imports.qml`；
  - build.rs 挂进 cargo staticlib 的 prism 归档到不了最终可执行（最终链接用 add_subdirectory 的 prism 目标）——探针页改由 `qt_add_resources` 挂到可执行目标（alias `qt/qml/AndroidProbePage.qml`）；
  - summary 计数缺陷：window 检查 FAIL 也无条件置满——已改严格判定 + 单测；
  - **Android 探针首次全绿（CI run 49780639019）**：app/qml/window/summary 全 OK。遗留两处已修待下轮验证：①"页面加载失败 page_ 0"无原因行——包装器消息处理器按 \n 拆行逐条写 logcat（多行消息曾被压成一条）；②无 page 检查——新增 check=page（shim `prism_window_has_item_named` 递归 childItems 查 probeAndroidPage，镜像 Window::findChildByName），total 改 4；
  - **未验证**：`QML import could not be resolved in any of the import paths: PrismQML` 警告与页面失败的关系——要等拆行后的真实报错判断，不猜。页面资源挂载与 iOS 14700703 已验证写法不同（本仓用 PREFIX "/" + QT_RESOURCE_ALIAS，iOS 用 PREFIX "/qt/qml"），alias 拼出的资源路径以 CI 拆行报错为准。
- **未验证**：真机（模拟器以外）、`armeabi-v7a`。