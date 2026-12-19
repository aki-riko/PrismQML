// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! ConfigManager persistence probe. It runs one phase per process so a real
//! "restart" is simulated: `write` persists values, then `read` (a fresh
//! process) loads them back and removes the temporary config file.
//! ConfigManager 持久化探针。每个进程只跑一个阶段，从而模拟真实重启：
//! `write` 落盘，随后全新的 `read` 进程读回并删除临时配置文件。
//!
//! Usage / 用法:
//!   config_probe write <absolute-config-path>
//!   config_probe read  <absolute-config-path>
//!
//! The parent process must pass an absolute path under `.artifacts/` or the
//! system temp directory. `read` deletes the file after a successful check.
//! 父进程必须传入 `.artifacts/` 或系统临时目录下的绝对路径；`read` 在检查
//! 成功后删除该文件。

use prismqml::{App, ConfigManager};

const THEME_VALUE: &str = "dark";
const LAZY_LOADING_VALUE: bool = false;
const PERSIST_TIMEOUT_MS: i32 = 5000;
const WATCHDOG_SECS: u64 = 45;

fn fail(message: &str) -> ! {
    eprintln!("CONFIG_PROBE_FAIL {message}");
    std::process::exit(1);
}

fn usage() -> ! {
    eprintln!("usage: config_probe <write|read> <absolute-config-path>");
    std::process::exit(2);
}

// Qt may normalize separators when it absolutizes the path; compare separator-
// insensitively instead of requiring byte equality.
// Qt 在转绝对路径时可能规范化分隔符；比较时忽略分隔符差异，不要求逐字节相等。
fn same_path(left: &str, right: &str) -> bool {
    left.replace('\\', "/") == right.replace('\\', "/")
}

// A stuck Qt initialization must not keep the probe alive forever.
// 卡住的 Qt 初始化不能让探针无限存活。
fn arm_watchdog() {
    let _ = std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(WATCHDOG_SECS));
        eprintln!("CONFIG_PROBE_FAIL timeout after {}s", WATCHDOG_SECS);
        std::process::exit(6);
    });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| usage());
    let config_path = args.next().unwrap_or_else(|| usage());
    if args.next().is_some() {
        usage();
    }
    if std::path::Path::new(&config_path).is_relative() {
        fail("config path must be absolute");
    }

    arm_watchdog();

    // The App creates the Qt application and initializes ConfigManager for the
    // same path; the facade below re-attaches without changing the config.
    // App 创建 Qt 应用并以同一路径初始化 ConfigManager；下面的门面只重新挂接。
    let app = match App::new(None, Some(&config_path), Some(true), None) {
        Ok(app) => app,
        Err(error) => fail(&format!("App::new failed: {error}")),
    };
    let config = ConfigManager::initialize(&config_path, true);

    let actual_path = config.config_path();
    // Qt cleans the requested path when it absolutizes it, so accept either the
    // same separator-normalized path or the same file name under a cleaned path.
    // Qt 转绝对路径时会清理请求路径，因此接受分隔符归一化后相同、或清理后文件名相同。
    let expected_name = std::path::Path::new(&config_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let path_ok = same_path(&actual_path, &config_path)
        || (!expected_name.is_empty() && actual_path.ends_with(expected_name));
    println!(
        "CHECK config path                 {}  path={actual_path} persist={}",
        if path_ok { "PASS" } else { "FAIL" },
        config.appearance_persistence_enabled()
    );
    if !path_ok {
        fail("config path differs from the requested path");
    }
    if !config.appearance_persistence_enabled() {
        fail("appearance persistence is disabled");
    }

    if mode == "write" {
        config.set_theme(THEME_VALUE);
        config.set_lazy_loading(LAZY_LOADING_VALUE);
        if !config.wait_for_persistence(PERSIST_TIMEOUT_MS) {
            fail("persistence wait timed out after write");
        }
        let settled = config.theme() == THEME_VALUE
            && config.lazy_loading() == LAZY_LOADING_VALUE
            && !config.persistence_pending();
        println!(
            "CHECK config write settled        {}  theme={} lazy_loading={} pending={}",
            if settled { "PASS" } else { "FAIL" },
            config.theme(),
            config.lazy_loading(),
            config.persistence_pending()
        );
        drop(config);
        drop(app);
        if !settled {
            fail("written values did not settle");
        }
        println!("CONFIG_PROBE_WRITE_OK path={actual_path}");
        return;
    }

    if mode == "read" {
        let theme = config.theme();
        let lazy_loading = config.lazy_loading();
        let theme_ok = theme == THEME_VALUE;
        let lazy_ok = lazy_loading == LAZY_LOADING_VALUE;
        println!(
            "CHECK config read theme           {}  theme={theme} expected={}",
            if theme_ok { "PASS" } else { "FAIL" },
            THEME_VALUE
        );
        println!(
            "CHECK config read lazy_loading    {}  value={lazy_loading} expected={}",
            if lazy_ok { "PASS" } else { "FAIL" },
            LAZY_LOADING_VALUE
        );
        drop(config);
        drop(app);

        // The read phase owns cleanup of the temporary config file.
        // 读阶段负责清理临时配置文件。
        let removed = std::fs::remove_file(&config_path).is_ok();
        println!(
            "CHECK config cleanup              {}  removed={removed}",
            if removed { "PASS" } else { "FAIL" }
        );
        if !(theme_ok && lazy_ok && removed) {
            fail("persisted values did not survive the restart");
        }
        println!("CONFIG_PROBE_READ_OK path={actual_path}");
        return;
    }

    usage();
}
