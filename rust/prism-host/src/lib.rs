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
//! prismqml::crate::bridge_services::ffi_services::prism_store_unwatch(1);
//! ```

#![allow(non_snake_case)]


mod bridge;
// Second cxx-qt bridge module (application root QML, context properties,
// app-window control, QApplication values); each cxx-qt bridge module gets
// its own C++ translation unit.
// 第二个 cxx-qt 桥接模块（应用根 QML、上下文属性、自定义根窗口控制、
// QApplication 取值）；每个 cxx-qt 桥接模块各自生成一个 C++ 翻译单元。
#[path = "bridge_root.rs"]
mod bridge_root;
#[path = "bridge_listmodel.rs"]
mod bridge_listmodel;

// Third cxx-qt bridge module (Updater surface); cxx merges it into the same
// C++ translation unit as the others.
// 第三个 cxx-qt 桥接模块（Updater 接口面）；cxx 把它合并进同一个 C++ 翻译单元。
#[path = "bridge_updater.rs"]
mod bridge_updater;

// Fourth cxx-qt bridge module (system tray, Store, SingleInstance, logger);
// split out of bridge.rs so that file keeps room under the line limit.
// 第四个 cxx-qt 桥接模块（系统托盘、Store、SingleInstance、日志）；从 bridge.rs
// 拆出使该文件在线数上限内仍有余量。
#[path = "bridge_services.rs"]
mod bridge_services;

#[path = "store_qml.rs"]
pub mod store_qml;

pub(crate) use bridge::ffi;
pub(crate) use bridge_listmodel::ffi as listmodel_ffi;

mod callbacks;
mod app;
mod config;
mod icon;
#[path = "listmodel.rs"]
// The module stays crate-private; only the documented names below are
// re-exported as public API.
// 模块保持 crate 私有；只有下方再导出的具名条目构成公开 API。
pub(crate) mod listmodel;
pub mod logger;
mod models;
mod bridge_observability;
mod observability;
mod rootqml;
mod single_instance;
mod store;
mod system_tray;
mod task_runner;
mod theme;
mod updater;
mod window;
mod window_pages;

// Android 探针状态机：随 cxx-qt staticlib 导出 prism_app_main（C++ 包装器
// prism_host_android_main.cpp 调用）。模块在 Android 之外不编译，Windows
// 链接不找 android.lib。
// Android probe state machine: exported through the cxx-qt staticlib as
// prism_app_main (called by the C++ wrapper prism_host_android_main.cpp).
// The module is not compiled off Android, so Windows linking never looks for
// android.lib.
#[cfg(target_os = "android")]
mod android_probe;

// iOS 模拟器探针的检查状态机（Qt 半边 ios_probe/main.cpp 经 C 桥驱动）。
// 只编进 iOS 目标的 lib：staticlib 产物含全部探针符号，产品库
// （Windows/Linux/Android）不带探针导出符号。
// Check state machine of the iOS simulator probe (the Qt half
// ios_probe/main.cpp drives it through the C bridge). Compiled into the lib
// for the iOS target only: the staticlib carries every probe symbol while
// product libraries (Windows/Linux/Android) carry no probe exports.
#[cfg(target_os = "ios")]
mod ios_probe;

#[cfg(feature = "selfcheck")]
mod selfcheck_icons;

pub use app::{quit, App};
pub use config::ConfigManager;
pub use listmodel::{CellValue, ListModel, ListModelBackend};
// Reentrancy exercise path for self-check examples: lets an example register
// a backend whose own callbacks mutate too, exercising the documented
// BorrowMutError degradation that App::register_list_model does not expose.
// 自检示例的重入演练入口：允许注册自身回调内再变更的后端，演练已记载的
// BorrowMutError 降级——App::register_list_model 不暴露该路径。
pub use listmodel::ListModelEntry;
pub use icon::Icon;
pub use models::{DbRouter, ModelRow, SqlListModel, SqlRouterCallback, TableListModel};
pub use single_instance::{
    ActivateRequestedCallback, SecondInstanceCallback, SingleInstance,
};
pub use store::{
    BatchGuard, GlobalWatchCallback, Store, StoreBinding, StoreValue, WatchCallback,
    WatchGuard,
};
pub use store_qml::ffi_store_qml::StoreQmlFacade;
pub use system_tray::{
    AboutToShowCallback, ActionTriggeredCallback, MessageClickedCallback, MessageIcon,
    StorePropValue, SystemTray, TrayActionOptions, TrayActivatedCallback, TraySubmenuItem,
};
pub use task_runner::{
    run_in_pool, run_in_thread, shutdown_tasks, set_max_thread_count, submit, ShutdownReport,
    SubmitPolicy, TaskBackend, TaskFailure, TaskHandle, TaskOutcome, TaskState,
    TASK_EXIT_GUARD_TIMEOUT_MS,
};
#[cfg(feature = "selfcheck")]
pub use task_runner::{run_in_pool_with_keepalive, run_in_thread_with_keepalive, submit_with_keepalive};
pub use updater::{
    CheckFailedCallback, DownloadFailedCallback, DownloadFinishedCallback,
    DownloadProgressCallback, UpToDateCallback, UpdateAvailableCallback, Updater,
};
pub use callbacks::{
    BottomClickedCallback, CaptionActionCallback, CloseEvent, ClosingCallback,
    CurrentPageChangedCallback, PauseCallback, ResumeCallback,
};
pub use observability::{
    collected_warnings, current_log_level, diagnostic_snapshot,
    install_crash_reporter, install_panic_hook, install_qml_warning_listener,
    set_log_level, CrashInstall, CrashOptions, QmlListener, QmlMessage,
    QmlSeverity,
};
// Doc-hidden and selfcheck-gated: the integration-test child prints the hook
// report verbatim; neither item belongs to the documented public surface.
// doc 隐藏且受 selfcheck 门控：集成测试子进程原样打印 hook 报告；两项都
// 不属于文档化公开面。
#[cfg(feature = "selfcheck")]
#[doc(hidden)]
pub use observability::{panic_event_text, panic_report_preview};
pub use rootqml::{QmlObject, QuickWindowControl};
pub use theme::{Skin, Theme};
pub use window::{
    NavPosition, OverlaySource, QueuedPageCreationState, Window, WindowType,
};

/// Test counters shared with the C++ self-check. Only available with the
/// `selfcheck` feature; downstream code gets no raw FFI access.
/// 与 C++ 自检共用的测试计数器。仅在 `selfcheck` feature 下可用；下游代码
/// 拿不到任何原始 FFI 访问入口。
#[cfg(feature = "selfcheck")]
pub mod selfcheck {
    /// Record one callback hit for the C++ self-check counters.
    /// 记录一次回调命中，供 C++ 自检计数。
    pub fn callback_hit(kind: i32, value: i32) {
        crate::bridge_services::ffi_services::prism_host_callback_hit(kind, value);
    }

    /// Number of Qt/QML warnings the C++ self-check has observed.
    /// C++ 自检观察到的 Qt/QML 告警数。
    pub fn warning_count() -> i32 {
        crate::bridge_services::ffi_services::prism_host_warning_count()
    }

    /// Create the 1000-row SQLite probe database used by R4-C checks.
    /// 创建 R4-C 检查使用的 1000 行 SQLite 探针数据库。
    pub fn create_model_probe_database(path: &str) -> bool {
        crate::bridge_services::ffi_services::prism_host_create_model_probe_database(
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
        crate::bridge_services::ffi_services::prism_host_create_router_shard_database(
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
        crate::bridge_services::ffi_services::prism_host_set_warning_phase(phase);
    }

    /// Install the counting Qt message handler and point its warning log at
    /// `artifact_dir`. Used by the Rust gallery example's smoke mode to check
    /// for QML/Qt warnings during page navigation.
    /// 安装计数版 Qt 消息处理器，并把告警日志指向 `artifact_dir`。Rust 画廊
    /// 示例的冒烟模式用它检查页面遍历期间的 QML/Qt 告警。
    pub fn install_warning_handler(artifact_dir: &str) {
        crate::bridge_services::ffi_services::prism_host_gallery_install_warning_handler(&cxx_qt_lib::QString::from(
            artifact_dir,
        ));
    }

    /// Register the compiled gallery resources (`examples/resources/gallery.rcc`,
    /// the `qrc:/image/...` files the Carousel/Avatar/Label pages load), the
    /// same registration the Python host performs. Returns false when the
    /// resource file is missing.
    /// 注册编译后的画廊资源（`examples/resources/gallery.rcc`，轮播/头像/
    /// 标签页加载的 `qrc:/image/...`），与 Python 宿主的注册相同。资源文件
    /// 缺失时返回 false。
    pub fn register_gallery_resources(rcc_path: &str) -> bool {
        crate::bridge_services::ffi_services::prism_host_gallery_register_resources(&cxx_qt_lib::QString::from(rcc_path))
    }

    /// Release every registered task-pool shim entry, reclaiming each
    /// payload through its registered drop function (test support).
    /// 释放全部已注册的任务池 shim 条目，经各自登记的回收函数回收每份 payload
    /// （测试支持）。
    pub fn drop_all_task_entries() {
        crate::task_runner::clear_task_entries_for_tests();
    }

    /// Size of the shim-side control block table (test support): one entry
    /// per submitted task, removed once the last handle drops and completions
    /// drain through the natural path.
    /// shim 侧控制块表的大小（测试支持）：每任务一条，最后一个句柄析构且完成
    /// 通知经自然路径排空后移除。
    pub fn task_control_count() -> i32 {
        crate::task_runner::task_control_count_for_tests()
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
        crate::bridge_updater::ffi_updater::prism_host_selfcheck_install_browser_handler()
    }

    /// Unregister and destroy the test-only URL handler. Must be called before
    /// the probe exits; Qt requires unsetting a handler before destroying it.
    /// 注销并销毁仅测试使用的 URL 处理器；必须在探针退出前调用，Qt 要求销毁
    /// 处理器前先注销。
    pub fn uninstall_browser_handler() {
        crate::bridge_updater::ffi_updater::prism_host_selfcheck_uninstall_browser_handler();
    }

    /// URL captured by the test-only handler; empty when none was received.
    /// 仅测试处理器捕获到的 URL；未收到时为空。
    pub fn captured_browser_url() -> String {
        crate::bridge_updater::ffi_updater::prism_host_selfcheck_captured_browser_url().to_string()
    }

    /// Number of `openUrl` calls the test-only handler received.
    /// 仅测试处理器收到的 `openUrl` 调用次数。
    pub fn browser_handler_invocations() -> i32 {
        crate::bridge_updater::ffi_updater::prism_host_selfcheck_browser_handler_invocations()
    }

    /// Whether the test-only URL handler is currently installed.
    /// 仅测试 URL 处理器当前是否已安装。
    pub fn browser_handler_installed() -> bool {
        crate::bridge_updater::ffi_updater::prism_host_selfcheck_browser_handler_installed()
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
            crate::bridge_updater::ffi_updater::prism_updater_run_installer_and_quit(
                std::pin::Pin::new_unchecked(
                    &mut *(updater_handle
                        as *mut crate::bridge_updater::ffi_updater::Updater),
                ),
                &cxx_qt_lib::QString::from(installer_path),
                &cxx_qt_lib::QString::from(silent_args),
            )
        }
    }
}
