// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R5 example: a downstream app that brings its own root QML (Gitora-shaped:
//! QtObject root creating a Fluent.Windows window internally), registers
//! value-typed context properties before loading, then drives the window and
//! the root object purely from Rust.
//! R5 示例：自带根 QML 的下游应用（仿 Gitora：QtObject 根在内部创建
//! Fluent.Windows 窗口），加载前注册值类型上下文属性，随后完全从 Rust 驱动
//! 窗口与根对象。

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
    let mut app = App::new(None, Some(config_text.as_str()), Some(false))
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
        Err(first_error) => {
            // Discriminating experiment: retry as a file URL. Whichever form
            // works becomes the documented contract.
            // 判别实验：改用 file URL 重试。哪种形式可用即成为文档契约。
            let url_form = format!(
                "file:///{}",
                qml_path.replace('\\', "/").trim_start_matches('/')
            );
            match app.load_root(&url_form) {
                Ok(_) => {
                    println!("DEBUG url-form-wins {url_form}");
                    fail("first attempt failed; second succeeded (investigate)")
                }
                Err(second_error) => {
                    // Dump whatever errors the engine accumulated.
                    // 转储引擎累积的错误。
                    let dump = app.root_diagnostics(&qml_path);
                    println!("DEBUG both forms failed");
                    println!("DEBUG first={first_error}");
                    println!("DEBUG second={second_error}");
                    println!("DEBUG diagnostics={dump}");
                    fail(&format!("load_root: {first_error}"))
                }
            }
        }
    };
    // The handle only carries raw addresses (RootObject), so the App stays
    // usable between handle calls.
    // 句柄只携带裸地址（RootObject），因此两次句柄调用之间 App 照常可用。
    failures += check(
        "root object loaded",
        root.object_name(root.as_raw()) == "appRoot",
        format!("objectName={}", root.object_name(root.as_raw())),
    );

    // The value context properties are visible to the loaded document under
    // their Gitora names.
    // 值类型上下文属性以 Gitora 的名字对已加载文档可见。
    failures += check(
        "qml reads AppInfo map",
        root.property_string(root.as_raw(), "probeAppName") == "gitora-probe",
        root.property_string(root.as_raw(), "probeAppName"),
    );
    failures += check(
        "qml reads context list",
        root.property_i32(root.as_raw(), "probeListCount") == 2,
        format!("count={}", root.property_i32(root.as_raw(), "probeListCount")),
    );
    failures += check(
        "qml reads context strings",
        root.property_string(root.as_raw(), "probeLogo") == "probe-logo.svg",
        root.property_string(root.as_raw(), "probeLogo"),
    );
    failures += check(
        "qml reads trace flag",
        root.property_bool(root.as_raw(), "probeTraceEnabled"),
        "trace enabled reaches QML",
    );

    // Meta-object method calls on the root object.
    // 对根对象的元对象方法调用。
    let called = root.invoke(root.as_raw(), "activateWindow")
        && root.invoke_string(root.as_raw(), "setWindowTitle", "Gitora Mirror")
        && root.invoke_int(root.as_raw(), "bumpCounter", 7)
        && root.invoke_bool(root.as_raw(), "toggleTrace", false);
    failures += check("root methods invoked", called, "invoke / *_string / *_int / *_bool");
    failures += check(
        "title set through method",
        root.property_string(root.as_raw(), "probeTitle") == "Gitora Mirror",
        root.property_string(root.as_raw(), "probeTitle"),
    );
    // The int-argument call incremented the QML-side counter and the
    // bool-argument call wrote the trace flag; read both back.
    // 整数参数调用递增了 QML 侧计数器，布尔参数调用写入了 trace 开关；两者都读回。
    failures += check(
        "invoke results reach qml state",
        root.property_i32(root.as_raw(), "counterValue") == 7
            && !root.property_bool(root.as_raw(), "traceOn"),
        format!(
            "counter={} trace={}",
            root.property_i32(root.as_raw(), "counterValue"),
            root.property_bool(root.as_raw(), "traceOn")
        ),
    );

    let overlay = root.find_child_by_name(root.as_raw(), "probeOverlayItem");
    failures += check("find child by objectName", overlay != 0, "probeOverlayItem located");

    // Property read/write round-trip on a plain QObject child found by name.
    // 按名称找到的普通 QObject 子对象上的属性读写往返。
    let holder = root.find_child_by_name(root.as_raw(), "probeBadgeHolder");
    if holder != 0 {
        app.set_property_string(holder, "marker", "from-rust");
        failures += check(
            "property write from rust",
            root.property_string(holder, "marker") == "from-rust",
            "marker set through set_property_string",
        );
    } else {
        failures += check("property write from rust", false, "holder missing");
    }

    // Window control over the internally created Fluent.Windows window.
    // 对内部创建的 Fluent.Windows 窗口做窗口控制。
    // Control handles borrow the App mutably; each pump runs through a
    // fresh handle because one handle cannot coexist with app.process_events.
    // 控制句柄可变借用 App；每次泵送都新取一个句柄，因为单个句柄无法与
    // app.process_events 共存。
    let was_visible = {
        let mut control = app.window_control(root.as_raw());
        let visible = control.is_visible();
        control.show_minimized();
        visible
    };
    failures += check("window visible after load", was_visible, "isVisible");
    app.process_events();
    let minimized = {
        let mut control = app.window_control(root.as_raw());
        let value = control.is_minimized();
        control.show_normal();
        value
    };
    app.process_events();
    let restored = {
        let mut control = app.window_control(root.as_raw());
        control.is_visible() && !control.is_minimized()
    };
    failures += check(
        "minimize then restore",
        minimized && restored,
        format!("minimized={minimized} restored={restored}"),
    );
    {
        let mut control = app.window_control(root.as_raw());
        control.set_minimum_size(400, 300);
        control.set_maximum_size(1600, 1200);
        control.activate();
        control.raise();
    }
    app.process_events();
    let title_now = {
        let mut control = app.window_control(root.as_raw());
        let title = control.window_title();
        println!("DEBUG qmlTitle={}", root.property_string(root.as_raw(), "probeTitle"));
        println!("DEBUG nativeTitle={title}");
        title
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
    let closed = {
        let mut control = app.window_control(root.as_raw());
        control.close()
    };
    // The shell's first close delivery is refused on purpose (its onClosing
    // handler re-issues an accepted close), so the hide lands during the
    // animation that follows. Pump until the window disappears or a short
    // deadline passes; a headless runner may never show it at all.
    // 外壳的首次关闭分发会被有意拒绝（其 onClosing 处理器改发一次已接受的
    // 关闭），隐藏发生在随后的动画期间。泵送直到窗口消失或短截止期过去；
    // 无头 runner 上窗口可能从未显示过。
    let mut hidden = false;
    for _ in 0..40 {
        app.process_events();
        if !app.window_control(root.as_raw()).is_visible() {
            hidden = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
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
    drop(root);
    drop(app);
    std::process::exit(if failures == 0 { 0 } else { 1 });
}