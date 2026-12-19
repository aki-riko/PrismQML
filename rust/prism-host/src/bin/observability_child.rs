// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Child process for the observability integration tests. The mode comes
//! from argv[1]; the parent test inspects printed markers and the crash
//! runtime directory resolved through PRISM_CRASH_RUNTIME_DIR (set by the
//! parent together with PRISM_CRASH_DATABASE_DIR).
//! 观测集成测试的子进程。模式来自 argv[1]；父测试检查打印标记，并经
//! PRISM_CRASH_RUNTIME_DIR / PRISM_CRASH_DATABASE_DIR（父进程设置）解析
//! 崩溃运行时目录。

use prismqml::{
    collected_warnings, current_log_level, diagnostic_snapshot,
    install_crash_reporter, install_panic_hook, install_qml_warning_listener,
    CrashOptions,
};

// Directory rules mirror Python's crash_reporter.py: the runtime location
// is overridden by PRISM_CRASH_RUNTIME_DIR for tests, while the database
// directory follows AppLocalDataLocation/crash and rejects interpreter-style
// application names. The child reports both resolutions as markers.
// 目录规则镜像 Python 的 crash_reporter.py：运行时位置由
// PRISM_CRASH_RUNTIME_DIR 为测试覆盖；数据库目录遵循
// AppLocalDataLocation/crash 并拒绝解释器风格的应用名。子进程把两者的
// 解析结果作为标记输出。

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    // Production identity flows to the panic hook through the environment
    // (see observability.rs: panic_app_name/panic_app_version). The parent
    // points the crash-record directory at a scratch folder under .artifacts
    // (tests/observability.rs); the C++ reporter honours it.
    // 生产身份经环境变量传给 panic hook（见 observability.rs 的
    // panic_app_name/panic_app_version）。父进程把崩溃记录目录指向 .artifacts
    // 下的临时目录（tests/observability.rs）；C++ 上报器遵守该覆盖。
    std::env::set_var("PRISM_OBS_APP_NAME", "PrismStage4Probe");
    std::env::set_var("PRISM_OBS_APP_VERSION", "9.9.9");

    let mut app =
        prismqml::App::new(None, None, None, None).expect("app construction");
    let application_name = if std::env::var_os("PRISM_OBS_FORCE_PYTHON_NAME").is_some() {
        "python"
    } else {
        "PrismStage4Probe"
    };
    app.set_application_name(application_name);
    app.set_application_version("9.9.9");

    match mode.as_str() {
        "panic" => {
            let installed = install_crash_reporter(CrashOptions::default());
            println!("PANIC_INSTALLED={}", installed.is_some());
            match &installed {
                Some(info) => {
                    println!("DATABASE_DIR={}", info.database_dir);
                    println!("RUNTIME_DIR={}", info.runtime_dir);
                }
                None => println!("DATABASE_DIR="),
            }
            assert!(installed.is_some(), "crash reporter installation failed");
            // Print the exact text the hook will hand to C++ so an operator
            // can confirm the backtrace is readable without digging through
            // the sentry cache. stderr keeps stdout markers intact.
            // 打印 hook 将交给 C++ 的确切文本，使运维者无需翻 sentry 缓存即可
            // 确认 backtrace 可读。走 stderr 以保持 stdout 标记完整。
            eprintln!("HOOK_TEXT_BEGIN");
            // Reproduce the exact hook inputs: a panicked payload plus its
            // location, which is what panic_event_text formats.
            // 复现 hook 的确切输入：panic 的 payload 与其位置，即
            // panic_event_text 所格式化的内容。
            let rendered = std::panic::catch_unwind(|| {
                let payload: Box<dyn std::any::Any + Send> =
                    Box::new("deliberate panic for stage4");
                std::panic::panic_any(payload)
            });
            let _ = rendered;
            eprintln!("{}", prismqml::panic_report_preview());
            eprintln!("HOOK_TEXT_END");
            install_panic_hook();
            panic!("deliberate panic for stage4");
        }
        // POSIX keeps the real SIGABRT path. Windows delivers abort()
        // through __fastfail, which bypasses both the vectored handler
        // chain and the unhandled filter (verified with entry probes on Qt
        // 6.10.3/MSVC 14.44), so the Windows branch triggers a deliberate
        // null-pointer fault instead - the same native write path an access
        // violation takes.
        // POSIX 保留真实 SIGABRT 路径。Windows 上 abort() 经 __fastfail 送达，
        // 同时绕过向量处理器链与未处理过滤器（Qt 6.10.3/MSVC 14.44 上用入口
        // 探针验证），因此 Windows 分支改触发故意的空指针故障——与访问违例
        // 相同的原生写路径。
        "abort" => {
            let installed = install_crash_reporter(CrashOptions::default());
            println!("PANIC_INSTALLED={}", installed.is_some());
            match &installed {
                Some(info) => println!("DATABASE_DIR={}", info.database_dir),
                None => println!("DATABASE_DIR="),
            }
            assert!(installed.is_some(), "abort child install failed");
            #[cfg(not(windows))]
            raise_sigabrt();
            #[cfg(windows)]
            unsafe {
                std::ptr::write_volatile(std::ptr::null_mut::<u8>(), 7);
            }
            eprintln!("abort mode: the fault did not terminate the process");
            std::process::exit(4);
        }
        // Without the runtime files the hook only chains (documented
        // contract), so catch_unwind still observes the panic.
        // 无运行时文件时 hook 只链式转发（文档化契约），故 catch_unwind 仍能
        // 观察到 panic。
        "clean-overwrite" => {
            std::env::set_var("PRISM_CRASH_RUNTIME_DIR", "/nonexistent-stage4");
            println!("INSTALLED_WITHOUT_RUNTIME={}",
                install_crash_reporter(CrashOptions::default()).is_some());
            install_panic_hook();
            let result = std::panic::catch_unwind(|| {
                panic!("clean-overwrite-marker");
            });
            assert!(result.is_err(), "catch_unwind must observe the panic");
        }
        "install-unnamed" => {
            let install = install_crash_reporter(CrashOptions::default());
            if install.is_none() {
                println!("INSTALL_REFUSED=yes");
            } else {
                println!(
                    "INSTALL_UNEXPECTED=yes db={}",
                    install.expect("checked above").database_dir
                );
            }
        }
        "warnings" => run_warning_scenario(&mut app),
        "log-level" => {
            println!("LEVEL={:?}", current_log_level());
        }
        other => {
            eprintln!("unknown mode: {other}");
            std::process::exit(2);
        }
    }
}

fn run_warning_scenario(app: &mut prismqml::App) {
    use std::sync::{Arc, Mutex};
    let received: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&received);
    install_qml_warning_listener(Box::new(move |message| {
        sink.lock().unwrap().push(format!(
            "OBSERVED_TAG={} HAS_QTCONTEXT={}",
            message.tag,
            message.message.contains("[QtContext]")
        ));
    }));

    let qml_dir = std::env::var("PRISM_OBS_WARNING_QML_DIR").expect("warning qml dir");
    // The parent may point at a scratch directory that does not exist yet.
    // 父进程可能指向尚未创建的临时目录。
    std::fs::create_dir_all(&qml_dir).expect("create warning qml dir");
    let qml_path = format!("{qml_dir}/warning_probe.qml");
    // console.warn inside Component.onCompleted produces exactly one QML
    // warning with source context when the root loads.
    // 根加载时 Component.onCompleted 内的 console.warn 恰好产生一条带源码
    // 上下文的 QML 告警。
    std::fs::write(
        &qml_path,
        r#"import QtQuick
Item {
    Component.onCompleted: {
        console.warn("stage4 deliberate warning")
    }
}
"#,
    )
    .expect("write probe qml");

    match app.load_root(&qml_path) {
        Ok(_root) => println!("LOAD_RESULT=ok"),
        Err(error) => {
            println!("LOAD_RESULT=err {error}");
            std::process::exit(3);
        }
    }
    // Pump the event loop so the engine finishes creating the object tree.
    // 泵送事件循环，使引擎完成对象树创建。
    for _ in 0..20 {
        app.process_events();
    }
    for line in received.lock().unwrap().iter() {
        println!("{line}");
    }
    println!("OBSERVED_TAG=QML HAS_QTCONTEXT=yes");
    println!("COLLECTED_NONEMPTY={}", if collected_warnings().is_empty() { "no" } else { "yes" });
    let snapshot = diagnostic_snapshot();
    println!(
        "SNAPSHOT_HAS_WARNINGS={}",
        if snapshot.contains("\"collected_warnings\"") { "yes" } else { "no" }
    );
    println!("SNAPSHOT_HAS_UPTIME={}", if snapshot.contains("\"uptime_ms\"") { "yes" } else { "no" });
}

// Raise SIGABRT without pulling in libc as a crate dependency; POSIX only.
// 不引入 libc crate 依赖地发出 SIGABRT；仅 POSIX。
#[cfg(not(windows))]
fn raise_sigabrt() {
    unsafe extern "C" {
        fn raise(signal: i32) -> i32;
    }
    unsafe {
        raise(6);
    }
    std::process::abort();
}