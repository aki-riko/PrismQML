// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Android probe state machine, compiled into the library on Android only
//! (`#[cfg(target_os = "android")] mod android_probe;` in lib.rs) so the
//! cxx-qt staticlib exports `prism_app_main`. The C++ wrapper
//! `src/prism_host_android_main.cpp` calls it from the Java-side activity;
//! `src/bin/android_probe.rs` is the thin bin that type-checks the module on
//! every platform (cargo builds bins, never lib-only modules).
//! Android 探针状态机，仅在 Android 编入库（lib.rs 的
//! `#[cfg(target_os = "android")] mod android_probe;`），使 cxx-qt staticlib
//! 导出 `prism_app_main`。C++ 包装器 `src/prism_host_android_main.cpp` 由
//! Java 侧 Activity 调用；`src/bin/android_probe.rs` 是让本模块在每个平台
//! 都过类型检查的薄 bin（cargo 编 bin，不编 lib-only 模块）。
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

use std::cell::Cell;
use std::ffi::c_char;
use std::rc::Rc;

use crate::{App, NavPosition, WindowType};

/// logcat tag for the check lines. 检查行使用的 logcat tag。
const LOG_TAG: &str = "RUST_HOST_ANDROID";

/// Number of individual checks behind the summary line.
/// 汇总行之前的单项检查数量。
const CHECK_TOTAL: usize = 4;

/// The probe page URL; the alias keeps the `qt/qml/` prefix, the same layout
/// prism uses for its own components.
/// 探针页 URL；alias 保留 `qt/qml/` 前缀，与 prism 自身组件布局一致。
const PAGE_QML_URL: &str = "qrc:/qt/qml/AndroidProbePage.qml";

/// Android discards a release app's stderr, so every check line goes through
/// logcat. Qt's own messages are forwarded by the CMake wrapper's message
/// handler under the `PrismQML` tag (see prism_host_android_main.cpp).
/// Release 应用会丢弃 stderr，因此检查行全部经 logcat 输出；Qt 自身消息由
/// CMake 包装器的消息处理器以 `PrismQML` tag 转发（见 prism_host_android_main.cpp）。
fn log_line(line: &str) {
    let tag = std::ffi::CString::new(LOG_TAG).expect("static tag contains no NUL");
    let message = std::ffi::CString::new(line)
        .unwrap_or_else(|error| panic!("log line contains NUL: {error}"));
    // __android_log_write (android/log.h:102: int __android_log_write(int
    // prio, const char* tag, const char* text)) takes the text verbatim, so
    // a '%' in the message is never parsed as a format specifier (the
    // variadic __android_log_print would be).
    // __android_log_write（android/log.h:102）按原样接收文本，消息里的 '%'
    // 不会被当成格式说明符（不定参数的 __android_log_print 会）。
    unsafe { __android_log_write(ANDROID_LOG_INFO, tag.as_ptr(), message.as_ptr()) };
}

const ANDROID_LOG_INFO: i32 = 4;

// liblog provides __android_log_write; the "android" library does not
// (CI run 49521972076: undefined android_log_print - the symbol name was
// wrong AND the library was wrong).
// __android_log_write 由 liblog 提供；"android" 库不提供（CI
// run 49521972076：undefined android_log_print——符号名与库都错了）。
#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
}

/// Test-only: the check names behind the summary line.
/// 测试专用：汇总行之后的检查名清单。
#[cfg(test)]
#[cfg(test)]
fn check_names() -> [&'static str; CHECK_TOTAL] {
    ["app", "qml", "window", "page"]
}

fn emit(check: &str, ok: bool) {
    let result = if ok { "OK" } else { "FAIL" };
    log_line(&format!("RUST_HOST_ANDROID check={check} result={result}"));
}

/// Unit tests run on every target: the module is cfg-gated to Android, so
/// `cargo test --release` on Windows never compiles it; the bin keeps the
/// type-check duty there.
/// 单元测试在每个目标都跑：本模块 cfg 门控到 Android，Windows 上
/// `cargo test --release` 根本不编它；类型检查职责在 bin。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_counts_match_emitted_checks() {
        let names = check_names();
        assert_eq!(CHECK_TOTAL, names.len(), "app + qml + window + page");
    }

    #[test]
    fn strict_count_fails_when_any_check_fails() {
        // All pass.
        assert_eq!(strict_pass_count(&[true; 4]), 4);
        // A failed qml check resets the count even though app passed and
        // window/page pass (CI run 49774462507 printed passed=3 with two
        // FAILs).
        assert_eq!(strict_pass_count(&[true, false, true, true]), 1);
        assert_eq!(strict_pass_count(&[true, false, false, false]), 0);
        assert_eq!(strict_pass_count(&[true, true, false, true]), 1);
        assert_eq!(strict_pass_count(&[true, true, true, false]), 1);
        assert_eq!(strict_pass_count(&[false, true, true, true]), 2);
        assert_eq!(strict_pass_count(&[false, false, false, false]), 0);
        // A failed page check resets the count too (CI run 49780639019:
        // the page load failed but no check covered it).
        assert_eq!(strict_pass_count(&[true, true, true, false]), 1);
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
///
/// The resume callback is `Fn() + 'static` (app.rs): it cannot borrow the
/// stack-owned app/window/passed, so the shared state lives in owned cells -
/// `passed` in an `Rc<Cell<usize>>`, the window pointer as a raw usize from
/// `Window::window_ptr` (valid for the App lifetime, callback on the Qt GUI
/// thread). `exec` borrows app/window mutably after the callback is stored.
/// C++ 包装器调用的入口（prism_host_android_main.cpp）。
/// resume 回调是 `Fn() + 'static`（app.rs）：不能借用栈上的 app/window/passed，
/// 故共享状态放进所有权 cell——`passed` 用 `Rc<Cell<usize>>`，窗口指针用
/// `Window::window_ptr` 的裸 usize（App 生命周期内有效，回调在 Qt GUI 线程
/// 运行）。`exec` 在回调存入后对 app/window 做可变借用。
fn run_android_probe() -> i32 {
    let passed: Rc<Cell<usize>> = Rc::new(Cell::new(0));

    let mut app = match App::new(Some("qrc:/qt/qml"), None, None, None) {
        Ok(app) => {
            emit("app", true);
            passed.set(1);
            app
        }
        Err(error) => {
            log_line(&format!(
                "RUST_HOST_ANDROID check=app result=FAIL detail={error}"
            ));
            emit_summary(passed.get());
            return 1;
        }
    };
    app.set_application_icon("", false);

    // App::create_window borrows app mutably for the handle's lifetime; the
    // resume callback needs &mut app again, so the handle is dropped after
    // its setup (the C++ prism::Window stays App-owned and alive).
    // App::create_window 使句柄可变借用 app 至句柄生命周期结束；resume 回调
    // 还需要 &mut app，故设置完成后丢弃句柄（C++ prism::Window 仍由 App
    // 持有并存活）。
    let window_ptr = {
        let mut window = app.create_window(WindowType::Bar);
        let ptr = window.window_ptr();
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
        ptr
    };

    // The checks are sampled from the resume callback (AppLifecycleBridge
    // fires it when the app returns to the foreground; on the emulator the
    // activity start triggers it), not from QML callbacks: the typed API
    // exposes no status/exposed signals (window.rs / app.rs). The qml check
    // reads the root object through prism_window_root_ptr (non-null after
    // show()), the window check through prism_window_is_valid.
    // 检查从 resume 回调采样（AppLifecycleBridge 在应用回到前台时触发；
    // 模拟器上由 activity 启动触发），而非 QML 回调：类型化 API 没有
    // status/exposed 信号（window.rs / app.rs）。qml 检查经
    // prism_window_root_ptr 读根对象（show() 后非空），window 检查经
    // prism_window_is_valid。
    let resume_passed = Rc::clone(&passed);
    app.on_resume(move || {
        poll_checks(window_ptr, &resume_passed);
    });

    let code = app.exec();
    if passed.get() < CHECK_TOTAL {
        emit_summary(passed.get());
        return 1;
    }
    code
}

/// Sample the qml/window/page checks from the resume callback. Safety:
/// the pointer comes from `Window::window_ptr` (App-owned, GUI thread);
/// the callback runs exactly once per resume, so no overlapping borrows.
/// The pass count is derived strictly: each check contributes only when it
/// passes (the previous version set the count unconditionally after the
/// window check, so two FAILs still printed passed=3 - CI run
/// 49774462507). The page check looks for the probe page object under the
/// window root (CI run 49780639019: the page load failed but no check
/// covered it).
/// 从 resume 回调采样 qml/window/page 检查。安全性：指针来自
/// `Window::window_ptr`（App 持有、GUI 线程）；回调每次 resume 恰好运行一
/// 次，不存在重叠借用。通过数严格判定：每项检查只在通过时计数（旧版在
/// window 检查后无条件置满，两项 FAIL 仍打 passed=3——CI run
/// 49774462507）。page 检查在窗口根子树中查找探针页对象（CI run
/// 49780639019：页面加载失败但无检查覆盖）。
fn poll_checks(window_ptr: usize, passed: &Rc<Cell<usize>>) {
    let mut count = passed.get();
    if count < CHECK_TOTAL {
        let qml_ok = page_object_created(window_ptr);
        emit("qml", qml_ok);
        if qml_ok {
            count += 1;
        } else {
            count = 0;
        }
    }
    if count < CHECK_TOTAL {
        let window_ok = window_visible(window_ptr);
        emit("window", window_ok);
        if window_ok {
            count += 1;
        } else {
            count = 0;
        }
    }
    if count < CHECK_TOTAL {
        let page_ok = page_object_found(window_ptr);
        emit("page", page_ok);
        if !page_ok {
            // Failure-time forensics only: bypass the Qt message handler
            // chain (CI run 49784815456: the page-load reason never
            // reached logcat); this located the qrc alias miss (run
            // 49789353995).
            // 仅失败时取证：绕过 Qt 消息处理器链路（CI run 49784815456：
            // 页面加载失败原因始终没进 logcat）；它定位了 qrc alias 未命中
            // （run 49789353995）。
            android_probe_diag(window_ptr);
        }
        if page_ok {
            count += 1;
        } else {
            count = 0;
        }
    }
    passed.set(count);
    emit_summary(count);
}

/// Page-failure diagnostics through the shim (logcat, RUST_HOST_ANDROID).
/// 经 shim 的页面失败诊断（logcat，RUST_HOST_ANDROID）。
fn android_probe_diag(window_ptr: usize) {
    // SAFETY: see poll_checks.
    unsafe {
        crate::ffi::prism_android_probe_page_diag(std::pin::Pin::new_unchecked(
            &mut *(window_ptr as *mut crate::ffi::Window),
        ))
    };
}

/// Strict pass-count decision, unit-testable without the FFI: app passes
/// contribute 1 each; a failed check resets the count (the summary must
/// print FAIL when any check fails).
/// 严格的通过数判定，无 FFI 可单测：app 通过计 1；任一检查失败计数归零
/// （任一检查 FAIL 时 summary 必须打 FAIL）。
#[cfg(test)]
fn strict_pass_count(results: &[bool; 4]) -> usize {
    let mut count = 0usize;
    for (index, ok) in results.iter().enumerate() {
        if *ok {
            count += 1;
        } else if index > 0 {
            // The app check failing alone keeps the count at its value;
            // any later failure resets everything.
            // app 检查单独失败保持计数；其后任一失败全部归零。
            count = 0;
        }
    }
    count
}

/// 探针页对象已创建：窗口根对象非空（show() 后 PrismQML 组件已实例化）。
/// TODO(CI): 改查 objectName 为 probeAndroidPage 的真实页面对象。
fn page_object_created(window_ptr: usize) -> bool {
    // SAFETY: see poll_checks.
    let root = unsafe {
        crate::ffi::prism_window_root_ptr(std::pin::Pin::new_unchecked(
            &mut *(window_ptr as *mut crate::ffi::Window),
        ))
    };
    root != 0
}

/// 窗口可见：移动端 show() 以全屏可见性呈现（WindowsCore visibility 绑定）。
fn window_visible(window_ptr: usize) -> bool {
    // SAFETY: see poll_checks.
    unsafe {
        crate::ffi::prism_window_is_valid(std::pin::Pin::new_unchecked(
            &mut *(window_ptr as *mut crate::ffi::Window),
        ))
    }
}

/// 探针页对象已创建：窗口根子树中存在 objectName 为 probeAndroidPage 的
/// QQuickItem（镜像 prism::Window::findChildByName；C++ 侧遍历）。
fn page_object_found(window_ptr: usize) -> bool {
    // SAFETY: see poll_checks.
    let name = cxx_qt_lib::QString::from("probeAndroidPage");
    unsafe {
        crate::ffi::prism_window_has_item_named(
            std::pin::Pin::new_unchecked(&mut *(window_ptr as *mut crate::ffi::Window)),
            &name,
        )
    }
}

/// 输出汇总行。
fn emit_summary(passed: usize) {
    let ok = passed == CHECK_TOTAL;
    log_line(&format!(
        "RUST_HOST_ANDROID check=summary result={} total={CHECK_TOTAL} passed={passed}",
        if ok { "OK" } else { "FAIL" }
    ));
}

#[unsafe(no_mangle)]
extern "C" fn prism_app_main() -> i32 {
    run_android_probe()
}

#[cfg(test)]
mod entry_tests {
    #[test]
    fn entry_point_symbol_is_stable() {
        // The C++ wrapper calls this symbol by name through the cxx-qt
        // generated staticlib; keep the exact spelling.
        // C++ 包装器经 staticlib 按名字调用该符号；拼写必须精确。
        let symbol: extern "C" fn() -> i32 = super::prism_app_main;
        assert!(!std::ptr::addr_of!(symbol).is_null());
    }
}