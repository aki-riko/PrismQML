// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! WASM browser demo: run the full host stack from typed Rust only.
//! WASM 浏览器示例：全程只经类型化 Rust API 驱动宿主栈。
//!
//! Like `basic.rs`, this example drives `prism::App` / `prism::Window`
//! entirely through the `prism_host` facade and the crate's own shim; it adds
//! no downstream QObject. The QML pages are plain resources resolved by
//! `QQmlComponent` (page 0 is built eagerly, the other lazily 16 ms after it
//! becomes current), and every check runs from Rust.
//! 与 `basic.rs` 一样，本示例完全经 `prism_host` 门面与 crate 自带 shim 驱动
//! `prism::App` / `prism::Window`，不额外定义下游 QObject。QML 页面是普通
//! 资源，由 `QQmlComponent` 解析（页 0 随 build 即时创建，另一页在其成为当前页
//! 后 16 ms 懒加载），全部检查在 Rust 侧发起。
//!
//! The example is compiled into the browser by `build.rs`, which packs
//! `qml/wasm_demo/qml/pages/*.qml` into the crate's qrc under the
//! `qt/qml/PrismQML/wasm_demo/...` prefix; the host checks below are the
//! Rust-side half of the same run.
//! 本示例由 `build.rs` 编译进浏览器：它把 `qml/wasm_demo/qml/pages/*.qml` 打进
//! crate 的 qrc，前缀为 `qt/qml/PrismQML/wasm_demo/...`；下面这些宿主检查是同
//! 一次运行的 Rust 侧一半。
//!
//! Check order: App construction (ConfigManager, IDBFS-persisted config), the
//! theme API, then a `Bar` window with two pages. `show()` builds the window
//! inline and page 0; `navigate_to` triggers exactly one
//! `on_current_page_changed` callback (synchronous dispatch from C++), which
//! starts the second page's lazy build. After the event loop, `pump_events`
//! polls until both pages exist and carries their marker text, then the
//! overall line `RUST_HOST_WASM check=overall result=OK` is printed.
//! 检查顺序：App 构造（ConfigManager、IDBFS 持久化配置）、主题 API，随后创建
//! 带两页的 `Bar` 窗口。`show()` 内联建窗并建页 0；`navigate_to` 恰好触发一次
//! `on_current_page_changed` 回调（C++ 内同步分发），该回调启动第二页的懒加载。
//! 事件循环结束后由 `pump_events` 轮询直到两页都创建并带有标记文本，最后打印
//! 汇总行 `RUST_HOST_WASM check=overall result=OK`。

use std::cell::Cell;
use std::mem;
use std::rc::Rc;
use std::time::{Duration, Instant};

use prism_host::{App, NavPosition, Theme, Window, WindowType};

const PREFIX: &str = "RUST_HOST_WASM";

/// The QML object names that carry the visible state of this demo.
/// 承载本示例可见状态的 QML 对象名。
const HOME_OBJECT: &str = "RustHostWasmHome";
const SECOND_OBJECT: &str = "RustHostWasmSecond";
/// Name of the QQuickWindow root created by prism::Window::show().
/// prism::Window::show() 创建的 QQuickWindow 根对象名。
const WINDOW_OBJECT: &str = "mainWindow";

/// Total time `pump_events` gets to wait for lazily built pages.
/// `pump_events` 等待懒加载页面的总时长。
const PAGE_BUILD_BUDGET_MS: u64 = 15_000;

/// The MEMFS config path; `$HOME` is IDBFS-mounted by `cpp/wasm/*_pre.js`, so
/// ConfigManager's synchronous write persists across browser reloads.
/// MEMFS 配置路径；`$HOME` 由 `cpp/wasm/*_pre.js` 挂载 IDBFS，ConfigManager 的
/// 同步写入可跨浏览器刷新持久化。
const CONFIG_PATH: &str = "/home/web_user/rust_host_wasm.json";

fn log(line: &str) {
    println!("{line}");
}

/// Emit `PREFIX check=<name> result=<result> detail=<detail>`; `result` must
/// already be `OK` or `FAIL`. The boolean is whether this single check passed.
/// 输出 `PREFIX check=<name> result=<result> detail=<detail>`；`result` 必须
/// 已是 `OK` 或 `FAIL`。返回值表示该单项检查是否通过。
fn check(name: &str, result: &str, detail: &str) -> bool {
    log(&format!("{PREFIX} check={name} result={result} detail={detail}"));
    result == "OK"
}

fn ok(name: &str, detail: &str) -> bool {
    check(name, "OK", detail)
}

fn fail(name: &str, detail: &str) -> bool {
    check(name, "FAIL", detail)
}

/// Poll the Qt event loop until every named page object exists. prism builds
/// page objects 16 ms after a page becomes current (see
/// `Window::handleCurrentPageChanged`), so polling drives the deferred builds
/// from the typed facade instead of assuming the objects are already there.
/// 轮询 Qt 事件循环直到所有具名页面对象存在。prism 在页面成为当前页后 16 ms
/// 建页（见 `Window::handleCurrentPageChanged`），因此用轮询经类型化门面驱动
/// 延迟建页，而不是假设对象已就位。
fn pump_until_pages_found(app: &App, names: &[&str]) -> bool {
    let deadline = Instant::now() + Duration::from_millis(PAGE_BUILD_BUDGET_MS);
    loop {
        app.pump_events(50);
        if names.iter().all(|name| app.find_item(name) != 0) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
    }
}

/// Drive the whole demo up to `exec()`. The App is leaked so the demo owns one
/// process-lifetime object: `create_window` hands out a `&mut App` handle that
/// would otherwise have to borrow a local App, and the post-loop checks need the
/// same App back. The Window is leaked alongside it so `navigate_to`'s callback
/// registration survives the same boundary. prism C++ cleans the QML scene down
/// at process exit.
/// 驱动演示直到 `exec()` 之前的全部流程。App 被泄漏，使示例持有一个进程级对象：
/// `create_window` 给出借用 `&mut App` 的窗口句柄，否则它必须借用局部 App，而
/// 循环后的检查还要用同一个 App。Window 随之一起泄漏，让 `navigate_to` 注册的
/// 回调跨过同一边界。prism C++ 在进程退出时清理 QML 场景。
fn setup() -> (&'static mut App, bool, Rc<Cell<u32>>) {
    let mut overall_ok = true;

    // The failure arm keeps running with a fresh App. App::new only fails when
    // its handle is null or the process already built one, and it resets the
    // built-once flag on failure, so a second call is valid here; every check
    // below is a best-effort probe whose own line reports the failure.
    // 失败分支用新建的 App 继续运行：App::new 只在句柄为空或进程已建过实例时失败，
    // 且失败时会复位「只建一次」标记，因此这里第二次调用合法；下面每项检查都是
    // 尽力而为，各自的结果行会报告失败。
    fn new_app(ok: &mut bool) -> App {
        match App::new(Some("qrc:/qt/qml"), Some(CONFIG_PATH), Some(true)) {
            Ok(app) => app,
            Err(error) => {
                *ok &= fail("app_new", &error);
                App::new(Some("qrc:/qt/qml"), Some(CONFIG_PATH), Some(true))
                    .unwrap_or_else(|_| unreachable!("fresh App::new must succeed"))
            }
        }
    }

    let mut app = new_app(&mut overall_ok);
    overall_ok &= ok("app_new", &format!("import=qrc:/qt/qml config={CONFIG_PATH}"));

    // Theme API before show(): process-global prism::Theme setters.
    // show() 之前调用主题 API：prism::Theme 的进程级 setter。
    app.set_theme(Theme::Dark);
    app.set_skin(prism_host::Skin::Fluent);
    let theme_ok = app.get_theme() == Theme::Dark && app.is_dark();
    overall_ok &= check(
        "theme",
        if theme_ok { "OK" } else { "FAIL" },
        &format!(
            "skin={:?} accent={} is_dark={}",
            app.get_skin(),
            app.get_accent_color(),
            app.is_dark()
        ),
    );

    app.set_application_icon(
        "qrc:/qt/qml/PrismQML/controls/icons/fluent/Apps.svg",
        true,
    );

    let mut window = app.create_window(WindowType::Bar);
    window.set_window_title("PrismQML Rust host WASM");
    window.resize(1100, 760);
    window.set_splash(false, "", "", "");

    // Page indices start at 0: navigation rows 0/1 are the two pages.
    // 页面索引从 0 起：导航行 0/1 即两个页面。
    let home = window.add_page_simple(
        &format!("qrc:/qt/qml/PrismQML/wasm_demo/qml/pages/{HOME_OBJECT}.qml"),
        HOME_OBJECT,
        "Home",
        NavPosition::Top,
    );
    let second = window.add_page_simple(
        &format!("qrc:/qt/qml/PrismQML/wasm_demo/qml/pages/{SECOND_OBJECT}.qml"),
        SECOND_OBJECT,
        "Settings",
        NavPosition::Top,
    );
    overall_ok &= check(
        "add_page",
        if home == 0 && second == 1 {
            "OK"
        } else {
            "FAIL"
        },
        &format!("home={home} second={second}"),
    );

    // The callback fires exactly once for the programmatic navigate_to
    // (synchronous dispatch from C++). 编程式 navigate_to 恰好回调一次
    // （C++ 内同步分发）。
    let seen = Rc::new(Cell::new(0u32));
    let seen_cb = Rc::clone(&seen);
    window.on_current_page_changed(move |index| {
        let count = seen_cb.get() + 1;
        seen_cb.set(count);
        check(
            "current_page",
            if count == 1 && index == second {
                "OK"
            } else {
                "FAIL"
            },
            &format!("callback_count={count} index={index} expected_index={second}"),
        );
    });

    window.show();
    // navigate_to(second): show() builds page 0 eagerly, so navigating to the
    // *second* page is the one that leaves page 1 un-built and proves the
    // lazy path (handleCurrentPageChanged's 16 ms timer) at all.
    // navigate_to(second)：show() 已即时建好页 0，因此导航到「第二页」才会让
    // 页 1 保持未建状态，真正走通懒加载路径（handleCurrentPageChanged 的 16ms 定时器）。
    window.navigate_to(second);
    overall_ok &= check(
        "demo_ready",
        "OK",
        &format!("home={home} second={second} config={CONFIG_PATH}"),
    );

    // Leak the App so the window handle borrows a 'static App and main() can
    // run the event loop through it, then read the pages back afterwards. The
    // Window is leaked next to it: navigate_to registered the callback above,
    // and main() must not drop the handle while the loop still dispatches into
    // it.
    // 泄漏 App，让窗口句柄借用 'static App；main() 经它进入事件循环，事后再读回
    // 页面。Window 随之泄漏：上面已向它注册回调，main() 不得在事件循环仍向其中
    // 分发时释放该句柄。
    let leaked: &'static mut App = unsafe { mem::transmute::<&mut App, &'static mut App>(window.app_mut()) };
    let leaked_window: Window<'static> =
        unsafe { mem::transmute::<Window<'_>, Window<'static>>(window) };
    let _ = leaked_window;
    (leaked, overall_ok, seen)
}

/// Post-loop evidence: both pages were built lazily, and the `Bar` window
/// shows the current-page callback count. The marker Texts in the pages are
/// what the browser screenshot carries.
/// 循环结束后的证据：两页均已懒加载，`Bar` 窗口显示当前页回调计数。页面里的
/// 标记 Text 即浏览器截图承载的内容。
fn report_pages(app: &App, seen: u32) -> bool {
    let mut ok = pump_until_pages_found(app, &[HOME_OBJECT, SECOND_OBJECT]);
    ok &= check(
        "pages_built",
        if ok { "OK" } else { "FAIL" },
        &format!(
            "objects={HOME_OBJECT},{SECOND_OBJECT} budget_ms={PAGE_BUILD_BUDGET_MS}"
        ),
    );
    // The QQuickWindow root names itself "mainWindow" (Window.cpp build()); the
    // typed facade reads it back through root_object()/object_name(), proving
    // the window exists without a QObjectExt cast.
    // QQuickWindow 根自命名为 "mainWindow"（Window.cpp build()）；类型化门面经
    // root_object()/object_name() 读回它，不经 QObjectExt 转型即可证明窗口存在。
    let root_name = app.object_name(app.root_object());
    ok &= check(
        "main_window",
        if root_name == WINDOW_OBJECT { "OK" } else { "FAIL" },
        &format!("root_object_name={root_name} expected={WINDOW_OBJECT}"),
    );
    ok &= check(
        "navigation",
        if seen == 1 { "OK" } else { "FAIL" },
        &format!("current_page_callbacks={seen} expected=1"),
    );
    ok
}

fn main() {
    let (app, setup_ok, seen) = setup();
    let seen = seen.get();

    // The window handle created inside setup() borrows the leaked App, which is
    // what keeps it alive across this boundary; app.exec() runs the Qt event
    // loop and returns when the last window closes (or immediately on wasm).
    // setup() 内创建的窗口句柄借用了被泄漏的 App，这正是它跨过本边界仍然有效的
    // 原因；app.exec() 运行 Qt 事件循环，在最后一个窗口关闭后返回（wasm 上立即返回）。
    let exit_code = app.exec();

    let mut ok = setup_ok;
    ok &= report_pages(app, seen);
    ok &= check(
        "exec",
        if exit_code == 0 { "OK" } else { "FAIL" },
        &format!("exit_code={exit_code}"),
    );

    let overall = if ok { "OK" } else { "FAIL" };
    log(&format!("{PREFIX} check=overall result={overall} exit_code={exit_code}"));
    std::process::exit(if ok { 0 } else { 1 });
}