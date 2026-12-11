// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed Rust host API over the existing C++ `prism` static library.
//! 在现有 C++ `prism` 静态库之上提供类型化的 Rust 宿主 API。
//!
//! The framework services (engine, context objects, image providers, window
//! shell, Mica/DWM) stay in `prism`; this crate only adds a typed Rust facade.
//! Applications define and own their own cxx-qt QObjects and register them
//! through [`App::register_object`].
//! 框架服务（引擎、context、image provider、窗口壳、Mica/DWM）仍由 `prism`
//! 提供；本 crate 只增加类型化 Rust 门面。应用自己定义并持有 cxx-qt QObject，
//! 通过 [`App::register_object`] 注册。
//!
//! The raw C++ bridge is private; downstream code can only use the typed
//! facades. 原始 C++ 桥接模块是私有的，下游代码只能使用类型化门面。
//!
//! ```compile_fail,E0603
//! prism_host::ffi::prism_store_unwatch(1);
//! ```

#![allow(non_snake_case)]

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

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

        include!("prism/Updater.h");
        #[namespace = "prism"]
        type Updater;

        include!("prism/DataModels.h");
        #[namespace = "prism"]
        type TableListModel;

        include!("prism/SqlListModel.h");
        #[namespace = "prism"]
        type SqlListModel;

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant =
            cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;

        include!("prism/Store.h");
        #[namespace = "prism"]
        type Store;
        #[namespace = "prism"]
        type BatchGuard;

        include!("prism/SingleInstance.h");
        #[namespace = "prism"]
        type SingleInstance;

        include!(<QtCore/QObject>);
        type QObject = cxx_qt::QObject;

        include!("prism_host_shim.h");

        fn prism_app_new(
            import_path: &QString,
            config_path: &QString,
            persist: bool,
            has_persist: bool,
        ) -> UniquePtr<App>;

        fn prism_app_create_window(app: Pin<&mut App>, kind: i32) -> usize;
        fn prism_app_exec(app: Pin<&mut App>) -> i32;
        unsafe fn prism_app_register_object(
            app: Pin<&mut App>,
            name: &QString,
            object: Pin<&mut QObject>,
        ) -> bool;

        fn prism_window_set_title(window: Pin<&mut Window>, title: &QString);
        fn prism_window_resize(window: Pin<&mut Window>, width: i32, height: i32);
        fn prism_window_set_splash(
            window: Pin<&mut Window>,
            enabled: bool,
            icon: &QString,
            title: &QString,
            subtitle: &QString,
        );
        fn prism_window_add_page(
            window: Pin<&mut Window>,
            url: &QString,
            icon: &QString,
            text: &QString,
            position: i32,
            selectable: bool,
            visible: bool,
            parent_text: &QString,
        ) -> i32;
        fn prism_window_navigate_to(window: Pin<&mut Window>, index: i32);
        fn prism_window_show(window: Pin<&mut Window>);

        fn prism_app_set_application_icon(
            app: Pin<&mut App>,
            icon: &QString,
            colored: bool,
        );

        fn prism_window_set_translated_title(window: Pin<&mut Window>, key: &QString);
        fn prism_window_set_icon(
            window: Pin<&mut Window>,
            url: &QString,
            colored: bool,
        );
        fn prism_window_set_caption_action(
            window: Pin<&mut Window>,
            icon: &QString,
            tooltip: &QString,
            enabled: bool,
            visible: bool,
        );
        fn prism_window_clear_caption_action(window: Pin<&mut Window>);
        #[allow(clippy::too_many_arguments)]
        fn prism_window_add_translated_page(
            window: Pin<&mut Window>,
            url: &QString,
            icon: &QString,
            translation_key: &QString,
            position: i32,
            selectable: bool,
            visible: bool,
            parent_text: &QString,
        ) -> i32;
        fn prism_window_add_group(
            window: Pin<&mut Window>,
            text: &QString,
            icon: &QString,
            position: i32,
            visible: bool,
        ) -> i32;
        fn prism_window_add_translated_group(
            window: Pin<&mut Window>,
            translation_key: &QString,
            icon: &QString,
            visible: bool,
        ) -> i32;
        fn prism_window_set_translated_splash(
            window: Pin<&mut Window>,
            enabled: bool,
            icon: &QString,
            title_key: &QString,
            subtitle_key: &QString,
        );
        fn prism_window_go_back(window: Pin<&mut Window>) -> bool;
        fn prism_window_can_go_back(window: Pin<&mut Window>) -> bool;
        fn prism_window_has_previous_page(window: Pin<&mut Window>) -> bool;
        fn prism_window_is_valid(window: Pin<&mut Window>) -> bool;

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

        unsafe fn prism_app_enable_auto_update(
            app: Pin<&mut App>,
            repo: &QString,
            current_version: &QString,
            asset_keyword: &QString,
        ) -> *mut Updater;
        fn prism_updater_set_api_base_url(updater: Pin<&mut Updater>, url: &QString);
        fn prism_updater_api_base_url(updater: &Updater) -> QString;
        fn prism_updater_repository(updater: &Updater) -> QString;
        fn prism_updater_current_version(updater: &Updater) -> QString;
        fn prism_updater_require_artifact_digest(updater: &Updater) -> bool;
        fn prism_updater_check_for_update(updater: Pin<&mut Updater>);
        fn prism_updater_download_update(updater: Pin<&mut Updater>, url: &QString);
        fn prism_updater_open_in_browser(updater: Pin<&mut Updater>, url: &QString) -> bool;
        fn prism_updater_run_installer_and_quit(
            updater: Pin<&mut Updater>,
            installer_path: &QString,
            silent_args: &QString,
        ) -> bool;
        fn prism_updater_set_update_available_callback(
            updater: &Updater,
            callback: Box<UpdateAvailableCallback>,
        ) -> bool;
        fn prism_updater_set_up_to_date_callback(
            updater: &Updater,
            callback: Box<UpToDateCallback>,
        ) -> bool;
        fn prism_updater_set_check_failed_callback(
            updater: &Updater,
            callback: Box<CheckFailedCallback>,
        ) -> bool;
        fn prism_updater_set_download_progress_callback(
            updater: &Updater,
            callback: Box<DownloadProgressCallback>,
        ) -> bool;
        fn prism_updater_set_download_finished_callback(
            updater: &Updater,
            callback: Box<DownloadFinishedCallback>,
        ) -> bool;
        fn prism_updater_set_download_failed_callback(
            updater: &Updater,
            callback: Box<DownloadFailedCallback>,
        ) -> bool;

        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_install_browser_handler() -> bool;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_uninstall_browser_handler();
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_captured_browser_url() -> QString;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_browser_handler_invocations() -> i32;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_browser_handler_installed() -> bool;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_post_updater_check(updater: Pin<&mut Updater>) -> bool;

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
        fn prism_config_path() -> QString;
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
        #[cfg(feature = "selfcheck")]
        fn prism_host_run_tray_checks(tray: Pin<&mut SystemTray>) -> i32;

        fn prism_log_debug(message: &QString, tag: &QString);
        fn prism_log_info(message: &QString, tag: &QString);
        fn prism_log_warning(message: &QString, tag: &QString);
        fn prism_log_error(message: &QString, tag: &QString);
        fn prism_log_set_level(level: i32);

        fn prism_store_new(name: &QString) -> UniquePtr<Store>;
        unsafe fn prism_store_define(store: *mut Store, key: &QString);
        unsafe fn prism_store_define_bool(store: *mut Store, key: &QString, value: bool);
        unsafe fn prism_store_define_i32(store: *mut Store, key: &QString, value: i32);
        unsafe fn prism_store_define_f64(store: *mut Store, key: &QString, value: f64);
        unsafe fn prism_store_define_string(store: *mut Store, key: &QString, value: &QString);
        unsafe fn prism_store_set_bool(store: *mut Store, key: &QString, value: bool, force: bool);
        unsafe fn prism_store_set_i32(store: *mut Store, key: &QString, value: i32, force: bool);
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

        fn prism_single_instance_new(
            app_id: &QString,
            callback: Box<SecondInstanceCallback>,
        ) -> UniquePtr<SingleInstance>;
        fn prism_single_instance_is_running(single: &SingleInstance) -> bool;
        fn prism_quit();
    }

    extern "Rust" {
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
            new_real: f64,
            new_string: &QString,
            old_kind: i32,
            old_bool: bool,
            old_int: i32,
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
            new_real: f64,
            new_string: &QString,
            old_kind: i32,
            old_bool: bool,
            old_int: i32,
            old_real: f64,
            old_string: &QString,
        );

        type SecondInstanceCallback;
        fn call(self: &SecondInstanceCallback);

        type ActionTriggeredCallback;
        fn call(self: &ActionTriggeredCallback);

        type TrayActivatedCallback;
        fn call(self: &TrayActivatedCallback, reason: i32);

        type MessageClickedCallback;
        fn call(self: &MessageClickedCallback);

        type UpdateAvailableCallback;
        fn call(
            self: &UpdateAvailableCallback,
            version: &QString,
            notes: &QString,
            download_url: &QString,
            html_url: &QString,
        );

        type UpToDateCallback;
        fn call(self: &UpToDateCallback, current_version: &QString);

        type CheckFailedCallback;
        fn call(self: &CheckFailedCallback, error: &QString);

        type DownloadProgressCallback;
        fn call(self: &DownloadProgressCallback, received: i64, total: i64);

        type DownloadFinishedCallback;
        fn call(self: &DownloadFinishedCallback, local_path: &QString);

        type DownloadFailedCallback;
        fn call(self: &DownloadFailedCallback, error: &QString);
    }
}

mod callbacks;
mod app;
mod config;
mod icon;
pub mod logger;
mod models;
mod single_instance;
mod store;
mod system_tray;
mod theme;
mod updater;
mod window;

#[cfg(feature = "selfcheck")]
mod selfcheck_icons;

pub use app::{quit, App};
pub use config::ConfigManager;
pub use icon::Icon;
pub use models::{DbRouter, ModelRow, SqlListModel, SqlRouterCallback, TableListModel};
pub use single_instance::{SecondInstanceCallback, SingleInstance};
pub use store::{
    BatchGuard, GlobalWatchCallback, Store, StoreValue, WatchCallback, WatchGuard,
};
pub use system_tray::{
    ActionTriggeredCallback, MessageClickedCallback, MessageIcon, SystemTray,
    TrayActionOptions, TrayActivatedCallback,
};
pub use updater::{
    CheckFailedCallback, DownloadFailedCallback, DownloadFinishedCallback,
    DownloadProgressCallback, UpToDateCallback, UpdateAvailableCallback, Updater,
};
pub use callbacks::{
    BottomClickedCallback, CaptionActionCallback, CloseEvent, ClosingCallback,
    CurrentPageChangedCallback, PauseCallback, ResumeCallback,
};
pub use theme::{Skin, Theme};
pub use window::{NavPosition, Window, WindowType};

/// Test counters shared with the C++ self-check. Only available with the
/// `selfcheck` feature; downstream code gets no raw FFI access.
/// 与 C++ 自检共用的测试计数器。仅在 `selfcheck` feature 下可用；下游代码
/// 拿不到任何原始 FFI 访问入口。
#[cfg(feature = "selfcheck")]
pub mod selfcheck {
    /// Record one callback hit for the C++ self-check counters.
    /// 记录一次回调命中，供 C++ 自检计数。
    pub fn callback_hit(kind: i32, value: i32) {
        crate::ffi::prism_host_callback_hit(kind, value);
    }

    /// Number of Qt/QML warnings the C++ self-check has observed.
    /// C++ 自检观察到的 Qt/QML 告警数。
    pub fn warning_count() -> i32 {
        crate::ffi::prism_host_warning_count()
    }

    /// Create the 1000-row SQLite probe database used by R4-C checks.
    /// 创建 R4-C 检查使用的 1000 行 SQLite 探针数据库。
    pub fn create_model_probe_database(path: &str) -> bool {
        crate::ffi::prism_host_create_model_probe_database(
            &cxx_qt_lib::QString::from(path),
        )
    }

    /// Create one multi-shard router probe database. Ids are
    /// `first_id + i * step`, names are `row_<id>`.
    /// 创建一个多 shard 路由探针数据库。id 为 `first_id + i * step`，名字为
    /// `row_<id>`。
    pub fn create_router_shard_database(
        path: &str,
        first_id: i32,
        step: i32,
        rows: i32,
    ) -> bool {
        crate::ffi::prism_host_create_router_shard_database(
            &cxx_qt_lib::QString::from(path),
            first_id,
            step,
            rows,
        )
    }

    /// Mark the warning-log phase: 0 before the self-check returns, 1 after it
    /// returns, 2 while the App is being destroyed.
    /// 标记告警日志阶段：0 自检返回前，1 自检返回后，2 App 销毁期间。
    pub fn set_warning_phase(phase: i32) {
        crate::ffi::prism_host_set_warning_phase(phase);
    }

    /// Run the icon facade acceptance checks (real icon path, light/dark icon
    /// color, resource-root round-trip). Returns the failure count.
    /// 运行图标门面验收：真实图标路径、明暗图标色、资源根往返。返回失败数。
    pub fn run_icon_checks(app: &mut crate::app::App) -> i32 {
        crate::selfcheck_icons::run_icon_checks(app)
    }

    /// Install the test-only `https` URL handler used to intercept
    /// `Updater::open_in_browser` without opening a real browser.
    /// 安装仅测试使用的 `https` URL 处理器，用于在不打开真实浏览器的前提下
    /// 拦截 `Updater::open_in_browser`。
    pub fn install_browser_handler() -> bool {
        crate::ffi::prism_host_selfcheck_install_browser_handler()
    }

    /// Unregister and destroy the test-only URL handler. Must be called before
    /// the probe exits; Qt requires unsetting a handler before destroying it.
    /// 注销并销毁仅测试使用的 URL 处理器；必须在探针退出前调用，Qt 要求销毁
    /// 处理器前先注销。
    pub fn uninstall_browser_handler() {
        crate::ffi::prism_host_selfcheck_uninstall_browser_handler();
    }

    /// URL captured by the test-only handler; empty when none was received.
    /// 仅测试处理器捕获到的 URL；未收到时为空。
    pub fn captured_browser_url() -> String {
        crate::ffi::prism_host_selfcheck_captured_browser_url().to_string()
    }

    /// Number of `openUrl` calls the test-only handler received.
    /// 仅测试处理器收到的 `openUrl` 调用次数。
    pub fn browser_handler_invocations() -> i32 {
        crate::ffi::prism_host_selfcheck_browser_handler_invocations()
    }

    /// Whether the test-only URL handler is currently installed.
    /// 仅测试 URL 处理器当前是否已安装。
    pub fn browser_handler_installed() -> bool {
        crate::ffi::prism_host_selfcheck_browser_handler_installed()
    }

    /// Queue `Updater::check_for_update` on the updater so it runs from inside
    /// the event loop instead of synchronously.
    /// 把 `Updater::check_for_update` 排到更新器的事件队列，使其在事件循环内
    /// 执行而非同步执行。
    pub fn schedule_updater_check(updater: &mut crate::Updater<'_>) -> bool {
        updater.selfcheck_schedule_check()
    }

    /// Invoke `Updater::run_installer_and_quit` on a raw updater handle captured
    /// by a `'static` signal callback.
    /// 在 `'static` 信号回调里，用原始更新器句柄调用
    /// `Updater::run_installer_and_quit`。
    ///
    /// The handle comes from [`Updater::selfcheck_handle`] and stays valid while
    /// the `Updater` borrows the `App`. `Updater::exec` holds the Rust facade
    /// borrow for the whole loop, so a `'static` callback cannot borrow it; the
    /// raw handle is the only way to exercise the binding from inside the loop.
    /// 句柄来自 [`Updater::selfcheck_handle`]，在 `Updater` 借用 `App` 期间有效。
    /// `Updater::exec` 在整个循环期间持有 Rust 门面的借用，`'static` 回调无法
    /// 再借用它；原始句柄是在循环内验证该绑定的唯一途径。
    pub fn run_installer_and_quit_from_callback(
        updater_handle: usize,
        installer_path: &str,
        silent_args: &str,
    ) -> bool {
        assert!(
            updater_handle != 0,
            "prism::Updater pointer is null"
        );
        // Safety: the handle was read from a live Updater that borrows the App
        // for the whole probe. The callback runs on the GUI thread from inside
        // `Updater::exec`; the facade's own fields are not touched here.
        // 安全性：句柄取自借用 App 的活动 Updater，且在整个探针期间有效。回调在
        // GUI 线程、`Updater::exec` 内部运行；此处不触碰门面自身字段。
        unsafe {
            crate::ffi::prism_updater_run_installer_and_quit(
                std::pin::Pin::new_unchecked(
                    &mut *(updater_handle as *mut crate::ffi::Updater),
                ),
                &cxx_qt_lib::QString::from(installer_path),
                &cxx_qt_lib::QString::from(silent_args),
            )
        }
    }
}
