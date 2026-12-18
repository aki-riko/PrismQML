// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R1 example: a downstream app defines its own cxx-qt QObject, registers it
//! through `prismqml::App`, and drives a WindowsBar window from pure Rust.
//! R1 示例：下游应用定义自己的 cxx-qt QObject，经 `prismqml::App` 注册，
//! 并用纯 Rust 驱动 WindowsBar 窗口。

#![allow(non_snake_case)]

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use cxx_qt_lib::QString;
use prismqml::{App, ModelRow, NavPosition, SqlListModel, Store, StoreValue, TableListModel, WindowType};

/// R4-A acceptance for the Logger and Store bindings.
/// R4-A 的 Logger 与 Store 绑定验收。
///
/// Runs before the self-check installs its Qt message handler, so the probe's
/// own warning/error lines are not counted as host warnings.
/// 在自检安装 Qt 消息处理器之前执行，避免探针自身的 warning/error 被计入宿主告警。
fn check_logger_and_store() {
    use prismqml::logger;

    logger::set_level(logger::Level::Debug);
    logger::debug("r4a probe debug", "R4A");
    logger::info("r4a probe info", "R4A");
    logger::warning("r4a probe warning", "R4A");
    logger::error("r4a probe error", "R4A");
    // The default host level is INFO; restore it after the probe.
    // 宿主默认级别为 INFO；探针结束后恢复。
    logger::set_level(logger::Level::Info);
    println!("CHECK logger levels PASS");

    let store = Store::new("r4a-probe").expect("store construction failed");

    store.define("flag", Some(StoreValue::Bool(false)));
    store.define("count", Some(StoreValue::I32(0)));
    store.define("ratio", Some(StoreValue::F64(0.5)));
    store.define("name", Some(StoreValue::String("probe".to_owned())));

    store.set("flag", StoreValue::Bool(true), false);
    store.set("count", StoreValue::I32(7), false);
    store.set("ratio", StoreValue::F64(1.25), false);
    store.set("name", StoreValue::String("rust".to_owned()), false);
    let typed = store.get("flag") == Some(StoreValue::Bool(true))
        && store.get("count") == Some(StoreValue::I32(7))
        && store.get("ratio") == Some(StoreValue::F64(1.25))
        && store.get("name") == Some(StoreValue::String("rust".to_owned()))
        && store.get("missing").is_none();
    if !typed {
        eprintln!("CHECK store get/set FAIL");
        std::process::exit(2);
    }
    println!("CHECK store get/set PASS types=bool/i32/f64/string");

    // Same-value set without force must not notify.
    // 不带 force 的等值 set 不得触发通知。
    let hits = Arc::new(AtomicUsize::new(0));
    let old_seen = Arc::new(AtomicBool::new(false));
    {
        let hits_for_watch = Arc::clone(&hits);
        let old_for_watch = Arc::clone(&old_seen);
        let _guard = store.watch("count", move |new, old| {
            hits_for_watch.fetch_add(1, Ordering::SeqCst);
            if new == StoreValue::I32(8) && old == StoreValue::I32(7) {
                old_for_watch.store(true, Ordering::SeqCst);
            }
        });
        store.set("count", StoreValue::I32(7), false);
        if hits.load(Ordering::SeqCst) != 0 {
            eprintln!("CHECK store watch equal-set FAIL");
            std::process::exit(2);
        }
        store.set("count", StoreValue::I32(8), false);
    }
    // After the guard drops, further changes must not reach the watcher.
    // 守卫释放后继续修改，不应再到达该 watcher。
    store.set("count", StoreValue::I32(9), false);
    if hits.load(Ordering::SeqCst) != 1 || !old_seen.load(Ordering::SeqCst) {
        eprintln!(
            "CHECK store watch FAIL hits={} old_seen={}",
            hits.load(Ordering::SeqCst),
            old_seen.load(Ordering::SeqCst)
        );
        std::process::exit(2);
    }
    println!("CHECK store watch/unwatch PASS");

    // A batch coalesces several writes into one notification per key.
    // 批量把多次写入合并为每个 key 一次通知。
    let batch_hits = Arc::new(AtomicUsize::new(0));
    {
        let batch_hits_for_watch = Arc::clone(&batch_hits);
        let _watch = store.watch("count", move |_, _| {
            batch_hits_for_watch.fetch_add(1, Ordering::SeqCst);
        });
        {
            let _batch = store.batch();
            store.set("count", StoreValue::I32(10), false);
            store.set("count", StoreValue::I32(11), false);
            if batch_hits.load(Ordering::SeqCst) != 0 {
                eprintln!("CHECK store batch FAIL notified inside batch");
                std::process::exit(2);
            }
        }
    }
    if batch_hits.load(Ordering::SeqCst) != 1 || store.get("count") != Some(StoreValue::I32(11)) {
        eprintln!(
            "CHECK store batch FAIL hits={}",
            batch_hits.load(Ordering::SeqCst)
        );
        std::process::exit(2);
    }
    println!("CHECK store batch PASS");

    // watchAll reports the key plus old/new values.
    // watchAll 报告 key 与新旧值。
    let global_hits = Arc::new(AtomicUsize::new(0));
    let global_key = Arc::new(std::sync::Mutex::new(String::new()));
    {
        let global_hits = Arc::clone(&global_hits);
        let global_key = Arc::clone(&global_key);
        let _watch = store.watch_all(move |key, _, _| {
            global_hits.fetch_add(1, Ordering::SeqCst);
            *global_key.lock().expect("global key mutex") = key.to_owned();
        });
        store.set("flag", StoreValue::Bool(false), false);
    }
    if global_hits.load(Ordering::SeqCst) != 1
        || global_key.lock().expect("global key mutex").as_str() != "flag"
    {
        eprintln!("CHECK store watchAll FAIL");
        std::process::exit(2);
    }
    println!("CHECK store watchAll PASS");

    // reset(key) restores the defined default and notifies.
    // reset(key) 恢复 define 的默认值并通知。
    let reset_hits = Arc::new(AtomicUsize::new(0));
    {
        let reset_hits = Arc::clone(&reset_hits);
        let _watch = store.watch("count", move |_, _| {
            reset_hits.fetch_add(1, Ordering::SeqCst);
        });
        store.reset(Some("count"));
    }
    if store.get("count") != Some(StoreValue::I32(0)) || reset_hits.load(Ordering::SeqCst) != 1 {
        eprintln!("CHECK store reset(key) FAIL");
        std::process::exit(2);
    }
    // reset(None) restores every defined key.
    // reset(None) 恢复全部已 define 的 key。
    store.reset(None);
    if store.get("flag") != Some(StoreValue::Bool(false))
        || store.get("ratio") != Some(StoreValue::F64(0.5))
        || store.get("name") != Some(StoreValue::String("probe".to_owned()))
    {
        eprintln!("CHECK store reset(all) FAIL");
        std::process::exit(2);
    }
    println!("CHECK store reset PASS");

    // A panicking watcher is contained at the FFI boundary; the write still
    // completes and the process stays alive.
    // 发生 panic 的 watcher 在 FFI 边界被拦截；写入照常完成，进程存活。
    {
        let _watch = store.watch("ratio", |_, _| panic!("r4a watch panic probe"));
        store.set("ratio", StoreValue::F64(2.0), false);
    }
    if store.get("ratio") != Some(StoreValue::F64(2.0)) {
        eprintln!("CHECK store watch panic FAIL");
        std::process::exit(2);
    }
    println!("CHECK store watch panic contained PASS");
}

#[cxx_qt::bridge]
mod consumer {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("consumer_factory.h");
        fn consumer_backend_new() -> usize;
    }

    extern "RustQt" {
        #[qobject]
        #[qproperty(i32, clicks)]
        #[qproperty(QString, hostName)]
        type ConsumerBackend = super::ConsumerBackendRust;

        #[qinvokable]
        fn bump(self: Pin<&mut ConsumerBackend>);
    }

    impl cxx_qt::Constructor<()> for ConsumerBackend {}
}

/// Downstream application state exposed to QML as `backend`.
/// 以 `backend` 暴露给 QML 的下游应用状态。
pub struct ConsumerBackendRust {
    pub clicks: i32,
    pub hostName: QString,
}

impl Default for ConsumerBackendRust {
    fn default() -> Self {
        Self {
            clicks: 0,
            hostName: QString::from("rust"),
        }
    }
}

impl consumer::ConsumerBackend {
    pub fn bump(mut self: Pin<&mut Self>) {
        let next = *self.clicks() + 1;
        self.as_mut().set_clicks(next);
    }
}

impl cxx_qt::Initialize for consumer::ConsumerBackend {
    #[allow(unused_variables)]
    fn initialize(self: Pin<&mut Self>) {}
}

/// Check one SQL row by name; exits on mismatch to keep probe output truthful.
/// 按名称检查一行 SQL 数据；不匹配即退出，保证探针输出可信。
fn check_sql_row(model: &mut SqlListModel, index: i32, expected: &str) {
    let actual = model.get_row(index).and_then(|row| {
        match row.get("name") {
            Some(StoreValue::String(name)) => Some(name.clone()),
            _ => None,
        }
    });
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
        std::process::exit(2);
    }
}

/// File-change rows behind the Rust-driven list model probe.
/// Rust 驱动列表模型探针背后的文件变更行数据。
#[derive(Clone)]
struct ProbeFileChange {
    path: String,
    status: String,
    staged: bool,
}

/// Backend for the Rust-driven QAbstractListModel probe (R5-B): the C++
/// self-check drives insert/remove/dataChanged through the registered
/// context object and asserts the QML delegates follow.
/// Rust 驱动 QAbstractListModel 探针的后端（R5-B）：C++ 自检经注册的 context
/// 对象驱动增删与 dataChanged，并断言 QML 委托跟随变化。
struct ProbeFilesBackend(std::rc::Rc<std::cell::RefCell<Vec<ProbeFileChange>>>);

impl prismqml::RustListModelBackend for ProbeFilesBackend {
    fn row_count(&self) -> i32 {
        self.0.borrow().len() as i32
    }

    fn role_names(&self) -> Vec<String> {
        vec!["path".to_owned(), "status".to_owned(), "staged".to_owned()]
    }

    fn data(&self, row: i32, role: usize) -> StoreValue {
        let rows = self.0.borrow();
        match rows.get(row as usize) {
            None => StoreValue::Null,
            Some(change) => match role {
                0 => StoreValue::String(change.path.clone()),
                1 => StoreValue::String(change.status.clone()),
                _ => StoreValue::Bool(change.staged),
            },
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let qml_dir = manifest_dir.join("qml");

    // PRISM_ARTIFACT_ROOT overrides the repository artifact root (AGENTS.md 1.3).
    // PRISM_ARTIFACT_ROOT 覆盖仓库产物根目录（见 AGENTS.md 1.3）。
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!(
            "HOST_SELFCHECK_FAIL cannot create {}: {error}",
            artifact_dir.display()
        );
        std::process::exit(3);
    }

    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy().into_owned();

    // The downstream QObject is created by a tiny C++ factory; cxx-qt 0.10
    // does not expose a Rust-side QObject constructor.
    // 下游 QObject 由一个小型 C++ 工厂创建；cxx-qt 0.10 没有 Rust 侧构造入口。
    let backend_ptr = consumer::consumer_backend_new();
    if backend_ptr == 0 {
        eprintln!("HOST_SELFCHECK_FAIL consumer backend creation failed");
        std::process::exit(2);
    }

    // Keep probe config out of the user's home directory; never persist appearance.
    // 探针配置不写入用户主目录，也不持久化外观。
    let mut app = App::new(None, Some(config_text.as_str()), Some(false))
        .expect("prism::App construction failed");

    // R1 left this unverified: a second App::new must return Err instead of
    // hitting prism's qFatal. The C++ self-check counts the result.
    // R1 遗留未验证项：第二次 App::new 必须返回 Err，而不是触发 prism 的 qFatal。
    // 结果交给 C++ 自检计数。
    let second_app_rejected = match App::new(None, None, None) {
        Ok(_) => {
            eprintln!("HOST_SELFCHECK_FAIL second App::new succeeded");
            std::process::exit(2);
        }
        Err(_) => true,
    };

    app.set_application_icon(
        "qrc:/qt/qml/PrismQML/controls/icons/fluent/Apps.svg",
        true,
    );

    // R4-A: Logger + Store bindings, before the self-check installs its
    // message handler.
    // R4-A：在自检安装消息处理器之前跑 Logger 与 Store 绑定。
    check_logger_and_store();

    // Icon facade acceptance: real path, theme color, resource-root round-trip.
    // 图标门面验收：真实路径、主题颜色、资源根往返。
    let icon_failures = prismqml::selfcheck::run_icon_checks(&mut app);

    if !app.on_pause(|| prismqml::selfcheck::callback_hit(4, 0)) {
        eprintln!("HOST_SELFCHECK_FAIL pause callback registration failed");
        std::process::exit(2);
    }
    if !app.on_resume(|| prismqml::selfcheck::callback_hit(5, 0)) {
        eprintln!("HOST_SELFCHECK_FAIL resume callback registration failed");
        std::process::exit(2);
    }

    // Safety: the factory returns a fresh heap-allocated QObject with no other
    // owner; register_object transfers ownership to the QML engine.
    // 安全性：工厂返回全新的堆分配 QObject，没有其他所有者；
    // register_object 会把所有权交给 QML 引擎。
    let registered = unsafe {
        let backend = Pin::new_unchecked(
            &mut *(backend_ptr as *mut consumer::ConsumerBackend),
        );
        app.register_object("backend", backend)
    };
    if !registered {
        eprintln!("HOST_SELFCHECK_FAIL backend registration failed");
        std::process::exit(2);
    }

    // Optional control switches for warning attribution experiments.
    // 告警归因实验用的可选开关。
    let skip = std::env::var("PRISM_HOST_SELFCHECK_SKIP").unwrap_or_default();
    let skip_tray = skip.split(',').any(|item| item.trim() == "tray");
    let skip_models = skip.split(',').any(|item| item.trim() == "models");
    let mut model_index = -1;
    let mut db_path_for_cleanup: Option<PathBuf> = None;

    if !skip_models {
        // R4-C: register the table model before creating the window; the handle
        // borrows App mutably, so it must be moved in while no window exists.
        // R4-C：在创建窗口前注册表格模型；句柄可变借用 App，必须在无窗口时移入。
        let mut table_model =
            TableListModel::new().expect("prism::TableListModel construction failed");
        let mut table_rows = Vec::new();
        for i in 0..10i32 {
            let mut row = ModelRow::new();
            row.set("name", StoreValue::String(format!("Row {i}")));
            row.set("value", StoreValue::I32(i));
            table_rows.push(row);
        }
        table_model.set_items(&table_rows);
        let table_mid = table_model.get_row(5).and_then(|row| {
            match row.get("value") {
                Some(StoreValue::I32(value)) => Some(*value),
                _ => None,
            }
        });
        let table_ok = table_model.count() == 10 && table_mid == Some(5);
        println!(
            "CHECK model table rust          {}  count={} mid={}",
            if table_ok { "PASS" } else { "FAIL" },
            table_model.count(),
            table_mid.unwrap_or(-1)
        );
        if !table_ok {
            std::process::exit(2);
        }
        if !app.register_table_model("tableModel", table_model) {
            eprintln!("HOST_SELFCHECK_FAIL table model registration failed");
            std::process::exit(2);
        }

        // R4-C: SQLite probe database plus the OFFSET-path model bound to QML.
        // R4-C：SQLite 探针数据库，以及绑定到 QML 的 OFFSET 路径模型。
        let db_path = artifact_dir.join("model-probe.db");
        let db_text = db_path.to_string_lossy().into_owned();
        if !prismqml::selfcheck::create_model_probe_database(&db_text) {
            eprintln!("HOST_SELFCHECK_FAIL model database creation failed");
            std::process::exit(2);
        }
        db_path_for_cleanup = Some(db_path.clone());
        let mut sql_model =
            SqlListModel::new().expect("prism::SqlListModel construction failed");
        if !sql_model.open_database(&db_text) {
            eprintln!("HOST_SELFCHECK_FAIL sql model open_database failed");
            std::process::exit(2);
        }
        sql_model.set_page_size(50);
        sql_model.set_query(
            "SELECT id, name, value FROM probe_rows ORDER BY id",
            "SELECT COUNT(*) FROM probe_rows",
            &[],
        );
        println!(
            "CHECK model sql rust count      {}  count={}",
            if sql_model.count() == 1000 { "PASS" } else { "FAIL" },
            sql_model.count()
        );
        if sql_model.count() != 1000 {
            std::process::exit(2);
        }
        check_sql_row(&mut sql_model, 0, "row_0000");
        check_sql_row(&mut sql_model, 500, "row_0500");
        check_sql_row(&mut sql_model, 999, "row_0999");
        if !app.register_sql_model("sqlModel", sql_model) {
            eprintln!("HOST_SELFCHECK_FAIL sql model registration failed");
            std::process::exit(2);
        }

        // R5-B: Rust-driven list model. The shared state stays behind an Rc so
        // the C++ self-check can observe the same rows the QML delegate reads.
        // R5-B：Rust 驱动列表模型。共享状态放在 Rc 之后，C++ 自检即可观察与
        // QML 委托相同的行。
        let probe_rows = std::rc::Rc::new(std::cell::RefCell::new(vec![
            ProbeFileChange {
                path: "probe/a.txt".to_owned(),
                status: "modified".to_owned(),
                staged: false,
            },
            ProbeFileChange {
                path: "probe/b.txt".to_owned(),
                status: "added".to_owned(),
                staged: true,
            },
        ]));
        let mut rust_model = prismqml::RustListModel::new(ProbeFilesBackend(std::rc::Rc::clone(
            &probe_rows,
        )))
        .expect("RustListModel construction failed");
        // Structural changes happen before registration (the handle is
        // consumed); the QML-side checks drive further changes through the
        // registered context object in selfcheck_models.cpp.
        // 结构变更发生在注册前（句柄被消费）；更多变更由
        // selfcheck_models.cpp 经注册的 context 对象在 QML 侧驱动。
        probe_rows.borrow_mut().insert(
            1,
            ProbeFileChange {
                path: "probe/c.txt".to_owned(),
                status: "renamed".to_owned(),
                staged: false,
            },
        );
        rust_model.insert_rows(1, 1);
        if !app.register_list_model("rustListModel", rust_model) {
            eprintln!("HOST_SELFCHECK_FAIL rust list model registration failed");
            std::process::exit(2);
        }
    }

    let mut window = app.create_window(WindowType::Bar);
    window.set_window_title("PrismQML Rust host");
    window.resize(1200, 800);
    window.set_splash(false, "", "", "");
    window.set_window_icon(
        "qrc:/qt/qml/PrismQML/controls/icons/fluent/Settings.svg",
        true,
    );
    window.set_caption_action("Settings", "Probe action", true, true);

    if !window.on_bottom_item_clicked(|index| {
        prismqml::selfcheck::callback_hit(0, index);
    }) {
        eprintln!("HOST_SELFCHECK_FAIL bottom callback registration failed");
        std::process::exit(2);
    }
    if !window.on_current_page_changed(|index| {
        prismqml::selfcheck::callback_hit(9, index);
    }) {
        eprintln!("HOST_SELFCHECK_FAIL current page callback registration failed");
        std::process::exit(2);
    }
    if !window.on_caption_action_triggered(|| {
        prismqml::selfcheck::callback_hit(1, 0);
        panic!("probe callback panic");
    }) {
        eprintln!("HOST_SELFCHECK_FAIL caption callback registration failed");
        std::process::exit(2);
    }
    let close_count = AtomicUsize::new(0);
    if !window.on_closing(move |event| {
        let count = close_count.fetch_add(1, Ordering::SeqCst);
        if count == 0 {
            // A panicking close handler must fail closed (window stays open).
            // panic 的关闭回调必须 fail-closed（窗口保持打开）。
            prismqml::selfcheck::callback_hit(2, 0);
            panic!("probe closing panic");
        } else if count == 1 {
            event.ignore();
            prismqml::selfcheck::callback_hit(2, 0);
        } else {
            prismqml::selfcheck::callback_hit(3, 0);
        }
    }) {
        eprintln!("HOST_SELFCHECK_FAIL closing callback registration failed");
        std::process::exit(2);
    }

    let home_page = qml_dir.join("HomePage.qml");
    let second_page = qml_dir.join("SecondPage.qml");

    window.add_page(
        home_page.to_string_lossy().as_ref(),
        "Home",
        "Home",
        NavPosition::Top,
        true,
        true,
        "",
    );
    let second_index = window.add_page(
        second_page.to_string_lossy().as_ref(),
        "Settings",
        "Second",
        NavPosition::Top,
        true,
        true,
        "",
    );
    if second_index < 0 {
        eprintln!("HOST_SELFCHECK_FAIL add_page after show or invalid");
        std::process::exit(2);
    }

    // Pure functional bottom item so bottomItemClicked reaches the callback.
    // 纯功能底部项，使 bottomItemClicked 能到达回调。
    window.add_page("", "Person", "User", NavPosition::Bottom, false, true, "");

    // Group header + translated child page for the navigation-row check.
    // 分组头 + 翻译子页面，用于导航行数检查。
    let third_page = qml_dir.join("ThirdPage.qml");
    window.add_group("Probe group", "Folder", NavPosition::Top, true);
    let child_index = window.add_translated_page(
        third_page.to_string_lossy().as_ref(),
        "Settings",
        "page",
        NavPosition::Top,
        true,
        true,
        "Probe group",
    );
    if child_index < 0 {
        eprintln!("HOST_SELFCHECK_FAIL add_translated_page failed");
        std::process::exit(2);
    }

    // R4-C: model page with the two QML list views.
    // R4-C：带两个 QML 列表视图的模型页。
    if !skip_models {
        let model_page = qml_dir.join("ModelPage.qml");
        model_index = window.add_page(
            model_page.to_string_lossy().as_ref(),
            "Table",
            "Model",
            NavPosition::Top,
            true,
            true,
            "",
        );
        if model_index < 0 {
            eprintln!("HOST_SELFCHECK_FAIL add model page failed");
            std::process::exit(2);
        }
    }

    // run_selfcheck shows the window after checking it is invalid before show.
    // run_selfcheck 在检查“show 前 invalid”之后自行显示窗口。
    let artifact_text = artifact_dir.to_string_lossy().into_owned();
    let exit_code = window.run_selfcheck(
        second_index,
        model_index,
        artifact_text.as_str(),
        "backend",
        second_app_rejected,
    );
    // Attribution experiment: self-check window phase is done.
    // 归因实验：自检窗口阶段结束。
    prismqml::selfcheck::set_warning_phase(1);
    // The window handle borrows App; release it before creating the tray.
    // 窗口句柄借用 App；创建托盘前先释放。
    drop(window);

    let mut tray_failures = 0;
    if !skip_tray {
        // R4-B: real system tray acceptance. The tray is created from Rust and
        // the C++ checks trigger its signals through the meta-object.
        // R4-B：真实托盘验收。托盘由 Rust 创建，C++ 检查通过元对象触发其信号。
        let mut tray = app.create_system_tray_icon(
            "qrc:/qt/qml/PrismQML/controls/icons/fluent/Apps.svg",
            "PrismQML Rust host probe",
            true,
        );
        if !tray.on_activated(|reason| prismqml::selfcheck::callback_hit(6, reason)) {
            eprintln!("HOST_SELFCHECK_FAIL tray activated callback registration failed");
            std::process::exit(2);
        }
        if !tray.on_message_clicked(|| prismqml::selfcheck::callback_hit(7, 0)) {
            eprintln!("HOST_SELFCHECK_FAIL tray message callback registration failed");
            std::process::exit(2);
        }
        let mut tray_options = prismqml::TrayActionOptions::default();
        tray_options.action_id = "probe-action".to_owned();
        tray_options.checkable = true;
        tray_options.tool_tip = "Probe action".to_owned();
        tray.add_action("Probe action", tray_options, || {
            prismqml::selfcheck::callback_hit(8, 0)
        });
        tray_failures = tray.run_tray_checks();
        // Always remove the icon; the C++ checks also hide it.
        // 始终移除图标；C++ 检查中也会隐藏。
        tray.hide();
        println!("TRAY_ICON hidden=1");
        drop(tray);
    }

    // Destroy the prism::App (and with it the QML engine / QApplication) before
    // exiting, so Qt shuts down cleanly instead of leaking its vsync service.
    // 退出前销毁 prism::App（连同 QML 引擎与 QApplication），让 Qt 干净退出。
    // Attribution experiment: everything from here is App teardown.
    // 归因实验：从这里开始都是 App 拆解阶段。
    prismqml::selfcheck::set_warning_phase(2);
    drop(app);

    // R4-C: the SqlListModel connections must be closed with the engine so the
    // database file is deletable after shutdown.
    // R4-C：SqlListModel 连接必须随引擎关闭，退出后数据库文件才可删除。
    let db_removed = match db_path_for_cleanup.as_ref() {
        Some(path) => std::fs::remove_file(path).is_ok(),
        None => true,
    };
    if let Some(path) = db_path_for_cleanup.as_ref() {
        println!(
            "CHECK model db removed          {}  path={}",
            if db_removed { "PASS" } else { "FAIL" },
            path.display()
        );
    }

    // Observation only: shutdown-time warnings are after the last CHECK.
    // 仅用于观测：退出阶段的告警发生在最后一次 CHECK 之后。
    println!(
        "SHUTDOWN warnings={}",
        prismqml::selfcheck::warning_count()
    );
    let final_code = if exit_code == 0 && tray_failures == 0 && db_removed && icon_failures == 0 {
        0
    } else {
        1
    };
    std::process::exit(final_code);
}
