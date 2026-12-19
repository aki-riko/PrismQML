// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Private cxx-qt bridge for the typed Rust host API. Moved out of `lib.rs`
//! to keep every source file under the 700-line hard limit.
//! 类型化 Rust 宿主 API 的私有 cxx-qt 桥接。从 `lib.rs` 拆出，使每个源文件
//! 保持在 700 行硬上限以内。


#[cxx_qt::bridge]
pub(crate) mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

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
        // The Updater surface lives in bridge_updater.rs (line-limit split),
        // but this module keeps declaring the same C++ types so every typed
        // facade here and there refers to one Rust type per name.
        // Updater 接口面位于 bridge_updater.rs（行数上限拆分），但本模块仍声明
        // 同一组 C++ 类型，使此处与彼处的类型化门面按名称指向同一 Rust 类型。

        include!("prism/DataModels.h");
        #[namespace = "prism"]
        type TableListModel;

        include!("prism/SqlListModel.h");
        #[namespace = "prism"]
        type SqlListModel;

        fn prism_app_new(
            import_path: &QString,
            config_path: &QString,
            persist: bool,
            has_persist: bool,
        ) -> UniquePtr<App>;

        fn prism_app_create_window(app: Pin<&mut App>, kind: i32) -> usize;

        fn prism_app_exec(app: Pin<&mut App>) -> i32;

        fn prism_app_pump_events(app: &UniquePtr<App>, timeout_ms: i32);

        // Dual-slot entry hook (stage-2 parity): redirects to the
        // installer-selected A/B slot on Windows before the App is built.
        // Implemented in prism_host_shim.cpp over prism::update_slots. Gated to
        // Windows because the only caller (App::new) is Windows-only, and unused
        // foreign functions fail the crate's dead_code gate elsewhere.
        // `arguments` are forwarded to the target slot process (Python's
        // sys.argv[1:]); `slotRedirectEnabled` mirrors Python's
        // `auto_update_slot_redirect`, defaulting to enabled.
        // 双槽入口钩子（阶段 2 对齐）：在构造 App 之前切换到安装器选定的
        // A/B 槽。实现位于 prism_host_shim.cpp，构建在 prism::update_slots
        // 之上。仅在 Windows 声明，因为唯一调用方（App::new）只在 Windows 生效；
        // 其它平台上未使用的外来函数会被死代码门禁判为错误。
        // `arguments` 转发给目标槽进程（Python 的 sys.argv[1:]）；
        // `slotRedirectEnabled` 镜像 Python 的 `auto_update_slot_redirect`，默认开启。
        #[cfg(windows)]
        fn prism_app_redirect_to_active_update_slot(
            arguments: &QStringList,
            slot_redirect_enabled: bool,
        ) -> bool;

        // Handle-table forms (see bridge_root's QmlObject section): these
        // return monotonically increasing ids, never raw addresses.
        // 句柄表形式（见 bridge_root 的 QmlObject 一节）：返回单调递增 id，
        // 绝不返回裸地址。
        fn prism_app_find_item(app: &UniquePtr<App>, name: &QString) -> usize;

        fn prism_app_item_property_bool(
            app: &UniquePtr<App>,
            handle: usize,
            prop: &QString,
        ) -> bool;

        fn prism_app_root_object(app: &UniquePtr<App>) -> usize;

        // (prism_app_object_name moved to bridge_root's handle form.)
        // （prism_app_object_name 已移至 bridge_root 的句柄形式。）

        unsafe fn prism_app_register_object(
            app: Pin<&mut App>,
            name: &QString,
            object: Pin<&mut QObject>,
        ) -> bool;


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

        include!("list_model_backend.h");

        // (The application-root-QML / context-property / window-control /
        // QApplication declarations live in bridge_root.rs; each cxx-qt
        // bridge module gets its own C++ translation unit.)
        // （应用根 QML / 上下文属性 / 窗口控制 / QApplication 声明位于
        // bridge_root.rs；每个 cxx-qt 桥接模块各自生成一个 C++ 翻译单元。）
        fn prism_window_set_title(window: Pin<&mut Window>, title: &QString);
        fn prism_window_resize(window: Pin<&mut Window>, width: i32, height: i32);
        fn prism_window_set_splash(
            window: Pin<&mut Window>,
            enabled: bool,
            icon: &QString,
            title: &QString,
            subtitle: &QString,
        );
        fn prism_window_set_splash_enabled(window: Pin<&mut Window>, enabled: bool);
        // Distinctly named because bridge_root.rs already declares a
        // prism_window_show_splash taking an object handle: both modules merge
        // into one C++ translation unit, where cxx generates one bridge symbol
        // per name (CI LNK2005 on the first push of this pair).
        // 名字刻意不同：bridge_root.rs 已有一个收对象句柄的同名
        // prism_window_show_splash。两个桥接模块合并进同一 C++ 翻译单元，cxx 按
        // 名字生成单一 bridge 符号（这条推送首次 CI 即报 LNK2005）。
        fn prism_window_configure_splash(
            window: Pin<&mut Window>,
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

        fn prism_window_ensure_page(window: Pin<&mut Window>, index: i32) -> bool;
        fn prism_window_has_page(window: Pin<&mut Window>, index: i32) -> bool;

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

        // 托盘 / Store / SingleInstance / 日志声明位于 bridge_services.rs；
        // cxx 把 crate 内所有桥接模块合并进同一个 C++ 翻译单元。
        // The tray / Store / SingleInstance / logger declarations live in
        // bridge_services.rs; cxx merges every bridge module of a crate into
        // one C++ translation unit.
        fn prism_quit();
    }
}
