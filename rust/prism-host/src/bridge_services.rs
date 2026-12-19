// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Fourth cxx-qt bridge carrying the service surfaces: system tray, logger,
//! Store and SingleInstance. Split out of `bridge.rs` because stage 2 left that
//! file one line from the AGENTS.md 5.1 hard limit and a concurrent stage adds
//! to it too; every declaration below was moved verbatim so no signature can
//! drift during the split.
//! 第四个 cxx-qt 桥接，承载服务面：系统托盘、日志、Store 与 SingleInstance。从
//! `bridge.rs` 拆出——阶段 2 后该文件只剩一行余量到 AGENTS.md 5.1 硬上限，而并行
//! 的另一阶段还会继续加。下方每条声明都逐字搬运，使拆分过程中不可能有签名漂移。
//!
//! cxx merges every module of a crate into one C++ translation unit, so the
//! generated prototypes agree across modules. Each module still owns its own
//! Rust type per opaque declaration, so every type referenced here is
//! re-declared inside this module rather than imported from `bridge.rs`.
//! cxx 把一个 crate 的所有模块合并进同一个 C++ 翻译单元，因此各模块生成的原型一致。
//! 但每条不透明声明仍各自拥有独立的 Rust 类型，所以此处引用的每个类型都在本模块内
//! 重新声明，而不是从 `bridge.rs` 导入。
//!
//! Callback structs live with their typed facades (`crate::system_tray`,
//! `crate::store`, `crate::single_instance`); importing them here is what makes
//! the bridge's `super::` lookup resolve for this module.
//! 回调结构体与其类型化门面同处（`crate::system_tray`、`crate::store`、
//! `crate::single_instance`）；在此导入即让本模块桥接的 `super::` 查找得以解析。

use crate::callbacks::{
    BottomClickedCallback, CaptionActionCallback, ClosingCallback, CurrentPageChangedCallback,
    PauseCallback, ResumeCallback,
};
use crate::models::SqlRouterCallback;
use crate::single_instance::{ActivateRequestedCallback, SecondInstanceCallback};
use crate::store::{GlobalWatchCallback, WatchCallback};
use crate::system_tray::{
    AboutToShowCallback, ActionTriggeredCallback, MessageClickedCallback,
    TrayActivatedCallback,
};

#[cxx_qt::bridge]
pub(crate) mod ffi_services {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant =
            cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;

        include!("cxx-qt-lib/core/qmap/qmap_QString_QVariant.h");
        type QMapPair_QString_QVariant = cxx_qt_lib::QMapPair_QString_QVariant;

        include!("prism/App.h");
        #[namespace = "prism"]
        type App;

        include!("prism/Window.h");
        #[namespace = "prism"]
        type Window;
        #[namespace = "prism"]
        type WindowCloseEvent;

        include!("prism/SystemTray.h");
        #[namespace = "prism"]
        #[cxx_name = "SystemTrayIcon"]
        type SystemTray;

        include!("prism/DataModels.h");
        #[namespace = "prism"]
        type TableListModel;

        include!("prism/SqlListModel.h");
        #[namespace = "prism"]
        type SqlListModel;

        include!("prism/Store.h");
        #[namespace = "prism"]
        type Store;
        #[namespace = "prism"]
        type BatchGuard;

        include!("prism/SingleInstance.h");
        #[namespace = "prism"]
        type SingleInstance;

        // cxx resolves the C++ prototypes of the functions below through this
        // shared header; removing it turns every name into "not found in
        // super". Each bridge module compiles into its own translation unit,
        // so the duplicate declaration the header introduces here does not
        // collide with the one generated for another module.
        // cxx 经这份共享头解析下方函数的 C++ 原型；去掉它会让每个名字报
        // "not found in super"。每个桥接模块各自编成一个翻译单元，因此该头在此
        // 引入的重复声明不会与另一模块生成的那份冲突。
        include!("prism_host_shim.h");

        // ==================== System tray 系统托盘 ====================
        fn prism_app_create_system_tray(
            app: Pin<&mut App>,
            icon: &QString,
            tooltip: &QString,
            menu_on_left_click: bool,
        ) -> usize;
        fn prism_tray_set_icon(tray: Pin<&mut SystemTray>, icon: &QString);
        fn prism_tray_set_tool_tip(tray: Pin<&mut SystemTray>, tooltip: &QString);
        fn prism_tray_add_action(
            tray: Pin<&mut SystemTray>,
            text: &QString,
            callback: Box<ActionTriggeredCallback>,
            action_id: &QString,
            icon: &QString,
            shortcut: &QString,
            checkable: bool,
            checked: bool,
            enabled: bool,
            tooltip: &QString,
        );
        fn prism_tray_set_action_checked(
            tray: Pin<&mut SystemTray>,
            action_id: &QString,
            checked: bool,
        ) -> bool;
        fn prism_tray_set_action_enabled(
            tray: Pin<&mut SystemTray>,
            action_id: &QString,
            enabled: bool,
        ) -> bool;
        // Tray additions mirroring the Python SystemTray wrapper: semantic
        // mutators exported by prism::SystemTrayIcon itself (both hosts share
        // one set of menu-synchronization rules), the C++ forwarders
        // (toolTip/isVisible/setVisible/supportsMessages), and an aboutToShow
        // listener.
        // 镜像 Python SystemTray 包装的托盘增补：由 prism::SystemTrayIcon 本体
        // 导出的语义变更方法（两个宿主共用同一套菜单同步规则）、C++ 转发器
        // （toolTip/isVisible/setVisible/supportsMessages）以及 aboutToShow
        // 监听。
        fn prism_tray_tool_tip(tray: &SystemTray) -> QString;
        fn prism_tray_is_visible(tray: &SystemTray) -> bool;
        fn prism_tray_set_visible(tray: Pin<&mut SystemTray>, visible: bool);
        fn prism_tray_supports_messages() -> bool;
        fn prism_tray_set_action_text(
            tray: Pin<&mut SystemTray>,
            action_id: &QString,
            text: &QString,
        );
        fn prism_tray_remove_action(tray: Pin<&mut SystemTray>, action_id: &QString) -> bool;
        fn prism_tray_clear_actions(tray: Pin<&mut SystemTray>);
        fn prism_tray_update_action_property(
            tray: Pin<&mut SystemTray>,
            action_id: &QString,
            prop: &QString,
            value: &QVariant,
        ) -> bool;
        fn prism_tray_add_submenu(
            tray: Pin<&mut SystemTray>,
            text: &QString,
            icon: &QString,
            child_ids: &QStringList,
            child_texts: &QStringList,
            child_icons: &QStringList,
        );
        fn prism_tray_set_about_to_show_callback(
            tray: &SystemTray,
            callback: Box<AboutToShowCallback>,
        ) -> bool;
        fn prism_tray_add_separator(tray: Pin<&mut SystemTray>);
        fn prism_tray_show_message(
            tray: Pin<&mut SystemTray>,
            title: &QString,
            message: &QString,
            icon: i32,
            msecs: i32,
        );
        fn prism_tray_show(tray: Pin<&mut SystemTray>);
        fn prism_tray_hide(tray: Pin<&mut SystemTray>);
        fn prism_tray_is_available() -> bool;
        fn prism_tray_uses_prism_menu(tray: &SystemTray) -> bool;
        fn prism_tray_set_activated_callback(
            tray: &SystemTray,
            callback: Box<TrayActivatedCallback>,
        ) -> bool;
        fn prism_tray_set_message_clicked_callback(
            tray: &SystemTray,
            callback: Box<MessageClickedCallback>,
        ) -> bool;
        #[cfg(feature = "selfcheck")]
        fn prism_host_run_tray_checks(tray: Pin<&mut SystemTray>) -> i32;

        fn prism_table_model_new() -> UniquePtr<TableListModel>;
        fn prism_table_model_set_items(
            model: Pin<&mut TableListModel>,
            items: &QList_QVariant,
        );
        fn prism_table_model_count(model: &TableListModel) -> i32;
        fn prism_table_model_get_row(
            model: &TableListModel,
            index: i32,
        ) -> QMap_QString_QVariant;

        fn prism_sql_model_new() -> UniquePtr<SqlListModel>;
        fn prism_sql_model_open_database(
            model: Pin<&mut SqlListModel>,
            path: &QString,
        ) -> bool;
        fn prism_sql_model_set_page_size(model: Pin<&mut SqlListModel>, page_size: i32);
        fn prism_sql_model_set_cursor_columns(
            model: Pin<&mut SqlListModel>,
            columns: &QStringList,
        );
        fn prism_sql_model_set_query(
            model: Pin<&mut SqlListModel>,
            sql: &QString,
            count_sql: &QString,
            params: &QList_QVariant,
        );
        fn prism_sql_model_set_router(
            model: Pin<&mut SqlListModel>,
            callback: Box<SqlRouterCallback>,
        ) -> bool;
        fn prism_sql_model_clear_router(model: Pin<&mut SqlListModel>);
        fn prism_sql_model_refresh(model: Pin<&mut SqlListModel>);
        fn prism_sql_model_count(model: &SqlListModel) -> i32;
        fn prism_sql_model_get_row(
            model: Pin<&mut SqlListModel>,
            index: i32,
        ) -> QMap_QString_QVariant;

        unsafe fn prism_app_register_table_model(
            app: Pin<&mut App>,
            name: &QString,
            model: *mut TableListModel,
        ) -> bool;
        unsafe fn prism_app_register_sql_model(
            app: Pin<&mut App>,
            name: &QString,
            model: *mut SqlListModel,
        ) -> bool;

        fn prism_set_theme(theme: i32);
        fn prism_get_theme() -> i32;
        fn prism_set_skin(skin: i32);
        fn prism_get_skin() -> i32;
        fn prism_is_dark() -> bool;
        fn prism_set_accent_color(color: &QString);
        fn prism_get_accent_color() -> QString;
        fn prism_set_reduce_motion(enabled: bool);
        fn prism_is_reduce_motion() -> bool;

        fn prism_config_initialize(config_path: &QString, persist_appearance: bool);
        fn prism_config_initialize_resolved(config_path: &QString, persist_appearance: bool);
        fn prism_config_path() -> QString;
        fn prism_config_window_type() -> i32;
        fn prism_config_appearance_persistence_enabled() -> bool;
        fn prism_config_persistence_pending() -> bool;
        fn prism_config_wait_for_persistence(timeout_ms: i32) -> bool;
        fn prism_config_theme() -> QString;
        fn prism_config_set_theme(value: &QString);
        fn prism_config_lazy_loading() -> bool;
        fn prism_config_set_lazy_loading(value: bool);
        fn prism_config_accent_color() -> QString;
        fn prism_config_set_accent_color(value: &QString);

        fn prism_icon_path(name: &QString, theme: i32) -> QString;
        fn prism_icon_provider_path(name: &QString) -> QString;
        fn prism_icon_is_valid(name: &QString) -> bool;
        fn prism_icon_resolve_color(theme: i32, reverse: bool) -> QString;
        fn prism_icon_set_resource_root(root: &QString);

        #[cfg(feature = "selfcheck")]
        fn prism_host_run_selfcheck(
            app: Pin<&mut App>,
            window: Pin<&mut Window>,
            second_index: i32,
            model_index: i32,
            artifact_dir: &QString,
            backend_name: &QString,
            second_app_rejected: bool,
        ) -> i32;

        #[cfg(feature = "selfcheck")]
        fn prism_host_create_model_probe_database(path: &QString) -> bool;

        #[cfg(feature = "selfcheck")]
        fn prism_host_create_router_shard_database(
            path: &QString,
            first_id: i32,
            step: i32,
            rows: i32,
        ) -> bool;

        #[cfg(feature = "selfcheck")]
        fn prism_host_set_warning_phase(phase: i32);
        #[cfg(feature = "selfcheck")]
        fn prism_host_gallery_install_warning_handler(artifact_dir: &QString);
        #[cfg(feature = "selfcheck")]
        fn prism_host_gallery_register_resources(rcc_path: &QString) -> bool;

        fn prism_close_event_ignore(event: Pin<&mut WindowCloseEvent>);
        fn prism_close_event_request_hide(event: Pin<&mut WindowCloseEvent>);
        fn prism_window_set_bottom_callback(
            window: Pin<&mut Window>,
            callback: Box<BottomClickedCallback>,
        ) -> bool;
        fn prism_window_set_current_page_callback(
            window: Pin<&mut Window>,
            callback: Box<CurrentPageChangedCallback>,
        ) -> bool;
        fn prism_window_set_caption_callback(
            window: Pin<&mut Window>,
            callback: Box<CaptionActionCallback>,
        ) -> bool;
        fn prism_window_set_closing_callback(
            window: Pin<&mut Window>,
            callback: Box<ClosingCallback>,
        ) -> bool;
        fn prism_app_set_pause_callback(
            app: Pin<&mut App>,
            callback: Box<PauseCallback>,
        ) -> bool;
        fn prism_app_set_resume_callback(
            app: Pin<&mut App>,
            callback: Box<ResumeCallback>,
        ) -> bool;
        #[cfg(feature = "selfcheck")]
        fn prism_host_callback_hit(kind: i32, value: i32);
        #[cfg(feature = "selfcheck")]
        fn prism_host_warning_count() -> i32;

        // ==================== Logger 日志 ====================
        fn prism_log_debug(message: &QString, tag: &QString);
        fn prism_log_info(message: &QString, tag: &QString);
        fn prism_log_warning(message: &QString, tag: &QString);
        fn prism_log_error(message: &QString, tag: &QString);
        fn prism_log_set_level(level: i32);

        // ==================== Store ====================
        fn prism_store_new(name: &QString) -> UniquePtr<Store>;
        unsafe fn prism_store_define(store: *mut Store, key: &QString);
        unsafe fn prism_store_define_bool(store: *mut Store, key: &QString, value: bool);
        unsafe fn prism_store_define_i32(store: *mut Store, key: &QString, value: i32);
        unsafe fn prism_store_define_i64(store: *mut Store, key: &QString, value: i64);
        unsafe fn prism_store_define_f64(store: *mut Store, key: &QString, value: f64);
        unsafe fn prism_store_define_string(store: *mut Store, key: &QString, value: &QString);
        unsafe fn prism_store_set_bool(store: *mut Store, key: &QString, value: bool, force: bool);
        unsafe fn prism_store_set_i32(store: *mut Store, key: &QString, value: i32, force: bool);
        unsafe fn prism_store_set_i64(store: *mut Store, key: &QString, value: i64, force: bool);
        unsafe fn prism_store_set_f64(store: *mut Store, key: &QString, value: f64, force: bool);
        unsafe fn prism_store_set_string(
            store: *mut Store,
            key: &QString,
            value: &QString,
            force: bool,
        );
        unsafe fn prism_store_set_null(store: *mut Store, key: &QString, force: bool);
        unsafe fn prism_store_get_kind(store: *const Store, key: &QString) -> i32;
        unsafe fn prism_store_get_bool(store: *const Store, key: &QString) -> bool;
        unsafe fn prism_store_get_i32(store: *const Store, key: &QString) -> i32;
        unsafe fn prism_store_get_i64(store: *const Store, key: &QString) -> i64;
        unsafe fn prism_store_get_f64(store: *const Store, key: &QString) -> f64;
        unsafe fn prism_store_get_string(store: *const Store, key: &QString) -> QString;
        unsafe fn prism_store_reset(store: *mut Store, key: &QString);
        unsafe fn prism_store_batch(store: *mut Store) -> UniquePtr<BatchGuard>;
        unsafe fn prism_store_watch(
            store: *mut Store,
            key: &QString,
            callback: Box<WatchCallback>,
        ) -> u64;
        unsafe fn prism_store_watch_all(
            store: *mut Store,
            callback: Box<GlobalWatchCallback>,
        ) -> u64;
        unsafe fn prism_store_unwatch(token: u64);
        unsafe fn prism_store_get_variant(store: *mut Store, key: &QString) -> QVariant;
        unsafe fn prism_store_set_variant(
            store: *mut Store,
            key: &QString,
            value: &QVariant,
            force: bool,
        );
        // One point-in-time copy of the live store, mirroring Python's
        // StoreObject.snapshot() which returns the values dict as a
        // QVariantMap. QMap<QString,QVariant> is the same bridge type the
        // row getters above already cross with, so no parallel key/value
        // lists are involved on either side.
        // 活动 store 的时刻副本，镜像 Python 的 StoreObject.snapshot()
        // （把 values 字典以 QVariantMap 返回）。QMap<QString,QVariant>
        // 与上方行取值器已用于过界的桥接类型相同，因此两侧都不存在平行的
        // 键/值列表。
        unsafe fn prism_store_facade_snapshot(store: *mut Store)
            -> QMap_QString_QVariant;

        // Construct the generated binding QObject on the C++ side so Rust can
        // pin it in place before handing ownership to the engine. It crosses
        // as a raw address because each bridge module gets its own Rust type
        // for the same cxx-qt class (the same convention App uses).
        // 在 C++ 侧构造生成的绑定 QObject，使 Rust 能在把所有权交给引擎前原地
        // 固定它。以裸地址过界，因为每个桥接模块为同一 cxx-qt 类得到各自的
        // Rust 类型（与 App 所用惯例相同）。
        unsafe fn prism_store_binding_create() -> usize;
        // Watch registration for one key behind Store::bind_qml (see
        // store_qml.rs), mirroring Python's StoreBinding watch subscription.
        // Store::bind_qml（见 store_qml.rs）背后的按键 watch 登记，镜像
        // Python 的 StoreBinding watch 订阅。
        unsafe fn prism_store_binding_watch(
            store: *mut Store,
            key: &QString,
        ) -> bool;
        unsafe fn prism_store_binding_disconnect(
            store: *mut Store,
            key: &QString,
        ) -> bool;

        // ==================== SingleInstance ====================
        fn prism_single_instance_new(
            app_id: &QString,
            callback: Box<SecondInstanceCallback>,
        ) -> UniquePtr<SingleInstance>;
        fn prism_single_instance_is_running(single: &SingleInstance) -> bool;
        // Connect the second-instance activate listener to the existing
        // secondInstanceStarted signal, mirroring Python's
        // activateRequested. The connect lives until the guard is dropped.
        // 把第二实例激活监听连到现有的 secondInstanceStarted 信号，镜像 Python
        // 的 activateRequested。connect 存活到守卫被 drop。
        fn prism_single_instance_set_activate_callback(
            single: &SingleInstance,
            callback: Box<ActivateRequestedCallback>,
        ) -> bool;
        fn prism_single_instance_app_id(single: &SingleInstance) -> QString;
    }

    extern "Rust" {
        // ==================== 回调声明 Callback declarations ====================
        // Multi-shard route callback. C++ calls this from
        // prism::DbRouter::route; panics are caught inside `call`.
        // 多 shard 路由回调。C++ 从 prism::DbRouter::route 调用；panic 在
        // `call` 内部捕获。
        type SqlRouterCallback;
        fn call(self: &SqlRouterCallback, params: &QList_QVariant) -> Vec<String>;

        type BottomClickedCallback;
        fn call(self: &BottomClickedCallback, index: i32);

        type CurrentPageChangedCallback;
        fn call(self: &CurrentPageChangedCallback, index: i32);

        type CaptionActionCallback;
        fn call(self: &CaptionActionCallback);

        type ClosingCallback;
        fn call(self: &ClosingCallback, event: Pin<&mut WindowCloseEvent>);

        type PauseCallback;
        fn call(self: &PauseCallback);

        type ResumeCallback;
        fn call(self: &ResumeCallback);

        type WatchCallback;
        fn call(
            self: &WatchCallback,
            new_kind: i32,
            new_bool: bool,
            new_int: i32,
            new_int64: i64,
            new_real: f64,
            new_string: &QString,
            old_kind: i32,
            old_bool: bool,
            old_int: i32,
            old_int64: i64,
            old_real: f64,
            old_string: &QString,
        );

        type GlobalWatchCallback;
        fn call(
            self: &GlobalWatchCallback,
            key: &QString,
            new_kind: i32,
            new_bool: bool,
            new_int: i32,
            new_int64: i64,
            new_real: f64,
            new_string: &QString,
            old_kind: i32,
            old_bool: bool,
            old_int: i32,
            old_int64: i64,
            old_real: f64,
            old_string: &QString,
        );
        type SecondInstanceCallback;
        fn call(self: &SecondInstanceCallback);

        type ActivateRequestedCallback;
        fn call(self: &ActivateRequestedCallback);
        type ActionTriggeredCallback;
        fn call(self: &ActionTriggeredCallback);

        type AboutToShowCallback;
        fn call(self: &AboutToShowCallback);

        type TrayActivatedCallback;
        fn call(self: &TrayActivatedCallback, reason: i32);

        type MessageClickedCallback;
        fn call(self: &MessageClickedCallback);

    }
}
