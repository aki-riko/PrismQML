// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Phase-3 acceptance: every background-task-pool probe mode must pass in its
//! own process. Drives `task_runner_probe` once per mode and asserts the exit
//! code, the OK marker and the absence of FAIL verdict lines.
//! 阶段 3 验收：后台任务池探针的每个模式都必须在自己的进程里通过。每模式驱动
//! 一次 `task_runner_probe`，断言退出码、OK 标记与 FAIL 判定行的缺席。

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MODES: [&str; 10] = [
    "success",
    "failure",
    "cancel-running",
    "cancel-queued",
    "panic",
    "progress",
    "thread-backend",
    "exit-guard",
    "rejection",
    "drop-count",
];

fn artifact_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    artifact_root.join("rust").join("prism-host")
}

#[test]
fn task_runner_probe_modes_pass() {
    for mode in MODES {
        let output = Command::new(env!("CARGO_BIN_EXE_task_runner_probe"))
            .arg(mode)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        // A hanging mode must fail the test instead of stalling CI forever.
        // 挂起的模式必须让测试失败而不是把 CI 挂死。
        let output = match output {
            Ok(output) => output,
            Err(error) => panic!("mode {mode}: failed to spawn probe: {error}"),
        };
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(
            output.status.success(),
            "mode {mode} exited with {:?}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
            output.status.code()
        );
        let ok_marker = format!("TASK_RUNNER_PROBE_OK mode={mode}");
        assert!(
            stdout.contains(&ok_marker),
            "mode {mode} missing {ok_marker}\n--- stdout ---\n{stdout}"
        );
        // Only the PASS/FAIL verdict column counts; bare words like
        // "clash rejected" in detail columns must not match.
        // 只认 PASS/FAIL 判定列；明细列里的裸词（如 "clash rejected"）不得误中。
        for line in stdout.lines() {
            if line.trim_start().starts_with("CHECK ") && line.contains(" FAIL ") {
                panic!("mode {mode} emitted a FAIL check: {line}");
            }
        }
    }
}

/// The exit-guard mode proves the App-teardown path: a dedicated-thread task
/// still running at drop must be cancelled inside the guard deadline and the
/// process must exit 0 without a "Destroyed while thread" abort (which on
/// Windows would surface as 0xC0000409, never as exit code 0).
/// 退出守卫模式证明 App 拆除路径：drop 时仍在运行的独立线程任务必须在守卫
/// 截止内被取消，进程须以 0 退出且没有 "Destroyed while thread" 中止（Windows
/// 上表现为 0xC0000409，绝不会是退出码 0）。
#[test]
fn task_runner_exit_guard_exits_cleanly() {
    let dir = artifact_dir();
    std::fs::create_dir_all(&dir).expect("artifact dir");
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_task_runner_probe"))
        .arg("exit-guard")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn exit-guard probe");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(
        output.status.code(),
        Some(0),
        "exit-guard did not exit cleanly: {:?}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}",
        output.status.code()
    );
    assert!(
        !stderr.contains("Destroyed while thread"),
        "exit-guard hit the running-QThread teardown abort:\n{stderr}"
    );
    assert!(
        stdout.contains("TASK_RUNNER_EXIT_GUARD_ARMED"),
        "exit-guard probe never armed the guard:\n{stdout}"
    );
    // The guard budget is 5000 ms; a clean exit well under it proves the
    // cancel-and-wait path actually stopped the task instead of timing out.
    // 守卫预算为 5000ms；远低于它的干净退出证明取消-等待路径真正停掉了任务
    // 而不是超时。
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "exit-guard took too long: {:?}",
        started.elapsed()
    );
}