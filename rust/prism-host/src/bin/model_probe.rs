// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-C SqlListModel acceptance probe: 1000 rows, first/middle/last rows,
//! page size 50 across pages, OFFSET and keyset paths, refresh. The database
//! is created with QtSql and is deleted by the caller after this process exits.
//! R4-C SqlListModel 验收探针：1000 行、首/中/末行、页大小 50 的跨页读取、
//! OFFSET 与 keyset 两条路径、refresh。数据库由 QtSql 创建，调用方在本进程
//! 退出后删除它。
//!
//! Usage: model_probe <db-path>

use std::path::PathBuf;

use prismqml::{App, SqlListModel, StoreValue};

fn create_app() -> App {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!("MODEL_PROBE_FAIL cannot create {}: {error}", artifact_dir.display());
        std::process::exit(3);
    }
    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy();
    App::new(None, Some(config_text.as_ref()), Some(false), None)
        .expect("prism::App construction failed")
}

fn row_name(model: &mut SqlListModel, index: i32) -> Option<String> {
    model.get_row(index).and_then(|row| {
        match row.get("name") {
            Some(StoreValue::String(name)) => Some(name.clone()),
            _ => None,
        }
    })
}

fn check_row(model: &mut SqlListModel, index: i32, expected: &str) {
    let actual = row_name(model, index);
    let ok = actual.as_deref() == Some(expected);
    println!(
        "CHECK model sql row {:<4} {}  index={} name={} expected={}",
        index,
        if ok { "PASS" } else { "FAIL" },
        index,
        actual.as_deref().unwrap_or("<missing>"),
        expected
    );
    if !ok {
        println!("MODEL_PROBE_FAIL row index={index}");
        std::process::exit(1);
    }
}

fn row_int(model: &mut SqlListModel, index: i32, column: &str) -> Option<i32> {
    model.get_row(index).and_then(|row| match row.get(column) {
        Some(StoreValue::I32(value)) => Some(*value),
        _ => None,
    })
}

fn main() {
    let db_path = match std::env::args().nth(1) {
        Some(path) => path,
        None => {
            eprintln!("usage: model_probe <db-path>");
            std::process::exit(2);
        }
    };

    // QSqlDatabase needs a QCoreApplication, so create the App first.
    // QSqlDatabase 需要 QCoreApplication，因此先创建 App。
    let app = create_app();
    if !prismqml::selfcheck::create_model_probe_database(&db_path) {
        println!("MODEL_PROBE_FAIL database creation");
        std::process::exit(1);
    }
    println!("CHECK model db created PASS  rows=1000");

    let mut model = SqlListModel::new().expect("prism::SqlListModel construction failed");
    if !model.open_database(&db_path) {
        println!("MODEL_PROBE_FAIL open_database");
        std::process::exit(1);
    }

    // OFFSET path: arbitrary rows are read directly.
    // OFFSET 路径：任意行可直接读取。
    model.set_page_size(50);
    model.set_query(
        "SELECT id, name, value, big FROM probe_rows ORDER BY id",
        "SELECT COUNT(*) FROM probe_rows",
        &[],
    );
    println!(
        "CHECK model offset count        {}  count={}",
        if model.count() == 1000 { "PASS" } else { "FAIL" },
        model.count()
    );
    if model.count() != 1000 {
        println!("MODEL_PROBE_FAIL offset count");
        std::process::exit(1);
    }
    check_row(&mut model, 0, "row_0000");
    check_row(&mut model, 49, "row_0049");
    check_row(&mut model, 50, "row_0050");
    check_row(&mut model, 500, "row_0500");
    check_row(&mut model, 999, "row_0999");
    println!("CHECK model offset cross-page PASS");

    // Qt's SQLite driver returns every INTEGER column as qlonglong; the facade
    // must map in-range values back to I32 (they used to read as Null).
    // Qt 的 SQLite 驱动把每个 INTEGER 列都作为 qlonglong 返回；门面必须把范围内
    // 的值映射回 I32（以前会读成 Null）。
    let integer_value = row_int(&mut model, 7, "value");
    let integer_id = row_int(&mut model, 7, "id");
    let integer_ok = integer_value == Some(7) && integer_id == Some(7);
    println!(
        "CHECK model integer column       {}  value={:?} id={:?}",
        if integer_ok { "PASS" } else { "FAIL" },
        integer_value,
        integer_id
    );
    if !integer_ok {
        println!("MODEL_PROBE_FAIL integer column");
        std::process::exit(1);
    }

    // Values outside i32 must read back as I64 instead of Null.
    // 超出 i32 的值必须读回为 I64，而不是 Null。
    let big = model.get_row(0).and_then(|row| row.get("big").cloned());
    let big_ok = big == Some(StoreValue::I64(4_294_967_296));
    println!(
        "CHECK model i64 column           {}  big={:?}",
        if big_ok { "PASS" } else { "FAIL" },
        big
    );
    if !big_ok {
        println!("MODEL_PROBE_FAIL i64 column");
        std::process::exit(1);
    }

    // Keyset path: page 0 is loaded first, then each next page uses the
    // previous page's end cursor.
    // keyset 路径：先加载第 0 页，后续每页使用上一页的末行游标。
    model.set_cursor_columns(&["id"]);
    model.set_query(
        "SELECT id, name, value, big FROM probe_rows ORDER BY id",
        "SELECT COUNT(*) FROM probe_rows",
        &[],
    );
    println!(
        "CHECK model keyset count        {}  count={}",
        if model.count() == 1000 { "PASS" } else { "FAIL" },
        model.count()
    );
    if model.count() != 1000 {
        println!("MODEL_PROBE_FAIL keyset count");
        std::process::exit(1);
    }
    // Sequential cross-page read: every page start must match its row.
    // 顺序跨页读取：每个页首行都必须匹配。
    let mut keyset_ok = true;
    for page in 0..20 {
        let index = page * 50;
        let expected = format!("row_{index:04}");
        if row_name(&mut model, index).as_deref() != Some(expected.as_str()) {
            keyset_ok = false;
            println!(
                "CHECK model keyset page {:<2} FAIL  index={} expected={}",
                page, index, expected
            );
            break;
        }
    }
    println!(
        "CHECK model keyset cross-page  {}  pages=20",
        if keyset_ok { "PASS" } else { "FAIL" }
    );
    if !keyset_ok {
        println!("MODEL_PROBE_FAIL keyset cross-page");
        std::process::exit(1);
    }
    check_row(&mut model, 500, "row_0500");
    check_row(&mut model, 999, "row_0999");

    // refresh re-computes the count and drops the page cache.
    // refresh 重新计算总数并清空分页缓存。
    model.refresh();
    let refreshed = model.count() == 1000
        && row_name(&mut model, 0).as_deref() == Some("row_0000");
    println!(
        "CHECK model refresh            {}  count={}",
        if refreshed { "PASS" } else { "FAIL" },
        model.count()
    );
    if !refreshed {
        println!("MODEL_PROBE_FAIL refresh");
        std::process::exit(1);
    }

    drop(model);
    drop(app);
    println!("MODEL_PROBE_OK path={db_path}");
}
