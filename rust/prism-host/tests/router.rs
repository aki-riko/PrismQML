// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-C acceptance for multi-shard routing: run the router probe in a separate
//! process, prove the fan-out merge, single-shard routes, panic containment and
//! router detachment, then prove both shard files unlock after that process
//! exits (Windows file locks).
//! R4-C 多 shard 路由验收：在独立进程运行路由探针，证明 fan-out 归并、单 shard
//! 路由、panic 隔离与路由解绑，然后证明探针退出后两个 shard 文件的锁已释放
//! （Windows 文件锁）。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(90);

fn wait_for_exit(child: &mut std::process::Child) -> std::process::ExitStatus {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("router probe did not exit within {TIMEOUT:?}");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("router probe wait failed: {error}"),
        }
    }
}

fn remove_and_assert_unlocked(path: &Path) {
    // The probe process has exited; Windows must have released the lock.
    // 探针进程已退出；Windows 必须已释放文件锁。
    let removed = std::fs::remove_file(path);
    assert!(
        removed.is_ok(),
        "router shard still locked after exit: {removed:?} path={}",
        path.display()
    );
    assert!(
        !path.exists(),
        "router shard still exists: {}",
        path.display()
    );
    println!("ROUTER_SHARD_REMOVED_AFTER_EXIT path={}", path.display());
}

#[test]
fn sql_model_router_fanout_and_panic_containment() {
    let exe = env!("CARGO_BIN_EXE_router_probe");
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    std::fs::create_dir_all(&artifact_dir).expect("create artifact dir");
    let shard_a = artifact_dir.join(format!("router-probe-a-{}.db", std::process::id()));
    let shard_b = artifact_dir.join(format!("router-probe-b-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&shard_a);
    let _ = std::fs::remove_file(&shard_b);

    let mut child = Command::new(exe)
        .arg(shard_a.to_string_lossy().as_ref())
        .arg(shard_b.to_string_lossy().as_ref())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn router probe");
    let mut stdout = child.stdout.take().expect("probe stdout");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let status = wait_for_exit(&mut child);
    let output = reader.join().expect("probe reader thread");

    assert!(
        status.success(),
        "router probe exited with {status:?}, output=\n{output}"
    );
    assert!(
        !output.contains("FAIL"),
        "router probe reported a failure, output=\n{output}"
    );
    for expected in [
        "CHECK router db created              PASS  shards=2",
        "CHECK router fanout count            PASS  count=6",
        "CHECK router fanout global order     PASS  rows=6",
        "CHECK router single shard a          PASS  count=3",
        "CHECK router single shard b          PASS  count=3",
        "CHECK router panic contained         PASS  count=0",
        "CHECK router recovery after panic    PASS  count=6",
        "CHECK router clear router            PASS  count=3",
        "ROUTER_PROBE_OK",
    ] {
        assert!(
            output.contains(expected),
            "router probe missing `{expected}`, output=\n{output}"
        );
    }
    // Merged global order: shard A (even ids) and shard B (odd ids) interleave.
    // 归并后的全局顺序：shard A（偶数 id）与 shard B（奇数 id）交错。
    for (index, name) in [
        (0, "row_1"),
        (1, "row_2"),
        (2, "row_3"),
        (3, "row_4"),
        (4, "row_5"),
        (5, "row_6"),
    ] {
        let expected = format!("CHECK router fanout row {index}");
        let detail = format!("index={index} name={name} expected={name}");
        assert!(
            output.contains(expected.as_str()) && output.contains(detail.as_str()),
            "router probe missing merged row {index}/{name}, output=\n{output}"
        );
    }
    println!("{output}");

    remove_and_assert_unlocked(&shard_a);
    remove_and_assert_unlocked(&shard_b);
}
