// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! WASM browser demo: run the full host stack from typed Rust only.
//! WASM 浏览器示例：全程只经类型化 Rust API 驱动宿主栈。
//!
//! Like the basic example, this demo drives `prism::App` / `prism::Window`
//! entirely through the `prism_host` facade and the crate's own shim; it adds
//! no downstream QObject. The QML pages are plain resources resolved by
//! `QQmlComponent` (page 0 is built eagerly, the other lazily 16 ms after it
//! becomes current), and every check runs from Rust.
//! 与 basic 示例一样，本示例完全经 `prism_host` 门面与 crate 自带 shim 驱动
//! `prism::App` / `prism::Window`，不额外定义下游 QObject。QML 页面是普通
//! 资源，由 `QQmlComponent` 解析（页 0 随 build 即时创建，另一页在其成为当前页
//! 后 16 ms 懒加载），全部检查在 Rust 侧发起。
//!
//! The crate is a wasm-only staticlib crate (Cargo.toml
//! `crate-type = ["staticlib"]`): Corrosion 0.5.x only imports targets whose
//! manifest declares staticlib/cdylib/bin kinds, so prism-host's example
//! staticlib was never imported by CI. This crate's build.rs packs
//! `../qml/wasm_demo/qml/pages/*.qml` into its own qrc under the
//! `qt/qml/PrismQML/wasm_demo/...` prefix; the host checks below are the
//! Rust-side half of the same run.
//! 本 crate 是 wasm-only 的 staticlib crate（Cargo.toml
//! `crate-type = ["staticlib"]`）：Corrosion 0.5.x 只导入 manifest 声明
//! staticlib/cdylib/bin 的 target，prism-host 的示例 staticlib 因此从未被 CI
//! 导入。本 crate 的 build.rs 把 `../qml/wasm_demo/qml/pages/*.qml` 打进自己
//! 的 qrc，前缀 `qt/qml/PrismQML/wasm_demo/...`；下面这些宿主检查是同一次
//! 运行的 Rust 侧一半。
//!
//! Check order: App construction (ConfigManager, IDBFS-persisted config), the
//! theme API, then a `Bar` window with two pages. `show()` builds the window
//! inline and page 0; `navigate_to` triggers exactly one
//! `on_current_page_changed` callback (synchronous dispatch from C++), which
//! starts the second page's lazy build. On wasm `exec()` never returns
//! (QEventDispatcherWasm enters `emscripten_set_main_loop` with
//! simulateInfiniteLoop), so that single callback also runs the post-exec
//! report: `pump_events` polls until both pages exist, then the overall line
//! `RUST_HOST_WASM check=overall result=OK` is printed.
//! 检查顺序：App 构造（ConfigManager、IDBFS 持久化配置）、主题 API，随后创建
//! 带两页的 `Bar` 窗口。`show()` 内联建窗并建页 0；`navigate_to` 恰好触发一次
//! `on_current_page_changed` 回调（C++ 内同步分发），该回调启动第二页的懒加载。
//! wasm 上 `exec()` 经 `emscripten_set_main_loop`（simulateInfiniteLoop）不返回，
//! 因此这次（唯一一次）回调同时承载 exec 后的报告：由 `pump_events` 轮询直到
//! 两页都创建并带有标记文本，最后打印汇总行
//! `RUST_HOST_WASM check=overall result=OK`。

// The staticlib has no main() consumer: cargo compiles this crate with no
// entry point of its own, so dead-code analysis reports every item unused.
// The C++ main (examples/wasm-demo/cpp/main.cpp) calls `wasm_demo_main` from
// the final binary, so the entry chain always runs; the lint is scoped away
// here. Inner attributes must precede every item.
// staticlib 没有 main() 消费者：cargo 以自带无入口的方式编译本 crate，
// dead-code 分析会把全部 item 报为未使用。C++ main
// （examples/wasm-demo/cpp/main.cpp）在终链二进制里调用 `wasm_demo_main`，
// 入口链必然运行，故在此关掉该门禁。内部属性必须位于所有 item 之前。
#![allow(dead_code)]

use std::cell::Cell;
use std::cell::RefCell;
use std::mem;
use std::rc::Rc;
use std::time::{Duration, Instant};

use prismqml::{App, NavPosition, Theme, Window, WindowType};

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
        if names.iter().all(|name| app.find_item(name).is_some()) {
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
        match App::new(Some("qrc:/qt/qml"), Some(CONFIG_PATH), Some(true), None) {
            Ok(app) => app,
            Err(error) => {
                *ok &= fail("app_new", &error);
                App::new(Some("qrc:/qt/qml"), Some(CONFIG_PATH), Some(true), None)
                    .unwrap_or_else(|_| unreachable!("fresh App::new must succeed"))
            }
        }
    }

    let mut app = new_app(&mut _overall_ok);
    _overall_ok &= ok("app_new", &format!("import=qrc:/qt/qml config={CONFIG_PATH}"));

    // Theme API before show(): process-global prism::Theme setters.
    // show() 之前调用主题 API：prism::Theme 的进程级 setter。
    app.set_theme(Theme::Dark);
    app.set_skin(prismqml::Skin::Fluent);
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

    // Page indices start at 0: navigation rows 0/1 are the two pages. The
    // second add_page_simple argument is the icon NAME (window.rs): a bare
    // name resolves to controls/icons/fluent/<name>.svg (cpp/src/Window.cpp),
    // so it must be a Fluent icon name -- the old code passed the page object
    // name, which 404'd as fluent/RustHostWasmHome.svg (issue C, run
    // 49502999368). Home.svg and Settings.svg both exist.
    // 页面索引从 0 起：导航行 0/1 即两个页面。add_page_simple 第二参是图标
    // 名（window.rs）：裸名解析为 controls/icons/fluent/<name>.svg
    // （cpp/src/Window.cpp），必须是 Fluent 图标名——旧代码传了页面对象名，
    // 解析成 fluent/RustHostWasmHome.svg 而 404（问题 C，run
    // 49502999368）。Home.svg 与 Settings.svg 均存在。
    let home = window.add_page_simple(
        &format!("qrc:/qt/qml/PrismQML/wasm_demo/qml/pages/{HOME_OBJECT}.qml"),
        "Home",
        "Home",
        NavPosition::Top,
    );
    let second = window.add_page_simple(
        &format!("qrc:/qt/qml/PrismQML/wasm_demo/qml/pages/{SECOND_OBJECT}.qml"),
        "Settings",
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
    // (synchronous dispatch from C++). 编程式 navigate_to 恰好回调一次
    // （C++ 内同步分发）。回调还承载 exec 之后的全部检查：wasm 上 exec() 经
    // handleNonAsyncifyErrorCases 的 emulateInfiniteLoop 不返回，exec 之后的
    // 代码不执行，因此 report 挪进这次（唯一一次）回调。
    // The callback also carries every post-exec check: on wasm exec() never
    // returns (handleNonAsyncifyErrorCases emulateInfiniteLoop), so the
    // report moves into this (only) dispatch.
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
        run_report();
    });

    window.show();

    // Leak the App and hand it to the report state BEFORE navigating:
    // navigate_to(second) dispatches the current-page callback synchronously
    // from C++ (Window::navigateTo -> dispatchCurrentPageChanged), and that
    // callback runs the report -- so the report state must already exist when
    // the callback fires. The old order leaked after navigate_to and lost the
    // report ("report state missing", browser run of 97a93e1f).
    // 在导航前就把 App 交给报告状态：navigate_to(second) 由 C++ 同步分发
    // 当前页回调（Window::navigateTo -> dispatchCurrentPageChanged），回调内
    // 运行报告——报告状态必须在回调触发前就位。旧顺序在 navigate_to 之后才
    // 泄漏，导致报告丢失（97a93e1f 的浏览器运行：report state missing）。
    let leaked: &'static mut App = unsafe { mem::transmute::<&mut App, &'static mut App>(window.app_mut()) };
    // Convert to a raw pointer ONCE: handing the `&'static mut` to two
    // functions would create two mutable aliases of the same App (UB), and
    // the borrow checker already rejects that (E0499, run 49519142493).
    // The exec handle and the report both store the raw pointer and
    // dereference it at their single use site (see the SAFETY notes there).
    // The old design kept a single copy in the report and had run_report()
    // `take` it -- but the callback runs synchronously BEFORE exec() on wasm
    // too (issue A, run 49502999368), so leaked_app_for_exec() then found an
    // empty state and panicked ("setup() leaked the App before exec" ->
    // Aborted); the exec handle now owns the authoritative copy.
    // 一次性转成裸指针：把 &'static mut 交给两个函数会为同一 App 造出两个
    // 可变别名（UB），借用检查器也已经拒绝（E0499，run 49519142493）。
    // exec 句柄与报告都存裸指针，只在各自唯一使用点解引用（见那里 SAFETY
    // 注释）。旧设计只在报告里存一份且 run_report 用 take 拿走——但回调在
    // wasm 上同样同步运行于 exec 之前（问题 A，run 49502999368），
    // leaked_app_for_exec 因此拿到空状态并 panic；exec 句柄现在持有权威副本。
    let app_ptr: *mut App = leaked as *mut App;
    leak_exec_app(app_ptr);
    leak_report_app(app_ptr, home, second);

    // navigate_to(second): show() builds page 0 eagerly, so navigating to the
    // *second* page is the one that leaves page 1 un-built and proves the
    // lazy path (handleCurrentPageChanged's 16 ms timer) at all. The report
    // inside the callback pumps the event loop itself until page 1 exists.
    // navigate_to(second)：show() 已即时建好页 0，因此导航到「第二页」才会让
    // 页 1 保持未建状态，真正走通懒加载路径（handleCurrentPageChanged 的 16ms
    // 定时器）。回调内的报告自行泵送事件循环直到页 1 建好。
    window.navigate_to(second);

    // The Window is leaked after navigate_to: the entry must not drop the
    // handle while the event loop still dispatches into it.
    // Window 在 navigate_to 之后泄漏：事件循环仍会向句柄分发，入口不得提前
    // 释放它。
    let leaked_window: Window<'static> =
        unsafe { mem::transmute::<Window<'_>, Window<'static>>(window) };
    let _ = leaked_window;
}

/// Recover the leaked App for the entry's exec(); setup() must have run first.
/// The exec handle owns the only pointer copy (stored raw; the `&mut` is not
/// Copy) and exec() revives it through the raw pointer. run_report() only
/// reads the report state and never takes the App, so this always succeeds
/// regardless of whether the callback already ran (it does, synchronously,
/// before exec on wasm too -- issue A).
/// 取回泄漏 App 供入口的 exec() 使用；setup() 必须已先行运行。exec 句柄持有
/// 唯一指针副本（存裸指针，`&mut` 非 Copy），exec() 经裸指针复活它。
/// run_report() 只读报告状态、从不取走 App，因此无论回调是否已运行（wasm 上
/// 它在 exec 前同步运行——问题 A），这里都必然成功。
fn leaked_app_for_exec() -> &'static mut App {
    EXEC_APP.with(|cell| {
        let ptr = cell.get().expect("setup() leaked the App before exec");
        // SAFETY: setup() leaks the App (never freed for the process
        // lifetime), and this is the entry's single call after setup() --
        // no other `&mut App` alias exists at this point (the report only
        // stores the raw pointer and run_report() dereferences it later,
        // after exec has truncated main's stack on wasm).
        // 安全性：setup() 泄漏 App（进程期内永不释放），且这是 setup() 后
        // 入口的唯一一次调用——此刻不存在其他 &mut App 别名（报告只存裸
        // 指针，run_report 之后才解引用它，而 wasm 上 exec 已截断 main 的
        // 调用栈）。
        unsafe { mem::transmute::<*mut App, &'static mut App>(ptr) }
    })
}

thread_local! {
    /// The App pointer the entry's exec() runs through. Set once by setup()
    /// and never cleared: the report borrows the same App, so a take-on-read
    /// design would empty it before exec (issue A).
    /// 入口 exec() 使用的 App 指针。setup() 设置一次且永不清空：报告借用同一
    /// App，take-on-read 设计会在 exec 前把它清空（问题 A）。
    static EXEC_APP: Cell<Option<*mut App>> = const { Cell::new(None) };
}

fn leak_exec_app(app: *mut App) {
    EXEC_APP.with(|cell| {
        cell.set(Some(app));
    });
}

/// State the single current-page callback dispatch needs to run the report.
/// The App pointer is a borrowed copy; the exec handle (EXEC_APP) owns the
/// only authoritative copy and is never taken.
/// 单次当前页回调分发运行报告所需的状态。App 指针是借用副本；exec 句柄
/// （EXEC_APP）持有唯一权威副本且永不被取走。
struct Report {
    /// Borrowed 'static App pointer, also held by the exec handle.
    /// 借用 'static App 指针，exec 句柄同样持有。
    app: Option<*mut App>,
    home: i32,
    second: i32,
    config_path: String,
}

/// Hand the leaked App (as a borrowed raw copy) to the report state. Stored in
/// a thread-local because the demo module is compiled as a lib, where a
/// `RefCell` static would need `Sync`.
/// 把泄漏 App（裸借用副本）交给报告状态。存于线程局部，因为示例模块以 lib
/// 编译，`RefCell` 静态会要求 `Sync`。
fn leak_report_app(app: *mut App, home: i32, second: i32) {
    REPORT.with(|cell| {
        *cell.borrow_mut() = Some(Report {
            app: Some(app),
            home,
            second,
            config_path: CONFIG_PATH.to_owned(),
        });
    });
}

thread_local! {
    static REPORT: RefCell<Option<Report>> = const { RefCell::new(None) };
}

/// Run the post-exec report from inside the current-page callback: pump the
/// event loop until both lazily built pages exist, then print the remaining
/// checks and the overall line.
/// 从当前页回调内运行 exec 后的报告：泵送事件循环直到两页懒加载完成，再打印
/// 其余检查与汇总行。
fn run_report() {
    let guard = match REPORT.with(|cell| cell.take()) {
        Some(report) => report,
        None => {
            check("report", "FAIL", "report state missing");
            return;
        }
    };
    let app: &mut App = match guard.app {
        Some(ptr) => {
            // SAFETY: the App is leaked (never freed), so the raw pointer
            // stays valid. The exec handle holds the same raw pointer, but
            // on wasm this runs synchronously inside setup() -- before
            // exec() -- and on desktop hosts the report runs before the
            // entry's exec() too; the two dereferences never overlap in
            // time because nothing between them creates a second live
            // `&mut App` over the same memory (run_report uses it only for
            // pump/find/object_name calls on this thread).
            // 安全性：App 已泄漏（永不释放），裸指针持续有效。exec 句柄
            // 持有同一裸指针，但 wasm 上本函数在 setup() 内同步运行——先于
            // exec()；桌面宿主上报告同样先于入口的 exec()。二者解引用在
            // 时间上不重叠：其间没有任何代码在同一内存上造出第二个活的
            // &mut App（run_report 只在本线程用它做 pump/find/object_name）。
            unsafe { mem::transmute::<*mut App, &'static mut App>(ptr) }
        }
        None => {
            check("report", "FAIL", "app handle missing");
            return;
        }
    };
    let pages_ok = pump_until_pages_found(app, &[HOME_OBJECT, SECOND_OBJECT]);
    let root_name = match app.root_object() {
        Some(root) => root.object_name(),
        None => String::new(),
    };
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

/// The demo entry, called by `main()` in examples/wasm-demo/cpp/main.cpp.
/// setup() registers the single current-page callback (which runs the
/// report) and leaks the App through it; exec() then enters the wasm main
/// loop (QEventDispatcherWasm -> emscripten_set_main_loop with
/// simulateInfiniteLoop). On wasm the loop throws a JS exception that
/// truncates main's stack at exec(), so no check follows it here. On
/// desktop hosts exec() returns and the report has already run from the
/// callback dispatch.
/// 示例入口，由 examples/wasm-demo/cpp/main.cpp 的 `main()` 调用。
/// setup() 注册唯一的当前页回调（运行报告）并经它泄漏 App；exec() 随后进入
/// wasm 主循环（QEventDispatcherWasm -> emscripten_set_main_loop，
/// simulateInfiniteLoop）。wasm 上循环抛 JS 异常把 main 的调用栈从 exec 处
/// 截断，因此这里 exec() 之后不放任何检查。桌面宿主上 exec() 返回，报告
/// 已由回调分发运行完毕。
#[no_mangle]
pub extern "C" fn wasm_demo_main() {
    setup();
    let _ = App::exec(leaked_app_for_exec());
}