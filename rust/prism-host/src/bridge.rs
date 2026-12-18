// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Private cxx-qt bridge for the typed Rust host API. Moved out of `lib.rs`
//! to keep every source file under the 700-line hard limit.
//! 类型化 Rust 宿主 API 的私有 cxx-qt 桥接。从 `lib.rs` 拆出，使每个源文件
//! 保持在 700 行硬上限以内。

use crate::*;

#[cxx_qt::bridge]
pub(crate) mod ffi {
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

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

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
        fn prism_app_pump_events(app: &UniquePtr<App>, timeout_ms: i32);
        fn prism_app_find_item(app: &UniquePtr<App>, name: &QString) -> usize;
        fn prism_app_item_property_bool(
            app: &UniquePtr<App>,
            item: usize,
            prop: &QString,
        ) -> bool;
        fn prism_app_root_object(app: &UniquePtr<App>) -> usize;
        fn prism_app_object_name(app: &UniquePtr<App>, object: usize) -> QString;
        unsafe fn prism_app_register_object(
            app: Pin<&mut App>,
            name: &QString,
            object: Pin<&mut QObject>,
        ) -> bool;

        // Application-owned root QML and its handle-based control group.
        // 应用根 QML 及其基于句柄的控制组。
        fn prism_app_load_root(app: &UniquePtr<App>, url: &QString) -> bool;
        fn prism_app_child_at(app: &UniquePtr<App>, object: usize, index: i32) -> usize;
        #[cfg(feature = "selfcheck")]
        fn prism_app_qml_errors(app: &UniquePtr<App>, path: &QString) -> QString;
        // One meta-object call with an optional single QVariant argument. A
        // QVariant argument matches any single-argument QML method; an absent
        // one invokes the no-argument form. Returns whether the method was
        // found and invoked.
        // 零个或一个 QVariant 参数的元对象调用。QVariant 参数匹配任意单参数
        // QML 方法；缺省时调用无参形式。返回方法是否被找到并调用。
        unsafe fn prism_object_invoke_qarg(
            object: usize,
            name: &QString,
            has_arg: bool,
            arg: *const QVariant,
        ) -> bool;
        unsafe fn prism_object_property_qvariant(
            object: usize,
            prop: &QString,
        ) -> QVariant;
        fn prism_object_set_property_bool(object: usize, prop: &QString, value: bool);
        fn prism_object_set_property_int(object: usize, prop: &QString, value: i32);
        fn prism_object_set_property_real(object: usize, prop: &QString, value: f64);
        fn prism_object_set_property_string(
            object: usize,
            prop: &QString,
            value: &QString,
        );
        fn prism_app_register_context_string(
            app: &UniquePtr<App>,
            name: &QString,
            value: &QString,
        ) -> bool;
        fn prism_app_register_context_bool(
            app: &UniquePtr<App>,
            name: &QString,
            value: bool,
        ) -> bool;
        fn prism_app_register_context_int(
            app: &UniquePtr<App>,
            name: &QString,
            value: i32,
        ) -> bool;
        fn prism_app_register_context_real(
            app: &UniquePtr<App>,
            name: &QString,
            value: f64,
        ) -> bool;
        fn prism_app_register_context_string_list(
            app: &UniquePtr<App>,
            name: &QString,
            values: &QStringList,
        ) -> bool;
        fn prism_app_register_context_map(
            app: &UniquePtr<App>,
            name: &QString,
            values: &QMap_QString_QVariant,
        ) -> bool;
        fn prism_app_context_string(app: &UniquePtr<App>, name: &QString) -> QString;
        fn prism_app_context_bool(app: &UniquePtr<App>, name: &QString) -> bool;
        fn prism_app_context_int(app: &UniquePtr<App>, name: &QString) -> i32;
        fn prism_app_context_real(app: &UniquePtr<App>, name: &QString) -> f64;
        fn prism_app_context_string_list(
            app: &UniquePtr<App>,
            name: &QString,
        ) -> QStringList;
        fn prism_app_context_map(
            app: &UniquePtr<App>,
            name: &QString,
        ) -> QMap_QString_QVariant;

        // Window-control group over an app-owned root window handle. QQuickWindow
        // stays opaque here: cxx-qt-lib already declares it (cxx-qt-lib/qwindow.h,
        // pulled in by its qt_gui feature), and every function takes/returns plain
        // values — the shim resolves the window below the handle itself.
        // 自定义根窗口句柄上的窗口控制组。QQuickWindow 在此保持透明：cxx-qt-lib
        // 已声明它（cxx-qt-lib/qwindow.h，其 qt_gui feature 引入），且所有函数只
        // 收发普通值——shim 自行在句柄之下解析窗口。
        fn prism_quick_window_show(object: usize);
        fn prism_quick_window_activate(object: usize);
        fn prism_quick_window_raise(object: usize);
        fn prism_quick_window_hide(object: usize);
        fn prism_quick_window_close(object: usize) -> bool;
        fn prism_quick_window_show_maximized(object: usize);
        fn prism_quick_window_show_minimized(object: usize);
        fn prism_quick_window_show_normal(object: usize);
        fn prism_quick_window_is_visible(object: usize) -> bool;
        fn prism_quick_window_is_maximized(object: usize) -> bool;
        fn prism_quick_window_is_minimized(object: usize) -> bool;
        fn prism_quick_window_set_minimum_size(object: usize, width: i32, height: i32);
        fn prism_quick_window_set_maximum_size(object: usize, width: i32, height: i32);
        fn prism_quick_window_title(object: usize) -> QString;
        fn prism_quick_window_resize(object: usize, width: i32, height: i32);

        fn prism_qapp_application_name() -> QString;
        fn prism_qapp_application_version() -> QString;
        fn prism_qapp_organization_name() -> QString;
        fn prism_qapp_application_display_name() -> QString;
        fn prism_qapp_process_events();
        fn prism_qapp_set_application_name(name: &QString);
        fn prism_qapp_set_application_version(version: &QString);
        fn prism_qapp_set_organization_name(name: &QString);
        fn prism_qapp_set_application_display_name(name: &QString);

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
        // usize (not QObject*): the iOS probe casts it back outside this crate.
        // usize 而非 QObject*：iOS 探针在本 crate 之外把它转回根对象。
        fn prism_window_root_object(window: Pin<&mut Window>) -> usize;

        // Grab the window's rendered scene and save it to path; false only
        // when the root is not a QQuickWindow. The save result is not
        // asserted: QImage::save fails on a null image (qtbase v6.11.1
        // src/gui/image/qimage.cpp:3951-3957, qimagewriter.cpp:671-678),
        // and cpp/gallery/main.cpp:126-138 prints its marker line anyway.
        // 抓取窗口渲染场景并存到 path；仅根不是 QQuickWindow 返回 false。
        // 不对 save 的结果下断言：QImage::save 对空图片报失败（qtbase
        // v6.11.1 src/gui/image/qimage.cpp:3951-3957、
        // qimagewriter.cpp:671-678），cpp/gallery/main.cpp:126-138 照打
        // 标记行。
        fn prism_window_grab_save(window: Pin<&mut Window>, path: &QString) -> bool;

        // Android probe: raw root object pointer as usize (0 = nullptr,
        // before show()); cxx does not carry raw pointers. The android
        // cfg gate keeps non-android builds warning-free (the declaration
        // is dead code there).
        // Android 探针：根对象裸指针以 usize 表示（0 = 空，show() 前）；
        // cxx 不支持裸指针。android cfg 门控使非 android 构建零警告
        // （否则该声明在其上是 dead code）。
        #[cfg(target_os = "android")]
        fn prism_window_root_ptr(window: Pin<&mut Window>) -> usize;

        // Android probe page check: recursively look for a QQuickItem with
        // the given objectName under the window root (mirrors
        // prism::Window::findChildByName, WindowNavigation.cpp:381-398;
        // that method is not exported through the Rust facade). The C++
        // side walks childItems() only, not children().
        // Android 探针页检查：在窗口根子树中递归查找指定 objectName 的
        // QQuickItem（镜像 prism::Window::findChildByName，
        // WindowNavigation.cpp:381-398；该方法未导出到 Rust 门面）。C++ 侧
        // 只走 childItems() 而非 children()。
        #[cfg(target_os = "android")]
        fn prism_window_has_item_named(
            window: Pin<&mut Window>,
            name: &QString,
        ) -> bool;

        // Android probe page diagnostics: qrc resource existence, qrc
        // directory listing, and a rebuilt page component with its status
        // and errors, all written to logcat under RUST_HOST_ANDROID
        // (bypassing the Qt message handler chain).
        // Android 探针页诊断：qrc 资源存在性、qrc 目录列表、重建的页面
        // 组件及其 status 与 errors，全部以 RUST_HOST_ANDROID 写 logcat
        // （绕过 Qt 消息处理器链路）。
        #[cfg(target_os = "android")]
        fn prism_android_probe_page_diag(window: Pin<&mut Window>);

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

