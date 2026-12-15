// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-B acceptance: runtime coverage for `Updater::openInBrowser` and
//! `Updater::runInstallerAndQuit`.
//! R4-B 验收：`Updater::openInBrowser` 与 `Updater::runInstallerAndQuit` 的
//! 运行时覆盖。
//!
//! The browser case intercepts `QDesktopServices` with a test-only handler, so
//! no real browser opens. The installer case launches the fake installer
//! binary and checks the marker it writes plus the event-loop exit.
//! 浏览器用例用仅测试使用的处理器拦截 `QDesktopServices`，不会打开真实浏览器。
//! 安装包用例启动假安装包，核对它写出的标记文件与事件循环退出。

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(120);
const PROBE_OK: &str = "UPDATER_RUNTIME_PROBE_OK";

fn artifact_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    artifact_root.join("rust").join("prism-host")
}

fn run_probe(args: &[&str]) -> (ExitStatus, Vec<String>) {
    let exe = env!("CARGO_BIN_EXE_updater_runtime_probe");
    let mut child: Child = Command::new(exe)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn updater runtime probe");
    let mut stdout = child.stdout.take().expect("probe stdout");
    let reader = std::thread::spawn(move || {
        let mut lines = Vec::new();
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    buffer.extend_from_slice(&chunk[..read]);
                    while let Some(index) = buffer.iter().position(|byte| *byte == b'\n') {
                        let line = buffer.drain(..=index).collect::<Vec<_>>();
                        lines.push(
                            String::from_utf8_lossy(&line)
                                .trim_end_matches(['\r', '\n'])
                                .to_owned(),
                        );
                    }
                }
                Err(_) => break,
            }
        }
        if !buffer.is_empty() {
            lines.push(String::from_utf8_lossy(&buffer).trim().to_owned());
        }
        lines
    });
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("updater runtime probe did not exit within {TIMEOUT:?}");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("updater runtime probe wait failed: {error}"),
        }
    };
    let lines = reader.join().expect("probe reader thread");
    (status, lines)
}

fn assert_line(lines: &[String], prefix: &str) {
    assert!(
        lines.iter().any(|line| line.starts_with(prefix)),
        "missing `{prefix}`, output={lines:?}"
    );
}

#[test]
fn open_in_browser_is_intercepted_without_a_browser() {
    let expected = "https://example.invalid/probe";
    let (status, lines) = run_probe(&["browser", expected]);
    assert!(
        status.success(),
        "browser probe exited with {status:?}, output={lines:?}"
    );
    assert_line(&lines, "CHECK updater openInBrowser PASS accepted=true");
    assert_line(&lines, "CHECK updater openInBrowserRejectsInsecure PASS");
    assert_line(
        &lines,
        "CHECK updater openInBrowserHandlerReleased PASS released=true",
    );
    assert_line(&lines, &format!("{PROBE_OK} mode=browser"));
    assert!(
        lines
            .iter()
            .any(|line| line.contains(&format!("url={expected}"))),
        "captured URL mismatch, output={lines:?}"
    );
    println!("[browser] {}", lines.join(" | "));
}

#[test]
fn run_installer_writes_marker_and_exits_the_loop() {
    let fake_installer = env!("CARGO_BIN_EXE_fake_installer");
    let marker = artifact_dir().join("updater-installer-probe.marker");
    // Leave no stale marker from an earlier run.
    let _ = std::fs::remove_file(&marker);
    if let Some(parent) = marker.parent() {
        std::fs::create_dir_all(parent).expect("create artifact dir");
    }
    let marker_text = marker.to_string_lossy().to_string();

    let (status, lines) = run_probe(&["installer", fake_installer, &marker_text, "arg1", "arg2"]);
    assert!(
        status.success(),
        "installer probe exited with {status:?}, output={lines:?}"
    );
    assert_line(
        &lines,
        "CHECK updater runInstallerAndQuit PASS launched=true",
    );
    assert_line(&lines, "CHECK updater eventLoopExited PASS");
    // macOS hands the installer to /usr/bin/open, which forwards no args and
    // never runs the fake installer, so the marker checks are SKIP there.
    // macOS 把安装包交给 /usr/bin/open，不转发参数也不执行假安装包，
    // 标记检查在该平台为 SKIP。
    if cfg!(target_os = "macos") {
        assert_line(
            &lines,
            "CHECK updater installerMarker SKIP reason=macos_open_handler_forwards_no_args",
        );
        assert_line(
            &lines,
            "CHECK updater installerMarkerCleanup SKIP reason=macos_open_handler_forwards_no_args",
        );
    } else {
        assert_line(&lines, "CHECK updater installerMarker PASS marker_ok=true");
        assert_line(
            &lines,
            "CHECK updater installerMarkerCleanup PASS removed=true",
        );
        // "args=" only appears on the non-macOS installerMarker line.
        // args= 只出现在非 macOS 的 installerMarker 行上。
        assert!(
            lines.iter().any(|line| line.contains("args=arg1 arg2")),
            "marker arguments mismatch, output={lines:?}"
        );
    }
    assert_line(&lines, &format!("{PROBE_OK} mode=installer"));
    // The probe removes the marker; the test also cleans any residue.
    assert!(
        !marker.exists(),
        "marker was not cleaned: {}",
        marker.display()
    );
    let _ = std::fs::remove_file(&marker);
    println!("[installer] {}", lines.join(" | "));
}
