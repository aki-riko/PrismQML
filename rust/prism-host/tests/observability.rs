// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Real-crash and observation integration tests. Every scenario runs as a
//! child process (mode passed as argv[1]) so an actual crash can be asserted
//! across restarts: parent spawns, child crashes/exits, parent re-runs the
//! same binary in read mode and inspects the record.
//! 真实崩溃与观测集成测试。每个场景以子进程运行（argv[1] 传模式），使真实
//! 崩溃可以跨重启断言：父进程派生、子进程崩溃/退出、父进程以读取模式重跑
//! 同一二进制并检查记录。

use std::path::PathBuf;

fn artifact_dir(tag: &str) -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    // Repository layout: <repo>/rust/prism-host -> <repo>/.artifacts
    // 仓库布局：<repo>/rust/prism-host -> <repo>/.artifacts
    let repo = PathBuf::from(&manifest)
        .parent()
        .and_then(|p| p.parent())
        .expect("repo root")
        .to_path_buf();
    let dir = repo.join(".artifacts").join("rust").join("stage4").join(tag);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).ok();
    }
    std::fs::create_dir_all(&dir).expect("artifact dir");
    dir
}

/// Resolve the Qt bin directory holding the DLLs the child needs at load
/// time. PRISM_QT_BIN overrides; otherwise derive from QMAKE or
/// QT_HOST_PATH (the same variables build.rs consumes). The Build All
/// Windows job runs inside vcvars with those exported, so probes find Qt
/// there too; a missing directory simply skips the PATH prepend.
/// 解析子进程加载期需要的 Qt DLL 目录。PRISM_QT_BIN 覆盖；否则从 QMAKE 或
/// QT_HOST_PATH 推导（与 build.rs 消费的变量相同）。Build All 的 Windows job
/// 在 vcvars 内运行并导出这些变量，探针在该处同样能找到 Qt；目录缺失时跳过
/// PATH 前置。
fn qt_bin_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("PRISM_QT_BIN") {
        return Some(PathBuf::from(dir));
    }
    for variable in ["QMAKE", "QT_HOST_PATH"] {
        if let Ok(value) = std::env::var(variable) {
            let path = PathBuf::from(&value);
            let bin = if path.file_name().map(|n| n == "qmake.exe").unwrap_or(false) {
                path.parent()?.to_path_buf()
            } else {
                path.join("bin")
            };
            if bin.join("Qt6Core.dll").is_file() || !cfg!(windows) {
                return Some(bin);
            }
        }
    }
    None
}

/// Run the child test binary with one mode argument plus environment
/// additions; returns (exit status, stdout, stderr).
/// 用一个模式参数加环境增量运行子进程测试二进制；返回（退出状态、stdout、
/// stderr）。
fn run_child(mode: &str, extra_env: &[(&str, String)]) -> (std::process::ExitStatus, String, String) {
    let exe = std::env::var("CARGO_BIN_EXE_observability_child").expect("child bin env");
    let mut command = std::process::Command::new(exe);
    command.arg(mode);
    // Prepend the Qt bin dir to PATH so Windows can resolve the child's DLL
    // imports before main() runs.
    // 把 Qt bin 目录前置进 PATH，使 Windows 在 main() 运行前解析子进程的
    // DLL 导入。
    if cfg!(windows) {
        if let Some(bin) = qt_bin_dir() {
            let existing = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = vec![bin];
            paths.extend(std::env::split_paths(&existing));
            command.env("PATH", std::env::join_paths(paths).expect("joined path"));
        }
    }
    for (key, value) in extra_env {
        command.env(key, value);
    }
    let output = command.output().expect("spawn child");
    (
        output.status,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn marker<'a>(stdout: &'a str, prefix: &str) -> Option<&'a str> {
    stdout.lines().find_map(|line| line.strip_prefix(prefix))
}

#[test]
fn panic_record_survives_restart() {
    let dir = artifact_dir("panic");
    let app_local = dir.join("appdata");
    std::fs::create_dir_all(&app_local).unwrap();
    let env = [("PRISM_CRASH_RECORD_DIR",
        dir.join("records").to_string_lossy().into_owned(),
    )];

    // First run: install reporter + hook, then panic; the process must exit
    // non-zero and leave the record behind.
    // 第一次运行：安装上报器 + hook 后 panic；进程须非零退出并留下记录。
    let (status, stdout, stderr) = run_child("panic", &env);
    assert!(
        !status.success(),
        "panic child exited 0\nstdout={stdout}\nstderr={stderr}"
    );
    assert_eq!(marker(&stdout, "PANIC_INSTALLED="), Some("true"), "{stdout}");

    // Second run: read back the record without crashing again.
    // 第二次运行：读回记录，不再崩溃。
    let (_, stdout, stderr) = run_child("read-panic", &env);
    assert_eq!(marker(&stdout, "RECORD="), Some("present"), "{stdout}\n{stderr}");
    assert_eq!(marker(&stdout, "KIND="), Some("RustPanic"), "{stdout}");
    assert_eq!(
        marker(&stdout, "MESSAGE="),
        Some("deliberate panic for stage4"),
        "{stdout}"
    );
    assert_eq!(
        marker(&stdout, "LOCATION_CONTAINS="),
        Some("true"),
        "{stdout}"
    );
    assert_eq!(marker(&stdout, "APP="), Some("PrismStage4Probe"), "{stdout}");
    assert_eq!(marker(&stdout, "HAS_TIMESTAMP="), Some("true"), "{stdout}");
}

#[test]
fn abort_and_overwrite_records() {
    let dir = artifact_dir("signal");
    let app_local = dir.join("appdata");
    std::fs::create_dir_all(&app_local).unwrap();
    let env = [("PRISM_CRASH_RECORD_DIR",
        dir.join("records").to_string_lossy().into_owned(),
    )];

    let (status, stdout, stderr) = run_child("abort", &env);
    assert!(
        !status.success(),
        "abort child exited 0\nstdout={stdout}\nstderr={stderr}"
    );

    // Windows delivers abort through the SEH filter too, so the recorded
    // kind may be Abort or Seh there; POSIX reports Signal. Any of these
    // proves the native handler wrote a record for the aborting process.
    // Windows 上 abort 同样经 SEH 过滤器送达，记录的 kind 可能是 Abort 或
    // Seh；POSIX 报告 Signal。任一都证明原生处理器为崩溃进程写出了记录。
    let (_, after_abort, after_abort_err) = run_child("read-last", &env);
    assert!(
        matches!(
            marker(&after_abort, "KIND="),
            Some("Signal") | Some("Abort") | Some("Seh")
        ),
        "unexpected kind after abort\n{after_abort}\n{after_abort_err}"
    );

    // A second writer replaces the single record file (last-writer-wins);
    // reading it back afterwards must carry the newer content.
    // 第二个写入者替换唯一记录文件（last-writer-wins）；之后读回必须携带
    // 更新的内容。
    let (_, _, stderr) = run_child("clean-overwrite", &env);
    assert!(!stderr.contains("ERROR"), "{stderr}");
    let (_, stdout, _) = run_child("read-last", &env);
    assert_eq!(marker(&stdout, "MESSAGE="), Some("clean-overwrite-marker"), "{stdout}");
    assert_eq!(marker(&stdout, "KIND="), Some("RustPanic"), "{stdout}");
}

#[test]
fn unnamed_application_refuses_install() {
    let dir = artifact_dir("unnamed");
    let app_local = dir.join("appdata");
    std::fs::create_dir_all(&app_local).unwrap();
    let env = [
        ("PRISM_CRASH_RECORD_DIR",
            dir.join("records").to_string_lossy().into_owned(),
        ),
        ("PRISM_OBS_FORCE_PYTHON_NAME", "python".to_owned()),
    ];
    let (_, stdout, stderr) = run_child("install-unnamed", &env);
    assert_eq!(
        marker(&stdout, "INSTALL_REFUSED="),
        Some("yes"),
        "expected refusal for interpreter-style name\n{stdout}\n{stderr}"
    );
}

#[test]
fn qml_warning_forwarding_and_snapshot() {
    let dir = artifact_dir("warnings");
    let app_local = dir.join("appdata");
    std::fs::create_dir_all(&app_local).unwrap();
    let qml_dir = dir.join("qml");
    std::fs::create_dir_all(&qml_dir).unwrap();
    let env = [
        ("PRISM_CRASH_RECORD_DIR",
            dir.join("records").to_string_lossy().into_owned(),
        ),
        ("PRISM_OBS_WARNING_QML_DIR",
            qml_dir.to_string_lossy().into_owned(),
        ),
    ];
    let (_, stdout, stderr) = run_child("warnings", &env);
    assert!(
        stdout.contains("LOAD_RESULT=ok"),
        "probe load failed\n{stdout}\n{stderr}"
    );
    // Every delivered message must carry its tag and the [QtContext] suffix
    // at Warning+; the snapshot and the collected buffer must be populated.
    // 每条送达消息必须带标签且 Warning+ 含 [QtContext] 后缀；快照与收集
    // 缓冲必须有内容。
    // Qt itself may forward other messages first (e.g. its own debug
    // output); the contract is that the deliberate console.warn arrives as a
    // QML-tagged Warning carrying the [QtContext] suffix.
    // Qt 自身可能先转发其他消息（如其自身的调试输出）；契约是故意的
    // console.warn 以 QML 标签的 Warning 送达并携带 [QtContext] 后缀。
    assert!(
        stdout.contains("OBSERVED_TAG=QML HAS_QTCONTEXT=yes"),
        "warning listener saw nothing useful\n{stdout}\n{stderr}"
    );
    assert_eq!(marker(&stdout, "COLLECTED_NONEMPTY="), Some("yes"), "{stdout}");
    assert_eq!(
        marker(&stdout, "SNAPSHOT_HAS_WARNINGS="),
        Some("yes"),
        "{stdout}"
    );
    assert_eq!(marker(&stdout, "SNAPSHOT_HAS_UPTIME="), Some("yes"), "{stdout}");
}

#[test]
fn log_level_env_resolution() {
    // current_log_level mirrors Python's resolve_log_level: names, numbers
    // and invalid values all resolve in-process without any crash.
    // current_log_level 镜像 Python 的 resolve_log_level：级别名、数字与
    // 非法值都在进程内解析，无需崩溃。
    // Only values set by this test are passed; an inherited PRISM_LOG_LEVEL
    // in the developer environment must not leak into other scenarios.
    // 只传本测试设置的值；开发者环境继承的 PRISM_LOG_LEVEL 不得泄漏进其他
    // 场景（各场景的 env 参数只含 PRISM_CRASH_RECORD_DIR 等自有变量）。
    for (value, expected) in [
        ("DEBUG", "Debug"),
        ("2", "Warning"),
        ("garbage", "Info"),
    ] {
        let dir = artifact_dir("log-level");
        let env = [
            ("PRISM_CRASH_RECORD_DIR",
                dir.join("records").to_string_lossy().into_owned(),
            ),
            ("PRISM_LOG_LEVEL", value.to_owned()),
        ];
        let (_, stdout, stderr) = run_child("log-level", &env);
        assert_eq!(
            marker(&stdout, "LEVEL="),
            Some(expected),
            "PRISM_LOG_LEVEL={value:?}\n{stdout}\n{stderr}"
        );
    }
}

// Keep Path imported for future helpers without dead-code warnings on any
// platform branch.
// 保留 Path 引用使未来 helper 不必重 import，且任何平台分支无死代码警告。
#[allow(dead_code)]
type _UnusedPath = std::path::Path;