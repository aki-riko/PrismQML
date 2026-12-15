// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Runtime probe for the `Updater::open_in_browser` and
//! `Updater::run_installer_and_quit` bindings. One process per mode; it never
//! opens a real browser and launches only the fake installer passed by the
//! integration test.
//! `Updater::open_in_browser` 与 `Updater::run_installer_and_quit` 绑定的运行时
//! 探针。每个模式一个进程；不打开真实浏览器，只启动集成测试传入的假安装包。
//!
//! Usage: updater_runtime_probe browser <expected-url>
//!        updater_runtime_probe installer <installer-exe> <marker-path> [args...]
//! 用法：updater_runtime_probe browser <预期 URL>
//!       updater_runtime_probe installer <安装包 exe> <标记文件路径> [参数...]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use prism_host::{selfcheck, App, Updater};

/// Marker wait after the event loop exits, for the detached installer.
/// 事件循环退出后等待独立安装包写标记的总时长。
const MARKER_TIMEOUT: Duration = Duration::from_secs(15);
const MARKER_POLL: Duration = Duration::from_millis(100);

/// CHECK line verdict; every check prints its own real result.
/// CHECK 行判定；每条检查都打印自己的真实结果。
fn status(ok: bool) -> &'static str {
    if ok {
        "PASS"
    } else {
        "FAIL"
    }
}

fn artifact_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    artifact_root.join("rust").join("prism-host")
}

fn create_app() -> App {
    let artifact_dir = artifact_dir();
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!(
            "UPDATER_RUNTIME_PROBE_FAIL cannot create {}: {error}",
            artifact_dir.display()
        );
        std::process::exit(3);
    }
    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy();
    App::new(None, Some(config_text.as_ref()), Some(false)).expect("prism::App construction failed")
}

fn enable_updater(app: &mut App) -> Updater<'_> {
    match app.enable_auto_update("probe/app", "1.0.0", "Setup") {
        Some(updater) => updater,
        None => {
            println!("UPDATER_RUNTIME_PROBE_FAIL no_updater");
            std::process::exit(1);
        }
    }
}

fn run_browser_mode(mut updater: Updater<'_>, expected: &str) -> i32 {
    // The handler must be installed before calling openInBrowser, otherwise the
    // real system browser would be launched.
    // 必须在调用 openInBrowser 前安装处理器，否则会启动真实系统浏览器。
    let installed = selfcheck::install_browser_handler();
    if !installed {
        println!("CHECK updater openInBrowser FAIL handler_not_installed");
        println!("UPDATER_RUNTIME_PROBE_FAIL mode=browser");
        return 1;
    }

    let accepted = updater.open_in_browser(expected);
    let captured = selfcheck::captured_browser_url();
    let invocations = selfcheck::browser_handler_invocations();
    let captured_ok = captured == expected;
    let accepted_ok = accepted && captured_ok && invocations == 1;
    println!(
        "CHECK updater openInBrowser {} accepted={accepted} captured_ok={captured_ok} invocations={invocations} url={captured}",
        status(accepted_ok)
    );

    // An insecure URL must be rejected before it can reach the handler.
    // 不安全的 URL 必须在到达处理器之前被拒绝。
    let rejected = updater.open_in_browser("http://127.0.0.1/probe-not-allowed");
    let invocations_after = selfcheck::browser_handler_invocations();
    let reject_ok = !rejected && invocations_after == invocations;
    println!(
        "CHECK updater openInBrowserRejectsInsecure {} rejected_ok={reject_ok} invocations={invocations_after}",
        status(reject_ok)
    );

    // Unregister and destroy the receiver. Qt has no API to query whether a
    // scheme is still registered, so this check only proves the handler object
    // was released; the unregister call itself is not externally observable.
    // 注销并销毁接收者。Qt 没有查询 scheme 是否仍注册的 API，因此这里只能证明
    // handler 对象已释放；注销调用本身无法从外部观测。
    selfcheck::uninstall_browser_handler();
    let handler_released = !selfcheck::browser_handler_installed()
        && selfcheck::captured_browser_url().is_empty()
        && selfcheck::browser_handler_invocations() == 0;
    println!(
        "CHECK updater openInBrowserHandlerReleased {} released={handler_released}",
        status(handler_released)
    );

    if accepted_ok && reject_ok && handler_released {
        println!("UPDATER_RUNTIME_PROBE_OK mode=browser");
        0
    } else {
        println!("UPDATER_RUNTIME_PROBE_FAIL mode=browser");
        1
    }
}

fn run_installer_mode(
    mut updater: Updater<'_>,
    installer_path: &str,
    marker_path: &str,
    silent_args: &str,
    expected_marker_args: &str,
) -> i32 {
    let launched = Rc::new(Cell::new(false));
    let callback_done = Rc::new(Cell::new(false));
    let updater_handle = updater.selfcheck_handle();

    {
        let launched = Rc::clone(&launched);
        let callback_done = Rc::clone(&callback_done);
        let installer_path = installer_path.to_owned();
        let silent_args = silent_args.to_owned();
        updater.on_check_failed(move |error| {
            // Updater::exec borrows the facade mutably for the whole loop, so a
            // 'static callback reaches the same object through its raw handle.
            // Updater::exec 在整个循环期间可变借用门面，所以 'static 回调通过
            // 原始句柄访问同一对象。
            let ok = selfcheck::run_installer_and_quit_from_callback(
                updater_handle,
                &installer_path,
                &silent_args,
            );
            launched.set(ok);
            callback_done.set(true);
            if ok {
                println!("CHECK updater runInstallerAndQuit PASS launched=true");
                // runInstallerAndQuit already asked the app to quit.
                // runInstallerAndQuit 已请求应用退出。
            } else {
                println!("CHECK updater runInstallerAndQuit FAIL error={error}");
                // Avoid hanging the probe if the product refused to launch.
                // 产品拒绝启动时避免探针挂死。
                prism_host::quit();
            }
        });
    }

    // Force an offline, synchronous check failure so the callback runs from
    // inside the event loop without any network access.
    // 使用离线且同步失败的检查，让回调在事件循环内执行且不访问网络。
    updater.set_api_base_url("file:///prism-probe");
    if !selfcheck::schedule_updater_check(&mut updater) {
        println!("UPDATER_RUNTIME_PROBE_FAIL mode=installer schedule");
        return 1;
    }

    let code = updater.exec();
    if !callback_done.get() {
        println!("UPDATER_RUNTIME_PROBE_FAIL mode=installer callback_not_run");
        return 1;
    }
    println!(
        "CHECK updater eventLoopExited {} code={code}",
        status(code == 0)
    );

    // macOS hands the installer to /usr/bin/open (cpp/src/Updater.cpp:598-607),
    // which forwards no args and never runs the fake installer directly, so
    // the marker is expected to be absent there.  macOS 把安装包交给
    // /usr/bin/open（cpp/src/Updater.cpp:598-607），不转发参数、也不直接执行
    // 假安装包，标记文件在该平台预期缺席。
    #[cfg(target_os = "macos")]
    let marker_outcome: bool = {
        println!("CHECK updater installerMarker SKIP reason=macos_open_handler_forwards_no_args");
        println!("CHECK updater installerMarkerCleanup SKIP reason=macos_open_handler_forwards_no_args");
        true
    };
    #[cfg(not(target_os = "macos"))]
    let marker_outcome: bool = {
    // The installer runs detached, so its marker may appear slightly later.
    // 安装包以独立进程运行，标记文件可能稍后才出现。
    let marker = Path::new(marker_path);
    let deadline = Instant::now() + MARKER_TIMEOUT;
    let mut content = None;
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(marker) {
            content = Some(text);
            break;
        }
        std::thread::sleep(MARKER_POLL);
    }
    let Some(content) = content else {
        println!("CHECK updater installerMarker FAIL path={marker_path} reason=missing");
        println!("UPDATER_RUNTIME_PROBE_FAIL mode=installer");
        return 1;
    };
    let actual = content.trim().to_owned();
    let marker_ok = actual == expected_marker_args;
    println!(
        "CHECK updater installerMarker {} marker_ok={marker_ok} args={actual}",
        status(marker_ok)
    );
    let removed = std::fs::remove_file(marker).is_ok();
    println!(
        "CHECK updater installerMarkerCleanup {} removed={removed}",
        status(removed)
    );
    marker_ok && removed
    };

    if launched.get() && marker_outcome && code == 0 {
        println!("UPDATER_RUNTIME_PROBE_OK mode=installer");
        0
    } else {
        println!("UPDATER_RUNTIME_PROBE_FAIL mode=installer");
        1
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_default();

    let mut app = create_app();

    // Keep the updater borrow (and the App borrow it owns) inside this block so
    // `drop(app)` afterwards is unambiguously legal.
    // 把更新器借用（及其持有的 App 借用）限制在本块内，保证之后 `drop(app)`
    // 在借用检查上无歧义。
    let code = {
        let updater = enable_updater(&mut app);
        match mode.as_str() {
            "browser" => {
                let expected = args.next().unwrap_or_default();
                if expected.is_empty() {
                    eprintln!("usage: updater_runtime_probe browser <expected-url>");
                    std::process::exit(2);
                }
                run_browser_mode(updater, &expected)
            }
            "installer" => {
                let installer_path = args.next().unwrap_or_default();
                let marker_path = args.next().unwrap_or_default();
                if installer_path.is_empty() || marker_path.is_empty() {
                    eprintln!(
                    "usage: updater_runtime_probe installer <installer-exe> <marker-path> [args...]"
                );
                    std::process::exit(2);
                }
                let extra: Vec<String> = args.collect();
                let expected_args = extra.join(" ");
                // runInstallerAndQuit splits silentArgs on spaces, so quote the
                // marker path to survive a path containing a single space.
                // runInstallerAndQuit 按空格切分 silentArgs，因此给标记路径加引号，
                // 以承受只含单个空格的路径。
                let quoted_marker = format!("\"{marker_path}\"");
                let silent_args = if expected_args.is_empty() {
                    quoted_marker
                } else {
                    format!("{quoted_marker} {expected_args}")
                };
                run_installer_mode(
                    updater,
                    &installer_path,
                    &marker_path,
                    &silent_args,
                    &expected_args,
                )
            }
            _ => {
                eprintln!("usage: updater_runtime_probe <browser|installer> ...");
                std::process::exit(2);
            }
        }
    };

    drop(app);
    std::process::exit(code);
}
