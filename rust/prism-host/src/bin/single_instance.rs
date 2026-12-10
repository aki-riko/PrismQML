// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-A two-process acceptance program for the `SingleInstance` binding.
//! R4-A 的 `SingleInstance` 绑定双进程验收程序。
//!
//! `first` starts a QApplication event loop and stays alive until a second
//! process connects; `second` reports `is_running()` and exits immediately.
//! The integration test drives both processes and requires both to exit.
//! `first` 启动 QApplication 事件循环并保持存活，直到第二个进程连入；
//! `second` 报告 `is_running()` 后立即退出。集成测试驱动两个进程并要求都退出。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use prism_host::{App, SingleInstance};

const APP_ID: &str = "prism.r4a.single-instance-probe";

static SECOND_SEEN: AtomicUsize = AtomicUsize::new(0);

fn create_app() -> App {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // PRISM_ARTIFACT_ROOT overrides the repository artifact root (AGENTS.md 1.3).
    // PRISM_ARTIFACT_ROOT 覆盖仓库产物根目录（见 AGENTS.md 1.3）。
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!("SINGLE_FAIL cannot create {}: {error}", artifact_dir.display());
        std::process::exit(3);
    }
    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy();
    App::new(None, Some(config_text.as_ref()), Some(false))
        .expect("prism::App construction failed")
}

fn run_first() -> i32 {
    let mut app = create_app();
    let single = match SingleInstance::new(APP_ID, || {
        SECOND_SEEN.fetch_add(1, Ordering::SeqCst);
        prism_host::qobject::prism_single_instance_quit();
    }) {
        Ok(single) => single,
        Err(error) => {
            eprintln!("FIRST_FAIL {error}");
            return 6;
        }
    };
    if single.is_running() {
        eprintln!("FIRST_FAIL unexpected second-instance state");
        return 7;
    }

    // Printed before exec() so the harness knows the server is listening;
    // a connection that arrives before the loop starts is still queued.
    // 在 exec() 前打印，便于验收脚本确认服务已监听；循环启动前到达的连接仍会排队。
    println!("FIRST_READY");
    let code = app.exec();
    let seen = SECOND_SEEN.load(Ordering::SeqCst);
    println!("FIRST_EXIT code={code} second={seen}");

    // Detach shared memory and close the server before App teardown.
    // 在 App 拆解前分离共享内存并关闭 server。
    drop(single);
    if code == 0 && seen == 1 {
        0
    } else {
        8
    }
}

fn run_second() -> i32 {
    let app = create_app();
    let single = match SingleInstance::new(APP_ID, || {}) {
        Ok(single) => single,
        Err(error) => {
            eprintln!("SECOND_FAIL {error}");
            return 6;
        }
    };
    let running = single.is_running();
    println!("SECOND is_running={}", i32::from(running));
    drop(single);
    drop(app);
    if running {
        0
    } else {
        9
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let code = match mode.as_str() {
        "first" => run_first(),
        "second" => run_second(),
        _ => {
            eprintln!("usage: single_instance first|second");
            2
        }
    };
    std::process::exit(code);
}
