// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-C acceptance: run the SqlListModel probe in a separate process and prove
//! the database file is deletable after that process exits (Windows locks).
//! R4-C 验收：在独立进程运行 SqlListModel 探针，并证明进程退出后数据库文件
//! 可删除（Windows 文件锁）。

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(90);

fn wait_for_exit(
    child: &mut std::process::Child,
) -> std::process::ExitStatus {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("model probe did not exit within {TIMEOUT:?}");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("model probe wait failed: {error}"),
        }
    }
}

#[test]
fn sql_model_probe_rows_pages_and_database_unlock() {
    let exe = env!("CARGO_BIN_EXE_model_probe");
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    std::fs::create_dir_all(&artifact_dir).expect("create artifact dir");
    let db_path = artifact_dir.join(format!(
        "model-probe-test-{}.db",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&db_path);

    let mut child = Command::new(exe)
        .arg(db_path.to_string_lossy().as_ref())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn model probe");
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
        "model probe exited with {status:?}, output=\n{output}"
    );
    for expected in [
        "CHECK model db created PASS",
        "CHECK model offset count        PASS",
        "CHECK model offset cross-page PASS",
        "CHECK model integer column       PASS",
        "CHECK model i64 column           PASS  big=Some(I64(4294967296))",
        "CHECK model keyset count        PASS",
        "CHECK model keyset cross-page  PASS",
        "CHECK model sql row 0    PASS",
        "CHECK model sql row 500  PASS",
        "CHECK model sql row 999  PASS",
        "CHECK model refresh            PASS",
        "MODEL_PROBE_OK",
    ] {
        assert!(
            output.contains(expected),
            "model probe missing `{expected}`, output=\n{output}"
        );
    }
    println!("{output}");

    // The process has exited; Windows must have released the SQLite file lock.
    // 进程已退出；Windows 必须已释放 SQLite 文件锁。
    let removed = std::fs::remove_file(&db_path);
    assert!(
        removed.is_ok(),
        "database file still locked after exit: {removed:?} path={}",
        db_path.display()
    );
    assert!(!db_path.exists(), "database file still exists after removal");
    println!("MODEL_DB_REMOVED_AFTER_EXIT path={}", db_path.display());
}
