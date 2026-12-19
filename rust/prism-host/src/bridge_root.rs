// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Second cxx-qt bridge carrying the application-root-QML, value-typed
//! context-property, app-window-control and QApplication-level declarations.
//! Split from `bridge.rs` so both files stay under the 700-line hard limit.
//! Its functions take the prism::App as a raw address (usize): generating a
//! second UniquePtr<prism::App> in this module would duplicate cxx's
//! unique_ptr runtime symbols at link time (LNK2005), so the App reference
//! crosses the boundary by address instead. The shim receives it as
//! `const std::unique_ptr<prism::App> *`.
//! 第二个 cxx-qt 桥接，承载应用根 QML、值类型上下文属性、自定义根窗口控制与
//! QApplication 级声明。从 `bridge.rs` 拆出使两个文件都低于 700 行硬上限。其
//! 函数以裸地址（usize）传 prism::App：本模块若再生成一份
//! UniquePtr<prism::App>，链接期会与 bridge 的 cxx unique_ptr 运行时符号重复
//! （LNK2005），因此 App 引用改以地址过界。shim 按
//! `const std::unique_ptr<prism::App> *` 接收。

#[cxx_qt::bridge]
pub(crate) mod ffi_root {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        include!("cxx-qt-lib/qvariant.h");
        // Declaration source for prism_app_register_list_model.
        // prism_app_register_list_model 的声明来源。
        include!("list_model_backend.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant =
            cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;

        // Each bridge module generates its own C++ translation unit, so every
        // opaque type a declaration in this module references must be
        // declared here too (the same headers as bridge.rs).
        // 每个桥接模块生成自己的 C++ 翻译单元，因此本模块声明引用的每个透明类型
        // 都必须在此声明（与 bridge.rs 相同的头文件）。
        include!("cxx-qt-lib/core/qmap/qmap_QString_QVariant.h");
        type QMapPair_QString_QVariant = cxx_qt_lib::QMapPair_QString_QVariant;

        include!("prism/Window.h");
        #[namespace = "prism"]
        type Window;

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

        // Application-owned root QML and its handle-based control group.
        // 应用根 QML 及其基于句柄的控制组。
        fn prism_app_load_root(app: usize, url: &QString) -> bool;
        fn prism_app_child_at_id(parent: usize, index: i32) -> usize;
        // One meta-object call with an optional single QVariant argument. A
        // QVariant argument matches any single-argument QML method; an absent
        // one invokes the no-argument form. Returns whether the method was
        // found and invoked.
        // 零个或一个 QVariant 参数的元对象调用。QVariant 参数匹配任意单参数
        // QML 方法；缺省时调用无参形式。返回方法是否被找到并调用。
        unsafe fn prism_object_is_alive(handle: usize) -> bool;
        fn prism_object_object_name(handle: usize) -> QString;
        fn prism_app_root_handle(app: usize) -> usize;
        fn prism_handles_set_app_alive(alive: bool);
        fn prism_handles_clear();
        // Self-check only: deliver pending DeferredDelete events. Gated on
        // the same feature as the C++ definition (PRISM_HOST_SELFCHECK is
        // defined for the crate's C++ side exactly when this cfg is on).
        // 仅自检使用：投递挂起的 DeferredDelete 事件。与 C++ 定义同门控
        // （crate C++ 一侧恰在本 cfg 开启时定义 PRISM_HOST_SELFCHECK）。
        #[cfg(feature = "selfcheck")]
        fn prism_selfcheck_flush_deferred_delete();

        // iOS 探针解析器是纯 C ABI（shim 中的 extern "C"），不是 bridge 函数；
        // 以下方 extern 块声明，避免生成的 bridge 寻找 cxxbridge 符号。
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
        // Generic list-model registration (C++ side declared in
        // list_model_backend.h); app address is the unique_ptr-field usize,
        // matching the R5 context-property entries.
        // 通用列表模型注册（C++ 侧在 list_model_backend.h 声明）；app 地址
        // 是与 R5 上下文属性条目相同的 unique_ptr 字段 usize。
        unsafe fn prism_app_register_list_model(
            app: usize,
            name: &QString,
            handle: usize,
        ) -> bool;

        fn prism_app_register_context_string(
            app: usize,
            name: &QString,
            value: &QString,
        ) -> bool;
        fn prism_app_register_context_bool(
            app: usize,
            name: &QString,
            value: bool,
        ) -> bool;
        fn prism_app_register_context_int(
            app: usize,
            name: &QString,
            value: i32,
        ) -> bool;
        fn prism_app_register_context_real(
            app: usize,
            name: &QString,
            value: f64,
        ) -> bool;
        fn prism_app_register_context_string_list(
            app: usize,
            name: &QString,
            values: &QStringList,
        ) -> bool;
        fn prism_app_register_context_map(
            app: usize,
            name: &QString,
            values: &QMap_QString_QVariant,
        ) -> bool;
        fn prism_app_context_string(app: usize, name: &QString) -> QString;
        fn prism_app_context_bool(app: usize, name: &QString) -> bool;
        fn prism_app_context_int(app: usize, name: &QString) -> i32;
        fn prism_app_context_real(app: usize, name: &QString) -> f64;
        fn prism_app_context_string_list(
            app: usize,
            name: &QString,
        ) -> QStringList;
        fn prism_app_context_map(
            app: usize,
            name: &QString,
        ) -> QMap_QString_QVariant;

        // Window-control group over an app-owned root window handle. Every
        // function takes/returns plain values — the shim resolves the
        // QQuickWindow below the handle itself.
        // 自定义根窗口句柄上的窗口控制组。所有函数只收发普通值——shim 自行在
        // 句柄之下解析 QQuickWindow。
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

        // Host-shell window extensions mirroring the Python Window API. Every
        // function takes plain values; the shim resolves object handles through
        // its handle table and dead handles fail observably.
        // 镜像 Python Window API 的宿主外壳窗口扩展。所有函数只收发普通值；
        // shim 经其句柄表解析对象句柄，失效句柄可观测地失败。
        #[allow(dead_code)]
        fn prism_window_shell_object(handle: usize) -> usize;
        fn prism_window_set_language(handle: usize, language: &QString) -> bool;
        fn prism_window_show_splash(handle: usize);
        fn prism_window_set_parent_item(
            child: usize,
            parent: usize,
        ) -> bool;
        fn prism_window_content_item(window_handle: usize) -> usize;
        // Handle id of the most recently load()-ed root object, or 0 when the
        // engine has none; used by Window::add_overlay for the URL form.
        // 最近一次经 load() 加载的根对象的句柄 id；引擎没有时为 0。供
        // Window::add_overlay 的 URL 形式使用。
        fn prism_app_last_root_handle(app: usize) -> usize;

        // QApplication-level values.
        // QApplication 级取值。
        fn prism_qapp_application_name() -> QString;
        fn prism_qapp_application_version() -> QString;
        fn prism_qapp_organization_name() -> QString;
        fn prism_qapp_application_display_name() -> QString;
        fn prism_qapp_process_events();
        fn prism_qapp_set_application_name(name: &QString);
        fn prism_qapp_set_application_version(version: &QString);
        fn prism_qapp_set_organization_name(name: &QString);
        fn prism_qapp_set_application_display_name(name: &QString);

        // ==================== 后台任务池 Background task pool ====================
        // Declarations over the task-pool shims (shim_task_runner.cpp). Every
        // function re-resolves its task by u64 id on each call; the typed
        // result never crosses this boundary (phase-3 decision ①). The
        // trampoline is a plain C function pointer stored by the shim.
        // 任务池 shim（shim_task_runner.cpp）之上的声明。每个函数在每次调用时
        // 按 u64 id 重解析任务；类型化结果不过此边界（阶段 3 决策①）。跳板是
        // shim 存储的普通 C 函数指针。
        // The payload and trampoline cross as raw addresses: cxx bridges
        // plain integers verbatim, and the shim reinterprets them back into
        // pointers on its side (same pattern as the App address above).
        // payload 与跳板以裸地址过界：cxx 原样传递普通整数，shim 在其一侧把
        // 它们解释回指针（与上方 App 地址同一模式）。
        include!("shim_task_runner.h");

        #[namespace = "prism_shim"]
        unsafe fn prism_task_create(
            id: u64,
            kind: i32,
            priority: i32,
            payload: usize,
            trampoline: usize,
            drop_payload: usize,
        );

        #[namespace = "prism_shim"]
        fn prism_task_submit(id: u64, policy: i32) -> bool;

        #[namespace = "prism_shim"]
        fn prism_task_report_progress(id: u64, value: &QString);

        #[namespace = "prism_shim"]
        fn prism_task_cancel(id: u64) -> bool;

        #[namespace = "prism_shim"]
        fn prism_task_cancel_requested(id: u64) -> bool;

        #[namespace = "prism_shim"]
        fn prism_task_state(id: u64) -> i32;

        #[namespace = "prism_shim"]
        fn prism_task_failure_text(id: u64) -> QString;

        #[namespace = "prism_shim"]
        fn prism_task_progress_text(id: u64, out_has_value: &mut bool) -> QString;

        #[namespace = "prism_shim"]
        fn prism_task_wait_backend(id: u64, timeout_ms: i32) -> bool;

        #[namespace = "prism_shim"]
        fn prism_task_set_max_thread_count(count: i32);

        #[namespace = "prism_shim"]
        fn prism_task_shutdown(
            timeout_ms: i32,
            out_requested: &mut i32,
            out_stopped: &mut i32,
            out_pending: &mut i32,
        );

        #[namespace = "prism_shim"]
        fn prism_task_post_wakeup();

        #[namespace = "prism_shim"]
        fn prism_task_drop_entry(id: u64);

        #[namespace = "prism_shim"]
        fn prism_task_release_handle(id: u64);

        // Selfcheck-only: probes assert the control table drains to zero.
        // Gated like the other test-support entries so product builds
        // (Android/WASM) never see it unused.
        // 仅自检使用：探针断言控制块表排空归零。与其他测试支持条目同门控，
        // 使产品构建（Android/WASM）不会见到它未被使用。
        #[cfg(feature = "selfcheck")]
        #[namespace = "prism_shim"]
        fn prism_task_control_count() -> i32;

        #[namespace = "prism_shim"]
        fn prism_task_clear_entries();
    }
}

// Plain-C handle resolver for the iOS probe executable (declared extern "C"
// in shim_rootqml.cpp). Outside the bridge: the cxx bridge would otherwise
// emit a cxxbridge symbol that nothing defines for this entry.
// 供 iOS 探针可执行体使用的纯 C 句柄解析器（shim_rootqml.cpp 中以 extern "C"
// 声明）。位于 bridge 之外：否则 cxx bridge 会为此条目生成无人定义的
// cxxbridge 符号。
#[cfg(feature = "ios-probe")]
pub(crate) mod host_probe_ffi {
    use super::ffi_root::QObject;

    extern "C" {
        pub(crate) fn prism_host_resolve_object(handle: usize) -> *const QObject;
    }
}