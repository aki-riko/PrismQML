// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-C multi-shard router acceptance probe: two shard SQLite files with
//! interleaved ids, a Rust `DbRouter` that fans out to both, and checks for
//! the merged count/rows, single-shard routes, a contained panicking router,
//! recovery and router detachment. The caller deletes the databases after
//! this process exits.
//! R4-C 多 shard 路由验收探针：两个 id 交错的 shard SQLite 文件、一个 fan-out
//! 到两者的 Rust `DbRouter`，验证归并后的总数/行、单 shard 路由、被隔离的
//! panic 路由、恢复以及路由解绑。调用方在本进程退出后删除数据库。
//!
//! Usage: router_probe <shard-a-db> <shard-b-db>

use std::path::PathBuf;

use prism_host::{App, DbRouter, SqlListModel, StoreValue};

// Routes by the single bind parameter: 0 = both shards, 1 = shard A,
// 2 = shard B, anything else = no shard.
// 按唯一的绑定参数路由：0 = 两个 shard，1 = shard A，2 = shard B，其他 = 空。
struct ShardRouter {
    shard_a: String,
    shard_b: String,
}

impl DbRouter for ShardRouter {
    fn route(&self, params: &[StoreValue]) -> Vec<String> {
        match params.first() {
            Some(StoreValue::I32(0)) => {
                vec![self.shard_a.clone(), self.shard_b.clone()]
            }
            Some(StoreValue::I32(1)) => vec![self.shard_a.clone()],
            Some(StoreValue::I32(2)) => vec![self.shard_b.clone()],
            _ => Vec::new(),
        }
    }
}

// Always panics; must be caught at the FFI boundary, never unwind into C++.
// 恒定 panic；必须在 FFI 边界被捕获，绝不能展开到 C++。
struct PanickingRouter;

impl DbRouter for PanickingRouter {
    fn route(&self, _params: &[StoreValue]) -> Vec<String> {
        panic!("router exploded on purpose");
    }
}

fn create_app() -> App {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!(
            "ROUTER_PROBE_FAIL cannot create {}: {error}",
            artifact_dir.display()
        );
        std::process::exit(3);
    }
    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy();
    App::new(None, Some(config_text.as_ref()), Some(false)).expect("prism::App construction failed")
}

fn check(name: &str, ok: bool, detail: &str) {
    println!(
        "CHECK {:<30} {}  {}",
        name,
        if ok { "PASS" } else { "FAIL" },
        detail
    );
    if !ok {
        println!("ROUTER_PROBE_FAIL {name}");
        std::process::exit(1);
    }
}

fn row_name(model: &mut SqlListModel, index: i32) -> Option<String> {
    model.get_row(index).and_then(|row| match row.get("name") {
        Some(StoreValue::String(name)) => Some(name.clone()),
        _ => None,
    })
}

fn check_row(model: &mut SqlListModel, index: i32, expected: &str) {
    let actual = row_name(model, index);
    check(
        &format!("router fanout row {index}"),
        actual.as_deref() == Some(expected),
        &format!(
            "index={} name={} expected={}",
            index,
            actual.as_deref().unwrap_or("<missing>"),
            expected
        ),
    );
}

// The single bind parameter also appears in SQL as `? >= 0`: C++ binds the
// same params to the SELECT and COUNT queries, so placeholder and value counts
// must match. It never filters rows; only `DbRouter::route` decides shards.
// 唯一的绑定参数也出现在 SQL 的 `? >= 0` 中：C++ 会把同一组参数绑定到 SELECT
// 与 COUNT 查询，占位符与值个数必须一致。它不过滤任何行，只有
// `DbRouter::route` 决定 shard 集合。
const SELECT_SQL: &str = "SELECT id, name FROM router_rows WHERE ? >= 0 ORDER BY id";
const COUNT_SQL: &str = "SELECT COUNT(*) FROM router_rows WHERE ? >= 0";

fn count_with_params(model: &mut SqlListModel, param: i32) -> i32 {
    let params = vec![StoreValue::I32(param)];
    model.set_query(SELECT_SQL, COUNT_SQL, &params);
    model.count()
}

fn main() {
    let shard_a = match std::env::args().nth(1) {
        Some(path) => path,
        None => {
            eprintln!("usage: router_probe <shard-a-db> <shard-b-db>");
            std::process::exit(2);
        }
    };
    let shard_b = match std::env::args().nth(2) {
        Some(path) => path,
        None => {
            eprintln!("usage: router_probe <shard-a-db> <shard-b-db>");
            std::process::exit(2);
        }
    };

    // QSqlDatabase needs a QCoreApplication, so create the App first.
    // QSqlDatabase 需要 QCoreApplication，因此先创建 App。
    let app = create_app();

    // Shard A holds even ids (2, 4, 6), shard B odd ids (1, 3, 5).
    // shard A 存偶数 id（2、4、6），shard B 存奇数 id（1、3、5）。
    let created = prism_host::selfcheck::create_router_shard_database(&shard_a, 2, 2, 3)
        && prism_host::selfcheck::create_router_shard_database(&shard_b, 1, 2, 3);
    if !created {
        println!("ROUTER_PROBE_FAIL database creation");
        std::process::exit(1);
    }
    check("router db created", true, "shards=2");

    let mut model = SqlListModel::new().expect("prism::SqlListModel construction failed");
    model.set_page_size(2);
    model.set_router(ShardRouter {
        shard_a: shard_a.clone(),
        shard_b: shard_b.clone(),
    });

    // Fan-out to both shards: global ORDER BY id must interleave them.
    // fan-out 到两个 shard：全局 ORDER BY id 必须把它们交错归并。
    let merged = count_with_params(&mut model, 0);
    check(
        "router fanout count",
        merged == 6,
        &format!("count={merged}"),
    );
    for (index, expected) in [
        (0, "row_1"),
        (1, "row_2"),
        (2, "row_3"),
        (3, "row_4"),
        (4, "row_5"),
        (5, "row_6"),
    ] {
        check_row(&mut model, index, expected);
    }
    check("router fanout global order", true, "rows=6");

    // Single-shard routes exercise the normal one-connection path.
    // 单 shard 路由走普通单连接路径。
    let only_a = count_with_params(&mut model, 1);
    check(
        "router single shard a",
        only_a == 3 && row_name(&mut model, 0).as_deref() == Some("row_2"),
        &format!("count={only_a}"),
    );
    let only_b = count_with_params(&mut model, 2);
    check(
        "router single shard b",
        only_b == 3 && row_name(&mut model, 0).as_deref() == Some("row_1"),
        &format!("count={only_b}"),
    );

    // A panicking route callback is contained and yields an empty route.
    // panic 的路由回调被隔离，并退化为空路由。
    model.set_router(PanickingRouter);
    let contained = count_with_params(&mut model, 0);
    check(
        "router panic contained",
        contained == 0,
        &format!("count={contained}"),
    );

    // Replacing the panicking router with a healthy one recovers fully.
    // 用健康路由替换 panic 路由后应完全恢复。
    model.set_router(ShardRouter {
        shard_a: shard_a.clone(),
        shard_b: shard_b.clone(),
    });
    let recovered = count_with_params(&mut model, 0);
    check(
        "router recovery after panic",
        recovered == 6,
        &format!("count={recovered}"),
    );

    // Detaching the router falls back to the explicitly opened database.
    // 解绑路由后回退到显式打开的数据库。
    model.clear_router();
    if !model.open_database(&shard_a) {
        println!("ROUTER_PROBE_FAIL open_database after clear");
        std::process::exit(1);
    }
    let detached = count_with_params(&mut model, 0);
    check(
        "router clear router",
        detached == 3,
        &format!("count={detached}"),
    );

    drop(model);
    drop(app);
    println!("ROUTER_PROBE_OK shard_a={shard_a} shard_b={shard_b}");
}
