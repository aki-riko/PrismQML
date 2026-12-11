// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! ConfigManager persistence acceptance: the `write` phase persists values in
//! one process, the `read` phase loads them in a fresh process and removes the
//! temporary config file.
//! ConfigManager 持久化验收：`write` 阶段在一个进程落盘，`read` 阶段在全新进程
//! 读回并删除临时配置文件。

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(60);

fn run_phase(exe: &str, mode: &str, config_path: &str) -> (std::process::ExitStatus, String) {
    let mut child = Command::new(exe)
        .arg(mode)
        .arg(config_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn config probe");
    let mut stdout = child.stdout.take().expect("probe stdout");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("config probe {mode} did not exit within {TIMEOUT:?}");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("config probe {mode} wait failed: {error}"),
        }
    };
    let output = reader.join().expect("probe reader thread");
    (status, output)
}

#[test]
fn config_manager_persists_across_processes() {
    let exe = env!("CARGO_BIN_EXE_config_probe");
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    std::fs::create_dir_all(&artifact_dir).expect("create artifact dir");
    let config_path = artifact_dir.join(format!("config-probe-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&config_path);
    let config_text = config_path.to_string_lossy().into_owned();

    let (write_status, write_output) = run_phase(exe, "write", &config_text);
    assert!(
        write_status.success(),
        "config write phase exited with {write_status:?}, output=\n{write_output}"
    );
    assert!(
        write_output.contains("CONFIG_PROBE_WRITE_OK"),
        "config write phase missing OK line, output=\n{write_output}"
    );

    let (read_status, read_output) = run_phase(exe, "read", &config_text);
    assert!(
        read_status.success(),
        "config read phase exited with {read_status:?}, output=\n{read_output}"
    );
    for expected in [
        "CHECK config read theme",
        "CHECK config read lazy_loading",
        "CONFIG_PROBE_READ_OK",
    ] {
        assert!(
            read_output.contains(expected),
            "config read phase missing `{expected}`, output=\n{read_output}"
        );
    }
    assert!(
        !read_output.contains("FAIL"),
        "config read phase reported a failure, output=\n{read_output}"
    );
    assert!(
        !config_path.exists(),
        "config read phase did not remove {}",
        config_path.display()
    );
    println!("{write_output}{read_output}");
}
