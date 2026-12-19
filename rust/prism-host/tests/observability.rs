// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Real-crash and observation integration tests. Crash scenarios run as a
//! child process (mode passed as argv[1]); the parent asserts minidump or
//! envelope files appear under the sentry database directory after the
//! child exits. The pinned runtime is built beforehand with
//! scripts/build_crash_runtime.py and located through
//! PRISM_CRASH_RUNTIME_DIR (CI exports it; locally the default build output
//! under .artifacts/cpp/sentry-native/runtime is used).
//! 真实崩溃与观测集成测试。崩溃场景以子进程运行（argv[1] 传模式）；父进程
//! 断言子进程退出后 sentry 数据库目录下出现 minidump 或 envelope 文件。固定
//! 版本运行时预先经 scripts/build_crash_runtime.py 构建，并经
//! PRISM_CRASH_RUNTIME_DIR 定位（CI 导出该变量；本地默认使用
//! .artifacts/cpp/sentry-native/runtime 下的构建输出）。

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

/// Locate the staged pinned sentry runtime. PRISM_CRASH_RUNTIME_DIR wins
/// (CI builds it with scripts/build_crash_runtime.py and exports the
/// variable); otherwise fall back to the local build output. Returns None
/// when neither exists so crash scenarios can skip with a clear message.
/// 定位暂存的固定版本 sentry 运行时。PRISM_CRASH_RUNTIME_DIR 优先（CI 经
/// scripts/build_crash_runtime.py 构建并导出该变量）；否则回退到本地构建
/// 输出。两者皆无时返回 None，崩溃场景可带清晰信息跳过。
fn sentry_runtime_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("PRISM_CRASH_RUNTIME_DIR") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return Some(path);
        }
    }
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    let repo = PathBuf::from(&manifest)
        .parent()
        .and_then(|p| p.parent())
        .expect("repo root")
        .to_path_buf();
    let local = repo.join(".artifacts").join("cpp").join("sentry-native")
        .join("runtime");
    local.is_dir().then(|| local)
}

/// Count files under `directory` recursively (one level of subdirectories,
/// enough for the cache layout).
/// 递归统计 `directory` 下文件数（一层子目录即可覆盖缓存布局）。
fn count_files(directory: &std::path::Path) -> usize {
    let mut total = 0usize;
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total += count_files(&path);
            } else {
                total += 1;
            }
        }
    }
    total
}
fn marker<'a>(stdout: &'a str, prefix: &str) -> Option<&'a str> {
    stdout.lines().find_map(|line| line.strip_prefix(prefix))
}

#[test]
fn panic_record_survives_restart() {
    let Some(runtime) = sentry_runtime_dir() else {
        eprintln!("skip: no pinned sentry runtime; run scripts/build_crash_runtime.py");
        return;
    };
    let dir = artifact_dir("panic");
    let app_local = dir.join("appdata");
    std::fs::create_dir_all(&app_local).unwrap();
    let env = [
        ("PRISM_CRASH_RUNTIME_DIR", runtime.to_string_lossy().into_owned()),
    ];

    // First run: install reporter + hook, then panic. The installed hook
    // aborts, so Crashpad writes a minidump into the application database
    // directory; the process must exit non-zero.
    // 第一次运行：安装上报器 + hook 后 panic。已安装的 hook 会 abort，故
    // Crashpad 把 minidump 写进应用数据库目录；进程须非零退出。
    let (status, stdout, stderr) = run_child("panic", &env);
    assert!(
        !status.success(),
        "panic child exited 0\nstdout={stdout}\nstderr={stderr}"
    );
    assert_eq!(marker(&stdout, "PANIC_INSTALLED="), Some("true"), "{stdout}");
    let database_dir = marker(&stdout, "DATABASE_DIR=").unwrap_or("");
    assert!(!database_dir.is_empty(), "no database dir reported\n{stdout}");

    // The dump directory must now hold at least one file (minidump or a
    // pending envelope). Sentry may hand the dump over asynchronously, so
    // poll briefly before failing.
    // 转储目录此时必须至少有一个文件（minidump 或待处理 envelope）。sentry
    // 可能异步交接转储，故短暂轮询后再判失败。
    let database = std::path::Path::new(database_dir);
    let mut total = 0usize;
    for _ in 0..20 {
        total = count_files(database);
        if total > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    assert!(total > 0, "database dir empty after panic: {database_dir:?}");
}
#[test]
fn abort_fault_writes_dump_and_hook_chains_without_runtime() {
    let Some(runtime) = sentry_runtime_dir() else {
        eprintln!("skip: no pinned sentry runtime; run scripts/build_crash_runtime.py");
        return;
    };
    let dir = artifact_dir("signal");
    let app_local = dir.join("appdata");
    std::fs::create_dir_all(&app_local).unwrap();
    let env = [
        ("PRISM_CRASH_RUNTIME_DIR", runtime.to_string_lossy().into_owned()),
    ];

    // POSIX keeps the real SIGABRT path; Windows delivers abort() through
    // __fastfail which bypasses user-mode handlers, so the Windows branch
    // triggers a deliberate null-pointer fault instead (see the child).
    // POSIX 保留真实 SIGABRT 路径；Windows 上 abort() 经 __fastfail 送达、
    // 绕过用户态处理器，故 Windows 分支改触发故意的空指针故障（见子进程）。
    let (status, stdout, stderr) = run_child("abort", &env);
    assert!(
        !status.success(),
        "fault child exited 0\nstdout={stdout}\nstderr={stderr}"
    );
    let database_dir = marker(&stdout, "DATABASE_DIR=").unwrap_or("");
    assert!(!database_dir.is_empty(), "no database dir reported\n{stdout}");
    let database = std::path::Path::new(database_dir);
    let mut total = 0usize;
    for _ in 0..20 {
        total = count_files(database);
        if total > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    assert!(total > 0, "database dir empty after fault: {database_dir:?}");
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