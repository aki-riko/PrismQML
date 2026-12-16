// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-B updater acceptance probe. One process per scenario; the mock HTTP
//! service lives in the integration test process and binds 127.0.0.1 only.
//! R4-B 更新器验收探针。每个场景一个进程；mock HTTP 服务在集成测试进程内，
//! 只绑定 127.0.0.1。
//!
//! Usage: updater_probe <mode> <port>
//! 用法：updater_probe <mode> <port>

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use prism_host::{App, Updater};

const PAYLOAD: &[u8] = b"prismqml-updater-probe-payload-v1\n";

fn create_app() -> App {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!("UPDATER_PROBE_FAIL cannot create {}: {error}", artifact_dir.display());
        std::process::exit(3);
    }
    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy();
    App::new(None, Some(config_text.as_ref()), Some(false))
        .expect("prism::App construction failed")
}

fn check_properties(updater: &Updater, api_base_url: &str) {
    let ok = updater.repository() == "probe/app"
        && updater.current_version() == "1.0.0"
        && updater.require_artifact_digest()
        && updater.api_base_url() == api_base_url;
    println!(
        "CHECK updater properties {} repo={} current={} digest={} api={}",
        if ok { "PASS" } else { "FAIL" },
        updater.repository(),
        updater.current_version(),
        updater.require_artifact_digest(),
        updater.api_base_url()
    );
    if !ok {
        println!("UPDATER_PROBE_FAIL properties");
        std::process::exit(1);
    }
}

fn run_check_mode(mut updater: Updater<'_>, mode: &str) -> i32 {
    let seen = Arc::new(AtomicBool::new(false));
    let failed = Arc::new(AtomicBool::new(false));

    {
        let seen = Arc::clone(&seen);
        let failed = Arc::clone(&failed);
        let expected = mode.to_owned();
        updater.on_update_available(move |version, notes, url, html| {
            println!(
                "CHECK updater updateAvailable PASS version={} notes={} url={} html={}",
                version, notes, url, html
            );
            if expected == "newer" {
                seen.store(true, Ordering::SeqCst);
            } else {
                failed.store(true, Ordering::SeqCst);
            }
            prism_host::quit();
        });
    }
    {
        let seen = Arc::clone(&seen);
        let failed = Arc::clone(&failed);
        let expected = mode.to_owned();
        updater.on_up_to_date(move |current| {
            println!("CHECK updater upToDate PASS current={current}");
            if expected == "up_to_date" {
                seen.store(true, Ordering::SeqCst);
            } else {
                failed.store(true, Ordering::SeqCst);
            }
            prism_host::quit();
        });
    }
    {
        let seen = Arc::clone(&seen);
        let failed = Arc::clone(&failed);
        let expected = mode.to_owned();
        updater.on_check_failed(move |error| {
            println!("CHECK updater checkFailed PASS error={error}");
            if expected == "error" || expected == "bad_json" {
                seen.store(true, Ordering::SeqCst);
            } else {
                failed.store(true, Ordering::SeqCst);
            }
            prism_host::quit();
        });
    }

    updater.check_for_update();
    let _ = updater.exec();
    if seen.load(Ordering::SeqCst) && !failed.load(Ordering::SeqCst) {
        println!("UPDATER_PROBE_OK mode={mode}");
        0
    } else {
        println!("UPDATER_PROBE_FAIL mode={mode} seen=0");
        1
    }
}

fn run_download_mode(mut updater: Updater<'_>, mode: &str) -> i32 {
    let download_url = Arc::new(Mutex::new(None::<String>));
    let check_failed = Arc::new(AtomicBool::new(false));

    {
        let download_url = Arc::clone(&download_url);
        let check_failed = Arc::clone(&check_failed);
        updater.on_update_available(move |version, notes, url, html| {
            println!(
                "CHECK updater updateAvailable PASS version={} notes={} url={} html={}",
                version, notes, url, html
            );
            *download_url.lock().expect("download url mutex") = Some(url.to_owned());
            prism_host::quit();
        });
        updater.on_up_to_date(move |current| {
            println!(
                "CHECK updater upToDate FAIL mode=download current={current}"
            );
            prism_host::quit();
        });
        updater.on_check_failed(move |error| {
            println!("CHECK updater checkFailed FAIL error={error}");
            check_failed.store(true, Ordering::SeqCst);
            prism_host::quit();
        });
    }

    updater.check_for_update();
    let _ = updater.exec();
    if check_failed.load(Ordering::SeqCst) {
        println!("UPDATER_PROBE_FAIL mode={mode} check_failed");
        return 1;
    }
    let url = match download_url.lock().expect("download url mutex").clone() {
        Some(url) => url,
        None => {
            println!("UPDATER_PROBE_FAIL mode={mode} no_download_url");
            return 1;
        }
    };

    let progress_seen = Arc::new(AtomicBool::new(false));
    let succeeded = Arc::new(AtomicBool::new(false));
    let failed = Arc::new(AtomicBool::new(false));

    {
        let progress_seen = Arc::clone(&progress_seen);
        updater.on_download_progress(move |received, total| {
            if received > 0 && !progress_seen.swap(true, Ordering::SeqCst) {
                println!(
                    "CHECK updater downloadProgress PASS received={} total={}",
                    received, total
                );
            }
        });
    }
    {
        let succeeded = Arc::clone(&succeeded);
        let failed = Arc::clone(&failed);
        let expected_ok = mode == "download_ok";
        updater.on_download_finished(move |local_path| {
            let bytes = std::fs::read(local_path).unwrap_or_default();
            let content_ok = bytes == PAYLOAD;
            let removed = std::fs::remove_file(local_path).is_ok();
            println!(
                "CHECK updater downloadFinished PASS bytes={} content={} removed={}",
                bytes.len(),
                content_ok,
                removed
            );
            if expected_ok && content_ok && removed {
                succeeded.store(true, Ordering::SeqCst);
            } else {
                failed.store(true, Ordering::SeqCst);
            }
            prism_host::quit();
        });
    }
    {
        let succeeded = Arc::clone(&succeeded);
        let failed = Arc::clone(&failed);
        let expected_failure = mode == "download_bad_digest";
        updater.on_download_failed(move |error| {
            // Mode-aware verdict: in download_ok an unexpected downloadFailed
            // is a FAIL line, not a PASS line. 按模式判定: download_ok 模式下
            // 意外的 downloadFailed 是 FAIL 行, 不是 PASS 行。
            println!("CHECK updater downloadFailed {} error={error}",
                if expected_failure { "PASS" } else { "FAIL" });
            if expected_failure {
                succeeded.store(true, Ordering::SeqCst);
            } else {
                failed.store(true, Ordering::SeqCst);
            }
            prism_host::quit();
        });
    }

    updater.download_update(&url);
    let _ = updater.exec();
    if succeeded.load(Ordering::SeqCst) && !failed.load(Ordering::SeqCst) {
        println!("UPDATER_PROBE_OK mode={mode}");
        0
    } else {
        println!("UPDATER_PROBE_FAIL mode={mode}");
        1
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let port = args.next().unwrap_or_default();
    if mode.is_empty() || port.is_empty() {
        eprintln!("usage: updater_probe <mode> <port>");
        std::process::exit(2);
    }

    let mut app = create_app();
    let mut updater = match app.enable_auto_update("probe/app", "1.0.0", "Setup") {
        Some(updater) => updater,
        None => {
            println!("UPDATER_PROBE_FAIL no_updater");
            std::process::exit(1);
        }
    };
    let api_base_url = format!("http://127.0.0.1:{port}");
    updater.set_api_base_url(&api_base_url);
    check_properties(&updater, &api_base_url);

    let is_download = mode == "download_ok" || mode == "download_bad_digest";
    let code = if is_download {
        run_download_mode(updater, &mode)
    } else {
        run_check_mode(updater, &mode)
    };
    drop(app);
    std::process::exit(code);
}
