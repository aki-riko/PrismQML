// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-A acceptance: two real processes, one `SingleInstance` each.
//! R4-A 验收：两个真实进程，各自一个 `SingleInstance`。
//!
//! The first process must receive `secondInstanceStarted`, the second must
//! report `is_running() == true`, and both must exit. No process is left
//! behind, even on failure.
//! 首个进程必须收到 `secondInstanceStarted`，第二个进程必须报告
//! `is_running() == true`，且两个进程都必须退出；失败时也不留下进程。

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(60);

fn spawn_reader<R: Read + Send + 'static>(reader: R) -> (Receiver<String>, JoinHandle<Vec<String>>) {
    let (tx, rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let mut lines = Vec::new();
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            let _ = tx.send(line.clone());
            lines.push(line);
        }
        lines
    });
    (rx, handle)
}

fn wait_for_line(rx: &Receiver<String>, expected: &str) -> bool {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(remaining) {
            Ok(line) => {
                if line == expected {
                    return true;
                }
            }
            Err(_) => return false,
        }
    }
    false
}

fn wait_for_exit(child: &mut Child, label: &str) -> std::process::ExitStatus {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("{label} process did not exit within {TIMEOUT:?}");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("{label} process wait failed: {error}"),
        }
    }
}

#[test]
fn second_instance_notifies_first_and_both_exit() {
    let exe = env!("CARGO_BIN_EXE_single_instance");

    let mut first = Command::new(exe)
        .arg("first")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn first instance");
    let (first_rx, first_reader) =
        spawn_reader(first.stdout.take().expect("first stdout"));

    if !wait_for_line(&first_rx, "FIRST_READY") {
        // Diagnostics first: drain whatever the first process printed so the
        // panic shows whether it died before exec (Qt platform failure, etc.)
        // instead of hiding behind "never reported FIRST_READY".
        // 先诊断：排空首个进程已打印的内容，panic 里直接可见它是否死在
        // exec 之前（Qt 平台起不来等），不再只报"从未 FIRST_READY"。
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            if first_rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .is_err()
            {
                break;
            }
        }
        let drained: Vec<String> = first_rx.try_iter().collect();
        let _ = first.kill();
        let _ = first.wait();
        panic!("first instance never reported FIRST_READY, output={drained:?}");
    }

    let mut second = Command::new(exe)
        .arg("second")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn second instance");
    let (second_rx, second_reader) =
        spawn_reader(second.stdout.take().expect("second stdout"));

    let second_status = wait_for_exit(&mut second, "second");
    // The first process quits from the `secondInstanceStarted` callback.
    let first_status = wait_for_exit(&mut first, "first");

    let second_lines = second_reader.join().expect("second reader thread");
    let first_lines = first_reader.join().expect("first reader thread");
    // Drain any lines the readiness check did not consume.
    while second_rx.try_recv().is_ok() {}
    while first_rx.try_recv().is_ok() {}

    assert!(
        second_status.success(),
        "second instance exited with {second_status:?}, output={second_lines:?}"
    );
    assert!(
        second_lines.iter().any(|line| line == "SECOND is_running=1"),
        "second instance did not report is_running=1, output={second_lines:?}"
    );
    assert!(
        first_status.success(),
        "first instance exited with {first_status:?}, output={first_lines:?}"
    );
    assert!(
        first_lines
            .iter()
            .any(|line| line.starts_with("FIRST_EXIT") && line.contains("second=1")),
        "first instance did not observe the second instance, output={first_lines:?}"
    );
}
