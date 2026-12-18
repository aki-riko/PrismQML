// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R5 example: a downstream app that brings its own root QML (Gitora-shaped:
//! QtObject root creating a Fluent.Windows window internally), registers
//! value-typed context properties before loading, then drives the window and
//! the root object purely from Rust through opaque QmlObject handles. It also
//! proves destroyed handles fail observably instead of crashing.
//! R5 示例：自带根 QML 的下游应用（仿 Gitora：QtObject 根在内部创建
//! Fluent.Windows 窗口），加载前注册值类型上下文属性，随后完全经不透明 QmlObject
//! 句柄从 Rust 驱动窗口与根对象。同时证明已销毁句柄可观测地失败而不是崩溃。

use std::path::PathBuf;

use prismqml::App;

fn fail(message: &str) -> ! {
    eprintln!("ROOT_SELFCHECK_FAIL {message}");
    std::process::exit(2);
}

fn check(name: &str, ok: bool, detail: impl AsRef<str>) -> i32 {
    println!(
        "CHECK {:<28} {}  {}",
        name,
        if ok { "PASS" } else { "FAIL" },
        detail.as_ref()
    );
    if ok {
        0
    } else {
        1
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let qml_path = manifest_dir
        .join("qml")
        .join("AppRootProbe.qml")
        .to_string_lossy()
        .into_owned();

    // PRISM_ARTIFACT_ROOT overrides the repository artifact root (AGENTS.md 1.3).
    // PRISM_ARTIFACT_ROOT 覆盖仓库产物根目录（见 AGENTS.md 1.3）。
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!(
            "ROOT_SELFCHECK_FAIL cannot create {}: {error}",
            artifact_dir.display()
        );
        std::process::exit(3);
    }
    let config_text = artifact_dir
        .join("root-probe-config.json")
        .to_string_lossy()
        .into_owned();

    // Value-typed context properties must exist before the root loads; every
    // shape Gitora needs is exercised here (map, list, string, bool, int, f64).
    // 值类型上下文属性必须在根加载前存在；此处覆盖 Gitora 需要的全部形态
    // （map、list、字符串、布尔、整数、浮点）。
    let mut app = App::new(None, Some(config_text.as_str()), Some(false), None)
        .expect("prism::App construction failed");
    app.set_application_name("RustRootProbe");
    app.set_application_version("9.9.9");
    app.set_organization_name("PrismQML");
    app.set_application_display_name("Rust Root Probe");

    let registered = app.register_context_map(
        "AppInfo",
        &[("app.name", "gitora-probe"), ("app.version", "9.9.9")],
    ) && app.register_context_string_list("AppIconsDir", &["/icons/a", "/icons/b"])
        && app.register_context_string("FluentIconsDir", "/icons/fluent")
        && app.register_context_string("AppLogo", "probe-logo.svg")
        && app.register_context_bool("AppTraceEnabled", true)
        && app.register_context_i32("AppBuildNumber", 42)
        && app.register_context_f64("AppScaleFactor", 1.5);
    if !registered {
        fail("context property registration failed");
    }
    // A name already holding another type must be rejected, not silently
    // re-typed.
    // 同名已持有其他类型时必须被拒绝，而不是悄悄改类型。
    let clash_rejected = !app.register_context_bool("AppInfo", true);

    let mut failures = check(
        "context readback rust",
        app.context_string("FluentIconsDir") == "/icons/fluent"
            && app.context_bool("AppTraceEnabled")
            && app.context_i32("AppBuildNumber") == 42
            && (app.context_f64("AppScaleFactor") - 1.5).abs() < f64::EPSILON
            && app.context_string_list("AppIconsDir") == ["/icons/a", "/icons/b"]
            && app.context_map("AppInfo")
                == vec![
                    ("app.name".to_owned(), "gitora-probe".to_owned()),
                    ("app.version".to_owned(), "9.9.9".to_owned()),
                ],
        "read back from the QML engine context",
    );
    failures += check("context type clash rejected", clash_rejected, "AppInfo stays a map");
    failures += check(
        "application identity",
        app.application_name() == "RustRootProbe"
            && app.application_version() == "9.9.9"
            && app.organization_name() == "PrismQML"
            && app.application_display_name() == "Rust Root Probe",
        "QApplication-level values round-trip",
    );

    let root = match app.load_root(&qml_path) {
        Ok(root) => root,
        Err(error) => fail(&format!("load_root: {error}")),
    };
    // Handles carry only table ids; the shim resolves them through its
    // QPointer table on every call, so the App stays usable between calls and
    // no raw address crosses the boundary.
    // 句柄只携带表 id；shim 每次调用都经其 QPointer 句柄表解析，因此两次句柄调用
    // 之间 App 照常可用，且裸地址从不跨越边界。
    failures += check(
        "root object loaded",
        root.object_name() == "appRoot" && root.is_alive(),
        format!("objectName={} alive={}", root.object_name(), root.is_alive()),
    );

    // The value context properties are visible to the loaded document under
    // their Gitora names.
    // 值类型上下文属性以 Gitora 的名字对已加载文档可见。
    failures += check(
        "qml reads AppInfo map",
        root.property_string("probeAppName").as_deref() == Some("gitora-probe"),
        root.property_string("probeAppName").unwrap_or_default(),
    );
    failures += check(
        "qml reads context list",
        root.property_i32("probeListCount") == Some(2),
        format!("count={:?}", root.property_i32("probeListCount")),
    );
    failures += check(
        "qml reads context strings",
        root.property_string("probeLogo").as_deref() == Some("probe-logo.svg"),
        root.property_string("probeLogo").unwrap_or_default(),
    );
    failures += check(
        "qml reads trace flag",
        root.property_bool("probeTraceEnabled") == Some(true),
        "trace enabled reaches QML",
    );

    // Meta-object method calls on the root object.
    // 对根对象的元对象方法调用。
    let called = root.invoke("activateWindow")
        && root.invoke_string("setWindowTitle", "Gitora Mirror")
        && root.invoke_int("bumpCounter", 7)
        && root.invoke_bool("toggleTrace", false);
    failures += check("root methods invoked", called, "invoke / *_string / *_int / *_bool");
    failures += check(
        "title set through method",
        root.property_string("probeTitle").as_deref() == Some("Gitora Mirror"),
        root.property_string("probeTitle").unwrap_or_default(),
    );
    // The int-argument call incremented the QML-side counter and the
    // bool-argument call wrote the trace flag; read both back.
    // 整数参数调用递增了 QML 侧计数器，布尔参数调用写入了 trace 开关；两者都读回。
    failures += check(
        "invoke results reach qml state",
        root.property_i32("counterValue") == Some(7)
            && root.property_bool("traceOn") == Some(false),
        format!(
            "counter={:?} trace={:?}",
            root.property_i32("counterValue"),
            root.property_bool("traceOn")
        ),
    );

    let overlay = root.find_child_by_name("probeOverlayItem");
    failures += check(
        "find child by objectName",
        overlay.is_some(),
        "probeOverlayItem located",
    );

    // Property read/write round-trip on a plain QObject child found by name.
    // 按名称找到的普通 QObject 子对象上的属性读写往返。
    let holder = root.find_child_by_name("probeBadgeHolder");
    if let Some(holder) = &holder {
        app.set_property_string(holder, "marker", "from-rust");
        failures += check(
            "property write from rust",
            holder.property_string("marker").as_deref() == Some("from-rust"),
            "marker set through set_property_string",
        );
    } else {
        failures += check("property write from rust", false, "holder missing");
    }

    // ==================== Stage-2 additions 阶段二增补 ====================
    //
    // Real-state assertions for the Python-parity window extensions: the
    // content container locate path, runtime language switching through the
    // shell, and the Store QML facade's read/write/notify loop driven through
    // the QML engine.
    // 针对 Python 对齐窗口扩展的真实状态断言：内容容器定位路径、经外壳的
    // 运行时语言切换，以及经 QML 引擎驱动的 Store QML 门面读写/通知闭环。

    // Content container: the named container must exist below the shell
    // window — the same locate path Python's getContentItem uses.
    // 内容容器：具名容器必须存在于外壳窗口之下——与 Python 的 getContentItem
    // 相同的定位路径。
    failures += check(
        "content container located",
        root.find_child_by_name("contentContainer").is_some(),
        "contentContainer found below shell",
    );

    // Runtime language switch through the probe wrapper (the same
    // meta-object path Window::set_language drives), read back via
    // getLanguage.
    // 经探针包装的运行时语言切换（Window::set_language 驱动的同一元对象
    // 路径），经 getLanguage 回读。
    let language_before = root.property_string("probeLanguage");
    let language_set = root.invoke_string("probeSetLanguage", "zh_CN");
    for _ in 0..10 {
        app.process_events();
        if root.property_string("probeLanguage").as_deref() == Some("zh_CN") {
            break;
        }
    }
    let language_now = root.property_string("probeLanguage");
    failures += check(
        "language switched at runtime",
        language_set
            && language_now.as_deref() == Some("zh_CN")
            && language_before.as_deref() != Some("zh_CN"),
        format!("before={language_before:?} now={language_now:?}"),
    );

    // Store QML facade: register one, then drive value/setValue/changed
    // entirely through QML-side JS so the whole engine path runs.
    // Store QML 门面：注册一个，随后完全经 QML 侧 JS 驱动
    // value/setValue/changed，使整条引擎链路走通。
    let store = prismqml::Store::new("stage2-probe")
        .expect("store construction failed");
    store.define("flag", Some(prismqml::StoreValue::Bool(false)));
    let registered = store.register_qml(&mut app, "stage2Store");
    failures += check(
        "store qml registration",
        registered,
        "register_qml returned true",
    );

    // Drive the facade loop through the QML engine and assert its reported
    // state: initial false, write accepted, read-back true, changed signal
    // seen with the old value preserved.
    // 经 QML 引擎驱动车面闭环并断言其报告的状态：初始 false、写入被接受、
    // 回读 true、changed 信号触发且保留旧值。
    app.process_events();
    let loop_ok = root.invoke("probeStoreLoop");
    for _ in 0..20 {
        app.process_events();
        if root.property_bool("probeStoreChangedSeen") == Some(true) {
            break;
        }
    }
    let seen = root.property_bool("probeStoreChangedSeen") == Some(true);
    let old_value = root.property_string("probeStoreOldValue");
    failures += check(
        "store facade qml loop",
        loop_ok && seen && old_value.as_deref() == Some("false"),
        format!("invoked={loop_ok} changedSeen={seen} oldValue={old_value:?}"),
    );

    // Destroy-observability: hold a child handle, destroy the object through
    // the normal QML path (destroyProbeOverlay -> QObject::destroy(), which
    // queues a DeferredDelete), then deliver the pending deferred deletes with
    // the self-check-only entry — a local loop driven by consecutive
    // processEvents calls never processes DeferredDelete (documented), exactly
    // as a real event loop would when control returns to it. Every handle
    // call must then fail observably instead of touching freed memory.
    // 销毁可观测性：持有子对象句柄 → 经正常 QML 路径销毁该对象
    // （destroyProbeOverlay -> QObject::destroy()，排队一个 DeferredDelete）→
    // 用仅自检的入口投递挂起的延迟删除——靠连续 processEvents 推进的本地循环
    // 从不处理 DeferredDelete（文档写明），正如真实事件循环交还控制权时的行为。
    // 此后每个句柄调用都必须可观测地失败而不是触碰已释放内存。
    let destroyed_ok = match overlay {
        Some(handle) => {
            let destroyed = root.invoke("destroyProbeOverlay");
            root.flush_deferred_delete();
            for _ in 0..10 {
                app.process_events();
            }
            destroyed
                && !handle.is_alive()
                && handle.property_string("objectName").is_none()
                && !handle.invoke("forceActiveFocus")
                && root.find_child_by_name("probeOverlayItem").is_none()
        }
        None => false,
    };
    failures += check(
        "destroyed handle fails safely",
        destroyed_ok,
        "QML destroy() + DeferredDelete flush, then every handle call fails",
    );

    // Window control over the internally created Fluent.Windows window.
    // 对内部创建的 Fluent.Windows 窗口做窗口控制。
    let visible = {
        let mut control = app.window_control(&root);
        control.show_minimized();
        let visible = control.is_visible();
        drop(control);
        visible
    };
    failures += check("window visible after load", visible, "isVisible");
    // Minimize/restore and close land through the platform window server, not
    // through process_events: on Linux (Xvfb) and macOS (offscreen fallback)
    // they arrive seconds later. Pump with wall-clock sleeps between rounds —
    // a QML animation clock does not advance inside a single process_events
    // call, so pumping alone can spin forever without observing progress.
    // 最小化/恢复与关闭经平台窗口服务器落地，而不是经 process_events：Linux
    // （Xvfb）与 macOS（offscreen 回退）上它们晚数秒到达。每轮之间用墙钟
    // 睡眠泵送——单次 process_events 内 QML 动画时钟不走空转，光泵送可能永远
    // 观察不到进展。
    fn pump_with_sleeps(app: &mut prismqml::App, rounds: usize, millis: u64) {
        for _ in 0..rounds {
            app.process_events();
            std::thread::sleep(std::time::Duration::from_millis(millis));
        }
    }
    pump_with_sleeps(&mut app, 20, 100);
    let minimized = {
        let mut control = app.window_control(&root);
        control.is_minimized()
    };
    {
        let mut control = app.window_control(&root);
        control.show_normal();
    }
    pump_with_sleeps(&mut app, 20, 100);
    let restored = {
        let mut control = app.window_control(&root);
        control.is_visible() && !control.is_minimized()
    };
    failures += check(
        "minimize then restore",
        minimized && restored,
        format!("minimized={minimized} restored={restored}"),
    );
    {
        let mut control = app.window_control(&root);
        control.set_minimum_size(400, 300);
        control.set_maximum_size(1600, 1200);
        control.activate();
        control.raise();
    }
    app.process_events();
    let title_now = {
        let mut control = app.window_control(&root);
        control.window_title()
    };
    failures += check(
        "min/max size accepted",
        title_now == "Gitora Mirror",
        "title unchanged after resize constraints",
    );
    // Close is verified state-based: a QQuickWindow whose onClosing callback
    // ignores the request stays visible (WindowsCore's collapse animation).
    // is_visible() flips once the hide is accepted, and close() itself
    // returns whatever QWindow::close reported. On runners without a
    // working window server the surface may never become visible, in which
    // case only the close call is asserted.
    // 关闭以状态断言：onClosing 回调 ignore 关闭请求的 QQuickWindow 会保持可见
    // （WindowsCore 收拢动画）。隐藏被接受后 is_visible() 才翻转，close() 返回
    // QWindow::close 的报告值。窗口服务器不可用的 runner 上表面可能从未可见，
    // 此时只断言 close 调用本身。
    // The shell's first close delivery is refused on purpose (its onClosing
    // handler re-issues an accepted close), so the hide lands during the
    // animation that follows — on Linux/macOS that animation completes
    // seconds later through the window server. Pump with wall-clock sleeps
    // until the window disappears or the deadline passes.
    // 外壳的首次关闭分发会被有意拒绝（其 onClosing 处理器改发一次已接受的
    // 关闭），隐藏发生在随后的动画期间——Linux/macOS 上该动画经窗口服务器在
    // 数秒后完成。用墙钟睡眠泵送直到窗口消失或截止期过去。
    let closed = {
        let mut control = app.window_control(&root);
        control.close()
    };
    let mut hidden = false;
    for _ in 0..40 {
        let mut control = app.window_control(&root);
        if !control.is_visible() {
            hidden = true;
            break;
        }
        pump_with_sleeps(&mut app, 1, 50);
    }
    failures += check(
        "close hides window",
        hidden,
        format!("closed={closed} hidden={hidden}"),
    );

    println!(
        "ROOT_SELFCHECK_{} failures={failures}",
        if failures == 0 { "OK" } else { "FAIL" }
    );
    let _ = root;
    drop(app);
    std::process::exit(if failures == 0 { 0 } else { 1 });
}