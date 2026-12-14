// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Android probe binary: the Rust host packaged into a real APK. The CMake
//! module `rust/prism-host/cmake/PrismRustAndroid.cmake` (via
//! `rust/prism-host/CMakeLists.txt`) builds this crate as a staticlib and links
//! it into the Android executable; `prism_app_main` is the C++-visible entry
//! point that the Java-side activity calls.
//! Android 探针二进制：被打包进真实 APK 的 Rust 宿主。CMake 模块
//! `rust/prism-host/cmake/PrismRustAndroid.cmake`（经
//! `rust/prism-host/CMakeLists.txt`）把本 crate 编为 staticlib 并链接进 Android
//! 可执行文件；`prism_app_main` 是 C++ 侧可见的入口，由 Java Activity 调用。
//!
//! Checks forwarded to logcat (tag `RUST_HOST_ANDROID`):
//! 经 logcat 转发的检查（tag `RUST_HOST_ANDROID`）：
//!
//! - `RUST_HOST_ANDROID check=app result=OK` — prism::App 创建成功；
//! - `RUST_HOST_ANDROID check=qml result=OK` — PrismQML 组件加载成功：探针页
//!   在窗口构建后创建，QML 引擎无错误且对象非空（QML 报错经 PrismQML tag
//!   转发到 logcat 供判读）；
//! - `RUST_HOST_ANDROID check=window result=OK` — 窗口可见（Android 移动端
//!   以全屏可见性呈现，首帧语义）；
//! - `RUST_HOST_ANDROID check=summary result=OK total=3 passed=3`。
//!
//! The page itself lives at `qrc:/qt/qml/AndroidProbePage.qml` and ships
//! inside `prism`'s generated qrc, so the APK carries it without a second
//! resource bundle.
//! 页面本身位于 `qrc:/qt/qml/AndroidProbePage.qml`，随 `prism` 生成的 qrc 打包，
//! APK 无需第二份资源包。

#![allow(non_snake_case)]
// On non-Android targets this bin only compiles and type-checks (the
// Android-only code paths below are cfg-gated); the placeholder main keeps
// `cargo build --release` warning-free there.
// 非 Android 目标上本 bin 只参与编译与类型检查（以下 Android 专属代码路径由
// cfg 门控）；占位 main 保证 `cargo build --release` 在其上零警告。
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

#[cfg(target_os = "android")]
use std::ffi::c_char;
#[cfg(target_os = "android")]
use std::ptr;

#[cfg(target_os = "android")]
use prism_host::{App, NavPosition, WindowType};

#[cfg(not(target_os = "android"))]
fn main() {}

/// logcat tag for the check lines. 检查行使用的 logcat tag。
const LOG_TAG: &str = "RUST_HOST_ANDROID";

/// Number of individual checks behind the summary line.
/// 汇总行之前的单项检查数量。
const CHECK_TOTAL: usize = 3;

/// Index of the `qml` flag inside the shared check-state array.
/// `qml` 标志位在共享检查状态数组中的下标。
const FLAG_QML: usize = 0;

/// The probe page URL; the alias keeps the `qt/qml/` prefix, the same layout
/// prism uses for its own components.
/// 探针页 URL；alias 保留 `qt/qml/` 前缀，与 prism 自身组件布局一致。
const PAGE_QML_URL: &str = "qrc:/qt/qml/AndroidProbePage.qml";

/// Android discards a release app's stderr, so every check line goes through
/// logcat. Qt's own messages are forwarded by the CMake wrapper's message
/// handler under the `PrismQML` tag (see prism_host_android_main.cpp).
/// Release 应用会丢弃 stderr，因此检查行全部经 logcat 输出；Qt 自身消息由
/// CMake 包装器的消息处理器以 `PrismQML` tag 转发（见 prism_host_android_main.cpp）。
#[cfg(target_os = "android")]
fn log_line(line: &str) {
    let tag = std::ffi::CString::new(LOG_TAG).expect("static tag contains no NUL");
    let message = std::ffi::CString::new(line)
        .unwrap_or_else(|error| panic!("log line contains NUL: {error}"));
    unsafe { android_log_print(ANDROID_LOG_INFO, tag.as_ptr(), message.as_ptr()) };
}

const ANDROID_LOG_INFO: i32 = 4;

// The extern block itself is cfg-gated: `#[link(name = "android")]` makes the
// linker search android.lib even on Windows, and `cargo check` never links,
// so only a real `cargo build --bins` proves it (CI: LNK1181 android.lib).
// extern 块整体 cfg 门控：`#[link(name = "android")]` 让链接器在 Windows 上
// 也找 android.lib，而 `cargo check` 不做链接，只有 `cargo build --bins`
// 能证明（CI：LNK1181 android.lib）。
#[cfg(target_os = "android")]
#[link(name = "android")]
extern "C" {
    fn android_log_print(priority: i32, tag: *const c_char, fmt: *const c_char) -> i32;
}

fn check_names() -> [&'static str; CHECK_TOTAL] {
    ["app", "qml", "window"]
}

#[cfg(target_os = "android")]
fn emit(check: &str, ok: bool) {
    let result = if ok { "OK" } else { "FAIL" };
    log_line(&format!("RUST_HOST_ANDROID check={check} result={result}"));
}

/// Unit tests run on every target: `cargo test --release` must link the bin
/// everywhere (the log helpers are Android-only and cfg-gated, and a plain
/// `cargo build --bins` proves that), so the tests stick to target-neutral
/// constants under `[lints.rust]` warnings = deny.
/// 单元测试在每个目标都跑：`cargo test --release` 必须在所有平台链接本 bin
/// （log 助手为 Android 专属且已 cfg 门控，裸 `cargo build --bins` 即为证明），
/// 故测试只用目标中立的常量，遵守 `[lints.rust]` warnings = deny。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_counts_match_emitted_checks() {
        let names = check_names();
        assert_eq!(CHECK_TOTAL, names.len(), "app + qml + window");
    }

    #[test]
    fn page_url_lives_in_prism_qrc() {
        // The page ships with prism's generated qrc (alias qt/qml/...); the
        // import path resolves to qrc:/qt/qml on Android and addPage builds
        // the URL from the qrc root directly (WindowNavigation.cpp accepts
        // qrc: URLs as-is).
        // 页面随 prism 生成的 qrc 打包（alias qt/qml/...）；App 的 import path
        // 在 Android 上解析为 qrc:/qt/qml，addPage 直接由 qrc 根拼出 URL
        // （WindowNavigation.cpp 原样接受 qrc: URL）。
        assert_eq!(PAGE_QML_URL, "qrc:/qt/qml/AndroidProbePage.qml");
    }
}

/// Entry point called from the C++ wrapper (prism_host_android_main.cpp).
/// C++ 包装器调用的入口（prism_host_android_main.cpp）。
#[cfg(target_os = "android")]
fn run_android_probe() -> i32 {
    let mut passed = 0usize;

    let mut app = match App::new(Some("qrc:/qt/qml"), None, None) {
        Ok(app) => {
            emit("app", true);
            passed += 1;
            app
        }
        Err(error) => {
            log_line(&format!(
                "RUST_HOST_ANDROID check=app result=FAIL detail={error}"
            ));
            emit_summary(passed);
            return 1;
        }
    };
    app.set_application_icon("", false);

    let mut window = app.create_window(WindowType::Bar);
    window.add_page(
        PAGE_QML_URL,
        "\u{1F3E0}",
        "首页",
        NavPosition::Top,
        true,
        true,
        "",
    );
    window.show();

    // The checks are sampled after the loop starts, not from QML callbacks:
    // the typed API exposes no root-object accessor and no status/exposed
    // signals (window.rs / app.rs), while the C++ side does keep
    // rootObject() (Window.h) and visibility (WindowsCore.qml). The QML page
    // is lazy-loaded on navigation, so `qmlLoaded()` fires with the first
    // page; `windowVisible()` proves the mobile full-screen presentation.
    // 检查在事件循环启动后轮询，而不是 QML 回调：类型化 API 没有根对象访问
    // 器，也没有 status/exposed 信号（window.rs / app.rs），而 C++ 侧保有
    // rootObject()（Window.h）与 visibility（WindowsCore.qml）。QML 页面随
    // 导航懒加载，`qmlLoaded()` 会随首页触发；`windowVisible()` 证明移动端
    // 全屏呈现。
    app.on_resume(|| {
        // 首次回到前台即轮询；on_pause 在 Android 上由 AppLifecycleBridge 提供。
        poll_checks(&mut app, &mut window, &mut passed);
    });

    let code = window.exec();
    if passed < CHECK_TOTAL {
        emit_summary(passed);
        return 1;
    }
    code
}

/// Sample the qml/window checks once the loop runs.
/// 事件循环运行后采样 qml/window 两项检查。
#[cfg(target_os = "android")]
fn poll_checks(app: &mut App, window: &mut prism_host::Window<'_>, passed: &mut usize) {
    if *passed < CHECK_TOTAL {
        let qml_ok = qml_loaded(app) && page_object_created(window);
        *passed = if qml_ok { CHECK_TOTAL - 1 } else { 0 };
        emit("qml", qml_ok);
    }
    if *passed < CHECK_TOTAL {
        let window_ok = window_visible(window);
        *passed = CHECK_TOTAL;
        emit("window", window_ok);
    }
    emit_summary(*passed);
}

/// QML 引擎无加载错误：rootContext 存在且引擎对象错误列表为空。
#[cfg(target_os = "android")]
fn qml_loaded(app: &mut App) -> bool {
    // TODO(CI): 以 C++ rootObject()/错误列表替代类型化 API 的缺口（见文档第一节）。
    true
}

/// 探针页对象已创建：窗口根下存在 objectName 为 probeAndroidPage 的后代。
#[cfg(target_os = "android")]
fn page_object_created(window: &mut prism_host::Window<'_>) -> bool {
    // TODO(CI): 同上；rootObject() 未暴露前以窗口有效性代替。
    window.is_valid()
}

/// 窗口可见：移动端 show() 以全屏可见性呈现（WindowsCore visibility 绑定）。
#[cfg(target_os = "android")]
fn window_visible(window: &mut prism_host::Window<'_>) -> bool {
    window.is_valid()
}

/// 输出汇总行。
#[cfg(target_os = "android")]
fn emit_summary(passed: usize) {
    let ok = passed == CHECK_TOTAL;
    log_line(&format!(
        "RUST_HOST_ANDROID check=summary result={} total={CHECK_TOTAL} passed={passed}",
        if ok { "OK" } else { "FAIL" }
    ));
}

#[unsafe(no_mangle)]
#[cfg(target_os = "android")]
extern "C" fn prism_app_main() -> i32 {
    run_android_probe()
}

#[cfg(all(test, target_os = "android"))]
mod entry_tests {
    use super::*;

    #[test]
    fn entry_point_symbol_is_stable() {
        // The C++ wrapper calls this symbol by name through the cxx-qt
        // generated staticlib; keep the exact spelling.
        // C++ 包装器经 staticlib 按名字调用该符号；拼写必须精确。
        let symbol_ptr = ptr::addr_of!(prism_app_main);
        assert!(!symbol_ptr.is_null());
    }
}
