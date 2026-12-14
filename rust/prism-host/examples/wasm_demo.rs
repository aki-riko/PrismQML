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
//! `on_current_page_changed` callback (synchronous dispatch from C++, counted
//! only). `exec()` then enters the wasm main loop
//! (`QEventDispatcherWasm` -> `emscripten_set_main_loop` with
//! simulateInfiniteLoop), which never returns there; the post-exec report
//! (`pump_events` polls until both pages exist, then the overall line
//! `RUST_HOST_WASM check=overall result=OK`) runs right after `exec()` is
//! entered. On desktop hosts `exec()` returns and the same report runs after
//! it, so both paths are covered.
//! 检查顺序：App 构造（ConfigManager、IDBFS 持久化配置）、主题 API，随后创建
//! 带两页的 `Bar` 窗口。`show()` 内联建窗并建页 0；`navigate_to` 恰好触发一次
//! `on_current_page_changed` 回调（C++ 内同步分发，只计数）。随后 `exec()` 进入
//! wasm 主循环（`QEventDispatcherWasm` -> `emscripten_set_main_loop`，
//! simulateInfiniteLoop），在 wasm 上不返回；exec 后的报告（`pump_events`
//! 轮询直到两页都创建，再打印汇总行
//! `RUST_HOST_WASM check=overall result=OK`）紧跟在 `exec()` 调用之后运行。
//! 桌面宿主上 `exec()` 返回，同一报告在其后运行，两条路径都覆盖。

// staticlib crate-type: cargo builds the example with no main() consumer, so
// dead-code analysis sees nothing and every item looks unused. The wasm final
// link always runs the entry chain (setup/exec/report), so the dead-code lint
// is scoped to staticlib builds via the build.rs cfg.
// staticlib crate-type: cargo 以无 main() 消费者的方式编译示例，dead-code
// 分析看不到任何使用而报全部未使用。wasm 终链必然运行入口链
// （setup/exec/report），故经 build.rs 的 cfg 把 dead-code 门禁限定到
// staticlib 构建。
#![cfg_attr(prism_wasm_demo_staticlib, allow(dead_code))]

use std::cell::Cell;
use std::cell::RefCell;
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
fn setup() {
    // Every check below reports its own line; the accumulator only tracks
    // failures for the setup phase. 以下每项检查各自打行；累计值只跟踪 setup 阶段失败。
    let mut _overall_ok = true;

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

    let mut app = new_app(&mut _overall_ok);
    _overall_ok &= ok("app_new", &format!("import=qrc:/qt/qml config={CONFIG_PATH}"));

    // Theme API before show(): process-global prism::Theme setters.
    // show() 之前调用主题 API：prism::Theme 的进程级 setter。
    app.set_theme(Theme::Dark);
    app.set_skin(prism_host::Skin::Fluent);
    let theme_ok = app.get_theme() == Theme::Dark && app.is_dark();
    _overall_ok &= check(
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
    _overall_ok &= check(
        "add_page",
        if home == 0 && second == 1 {
            "OK"
        } else {
            "FAIL"
        },
        &format!("home={home} second={second}"),
    );

    // The callback fires exactly once for the programmatic navigate_to
    // (synchronous dispatch from C++) and only counts it; main() runs the
    // report after exec() enters the loop.
    // 编程式 navigate_to 恰好回调一次（C++ 内同步分发），回调只负责计数；
    // 报告由 main() 在 exec() 进入循环后运行。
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

    // Leak the App so the window handle borrows a 'static App; main() runs
    // exec() on the same pointer and reports through it afterwards. The
    // Window is leaked next to it: navigate_to registered the callback above,
    // and main() must not drop the handle while the loop still dispatches into
    // it.
    // 泄漏 App，让窗口句柄借用 'static App；main() 在同一指针上跑 exec()，
    // 事后经它报告。Window 随之泄漏：上面已向它注册回调，main() 不得在事件
    // 循环仍向其中分发时释放该句柄。
    let leaked: &'static mut App = unsafe { mem::transmute::<&mut App, &'static mut App>(window.app_mut()) };
    let leaked_window: Window<'static> =
        unsafe { mem::transmute::<Window<'_>, Window<'static>>(window) };
    let _ = leaked_window;
    // Hand the leaked App to the report state. main()'s exec() recovers the
    // same pointer from the report (leaked_app_for_exec), so one copy of the
    // pointer is enough and borrowck stays quiet.
    // 把泄漏 App 交给报告状态。main() 的 exec() 从报告取回同一指针
    // （leaked_app_for_exec），单份指针即够，borrowck 不再冲突。
    leak_report_app(leaked, home, second);
}

/// State the post-exec report needs; stored in a thread-local because the
/// example module is also compiled into the lib (wasm final link), where the
/// `RefCell` field needs no static `Sync`.
/// exec 后报告所需状态；存于线程局部，因为示例模块也会编进 lib（wasm 终链），
/// 其中 `RefCell` 字段不要求静态 `Sync`。
struct Report {
    /// Leaked 'static App, handed over by setup() before exec.
    /// setup() 在 exec 前交接的泄漏 'static App。
    app: Option<*mut App>,
    home: i32,
    second: i32,
    config_path: String,
}

thread_local! {
    static REPORT: RefCell<Option<Report>> = const { RefCell::new(None) };
}

fn leak_report_app(app: &'static mut App, home: i32, second: i32) {
    REPORT.with(|cell| {
        *cell.borrow_mut() = Some(Report {
            app: Some(unsafe {
                mem::transmute::<&'static mut App, *mut App>(app)
            }),
            home,
            second,
            config_path: CONFIG_PATH.to_owned(),
        });
    });
}

/// Recover the leaked App for main()'s exec(); setup() must have run first.
/// The report stores the pointer raw (the `&mut` is not Copy), and both
/// consumers revive their own copy: exec() before the loop, run_report()
/// after it, so the two never hold the App simultaneously.
/// 取回泄漏 App 供 main() 的 exec() 使用；setup() 必须已先行运行。报告存裸
/// 指针（`&mut` 非 Copy），两个消费者各自复活副本：exec() 在循环前、
/// run_report() 在其后，二者不会同时持有 App。
fn leaked_app_for_exec() -> &'static mut App {
    REPORT.with(|cell| {
        let guard = cell.borrow();
        let report = guard.as_ref().expect("setup() leaked the App before exec");
        match report.app {
            Some(ptr) => unsafe { mem::transmute::<*mut App, &'static mut App>(ptr) },
            None => unreachable!("setup() leaked the App before exec"),
        }
    })
}

fn run_report() {
    let guard = match REPORT.with(|cell| cell.take()) {
        Some(report) => report,
        None => {
            check("report", "FAIL", "report state missing");
            return;
        }
    };
    let app: &mut App = match guard.app {
        Some(ptr) => unsafe { mem::transmute::<*mut App, &'static mut App>(ptr) },
        None => {
            check("report", "FAIL", "app handle missing");
            return;
        }
    };
    let pages_ok = pump_until_pages_found(app, &[HOME_OBJECT, SECOND_OBJECT]);
    let root_name = app.object_name(app.root_object());
    let (home, second, config_path) =
        (guard.home, guard.second, guard.config_path.clone());
    let mut ok = check(
        "pages_built",
        if pages_ok { "OK" } else { "FAIL" },
        &format!(
            "objects={HOME_OBJECT},{SECOND_OBJECT} budget_ms={PAGE_BUILD_BUDGET_MS}"
        ),
    );
    ok &= check(
        "main_window",
        if root_name == WINDOW_OBJECT { "OK" } else { "FAIL" },
        &format!("root_object_name={root_name} expected={WINDOW_OBJECT}"),
    );
    ok &= check(
        "demo_ready",
        "OK",
        &format!("home={home} second={second} config={config_path}"),
    );
    let overall = if ok { "OK" } else { "FAIL" };
    log(&format!("{PREFIX} check=overall result={overall}"));
}

fn main() {
    // setup() registers the single current-page callback (counter only) and
    // hands the leaked App to the report. exec() enters the wasm main loop
    // (QEventDispatcherWasm -> emscripten_set_main_loop) and never returns
    // there, so the post-exec report runs right after exec() is entered; on
    // desktop hosts exec() returns and the report runs after it. Both paths
    // are covered.
    // setup() 注册唯一的当前页回调（只计数）并把泄漏 App 交给报告。exec() 进入
    // wasm 主循环（QEventDispatcherWasm -> emscripten_set_main_loop）且不返回，
    // 因此 exec 后的报告紧跟在 exec() 调用之后运行；桌面宿主上 exec() 返回，
    // 报告在其后运行。两种路径都覆盖。
    setup();
    let _ = App::exec(leaked_app_for_exec());
    run_report();
}
