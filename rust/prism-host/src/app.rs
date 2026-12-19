// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! App facade over `prism::App`.
//! `prism::App` 的类型化 App 门面。

use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use cxx::UniquePtr;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::QString;

use crate::ffi;
use crate::listmodel_ffi;
use crate::models::{SqlListModel, TableListModel};
use crate::rootqml::QmlObject;
use crate::system_tray::SystemTray;
use crate::updater::Updater;
use crate::window::{Window, WindowType};

/// `prism::App` may only be constructed once per process; a second call would
/// hit prism's internal qFatal.
/// `prism::App` 每进程只能构造一次；第二次会触发 prism 内部的 qFatal。
static APP_CREATED: AtomicBool = AtomicBool::new(false);

/// Typed facade over `prism::App`. It owns the Qt application, QML engine, and
/// every window created from it.
/// `prism::App` 的类型化门面；Qt 应用、QML 引擎和所有窗口都由它持有。
///
/// `App` is neither `Send` nor `Sync`: Qt GUI objects must stay on the thread
/// that created them.
/// `App` 既不是 `Send` 也不是 `Sync`：Qt GUI 对象必须留在创建它的线程上。
///
/// ```compile_fail,E0505
/// use prismqml::{App, WindowType};
///
/// let mut app = App::new(None, None, None, None).unwrap();
/// let mut window = app.create_window(WindowType::Bar);
/// drop(app);
/// window.show();
/// ```
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::App>();
/// ```
pub struct App {
    pub(crate) inner: UniquePtr<ffi::App>,
    // Rc is !Send + !Sync, so App can never cross a thread boundary.
    // Rc 是 !Send + !Sync，保证 App 永远不能跨线程移动。
    _not_send_sync: PhantomData<Rc<()>>,
}

// Each bridge module declares its own opaque type per C++ class, so the base
// module's App/Window and bridge_services' are distinct repr(transparent) ZSTs
// over one C++ object. Moved declarations take the services-side type, so a
// caller holding the base handle bridges with transmute (same convention as
// store.rs's Store against store_qml's module).
// 每个桥接模块为同一 C++ 类各得一份不透明类型，因此基础模块与 bridge_services
// 的 App/Window 是覆盖同一 C++ 对象的互不相同的 repr(transparent) 零大小类型。
// 已迁出的声明取服务侧类型，故持基础句柄的调用方用 transmute 转接（与 store.rs
// 对 store_qml 模块处理 Store 的惯例相同）。
/// Re-borrow this App as the services module's opaque type.
/// 把本 App 重新借为服务模块的不透明类型。
pub(crate) fn svc_app_ref<'a>(
    mut app: Pin<&'a mut ffi::App>,
) -> Pin<&'a mut crate::bridge_services::ffi_services::App> {
    // Pin<T> does not implement DerefMut here (opaque types are PhantomPinned),
    // so read the pointer out of the Pin instead of dereferencing it.
    // 此处 Pin<T> 未实现 DerefMut（不透明类型为 PhantomPinned），故从 Pin
    // 中取出指针而不解引用。
    let raw: *mut ffi::App = unsafe { app.as_mut().get_unchecked_mut() };
    unsafe { Pin::new_unchecked(&mut *(raw as *mut crate::bridge_services::ffi_services::App)) }
}

/// Re-borrow a Window handle as the services module's opaque type.
/// 把 Window 句柄重新借为服务模块的不透明类型。
pub(crate) fn svc_window_ref<'a>(
    mut window: Pin<&'a mut ffi::Window>,
) -> Pin<&'a mut crate::bridge_services::ffi_services::Window> {
    let raw: *mut ffi::Window = unsafe { window.as_mut().get_unchecked_mut() };
    unsafe { Pin::new_unchecked(&mut *(raw as *mut crate::bridge_services::ffi_services::Window)) }
}

impl App {
    /// Create the prism application. `import_path` empty lets prism resolve the
    /// QML module directory from its compiled-in default (a source-tree
    /// absolute path, so the binary only runs on the build machine).
    /// `auto_update_slot_redirect` mirrors Python's constructor parameter of the
    /// same name (window/app.py) and defaults to enabled.
    /// 创建 prism 应用；`import_path` 为空时由 prism 使用编译期默认值解析 QML
    /// 目录（源码树绝对路径，因此产物只能在构建机上运行）。
    /// `auto_update_slot_redirect` 镜像 Python 的同名构造参数
    /// （window/app.py），默认开启。
    pub fn new(
        import_path: Option<&str>,
        config_path: Option<&str>,
        persist_appearance: Option<bool>,
        auto_update_slot_redirect: Option<bool>,
    ) -> Result<Self, String> {
        // Dual-slot entry hook, mirroring Python's App auto_update_slot_redirect
        // (window/app.py): when the running executable sits in one A/B slot and
        // the installer selected another, start that slot's executable and report
        // it so the caller exits instead of running the app. The check runs
        // before prism::App exists — exactly where Python performs it, ahead of
        // QApplication — so a redirect leaves no constructed-but-abandoned App
        // behind and returns the error before any Qt object is built.
        // 双槽入口钩子，镜像 Python 的 App auto_update_slot_redirect
        // （window/app.py）：运行中的可执行文件位于某个 A/B 槽且安装器选定另一槽
        // 时，启动那个槽的可执行文件并上报，调用方据此退出而不启动应用。检查跑在
        // prism::App 之前——正是 Python 做这件事的位置（早于 QApplication）——
        // 因此切换不会留下一个已构造却被弃用的 App，错误值在任何 Qt 对象建立之前
        // 就返回。
        #[cfg(windows)]
        if auto_update_slot_redirect.unwrap_or(true) {
            // Python forwards sys.argv[1:] verbatim; the Rust host reads the same
            // process arguments. Dropping them would change behaviour for
            // launches whose arguments carry meaning (e.g. open-with file paths).
            // Python 原样转发 sys.argv[1:]；Rust 宿主读同一份进程参数。丢掉它们
            // 会改变那些参数本身有意义（例如"用某程序打开"的文件路径）的启动行为。
            let forwarded: cxx_qt_lib::QStringList = std::env::args()
                .skip(1)
                .map(|argument| QString::from(argument))
                .collect();
            if ffi::prism_app_redirect_to_active_update_slot(&forwarded, true) {
                return Err("prism::App deferred to the update slot".to_owned());
            }
        }
        // The rule lives in the C++ library and only compiles there on Windows;
        // other platforms keep the parameter for signature parity with Python.
        // 规则本体只在 Windows 上编进 C++ 库；其它平台保留该参数以与 Python 的
        // 签名保持一致。
        #[cfg(not(windows))]
        let _ = auto_update_slot_redirect;

        if APP_CREATED.swap(true, Ordering::SeqCst) {
            return Err("prism::App can only be constructed once per process".to_owned());
        }

        let inner = ffi::prism_app_new(
            &QString::from(import_path.unwrap_or("")),
            &QString::from(config_path.unwrap_or("")),
            persist_appearance.unwrap_or(false),
            persist_appearance.is_some(),
        );
        if inner.is_null() {
            APP_CREATED.store(false, Ordering::SeqCst);
            return Err("prism::App construction failed".to_owned());
        }

        let app = Self {
            inner,
            _not_send_sync: PhantomData,
        };
        // The handle table must know this App is alive before any QmlObject
        // can resolve through it.
        // 句柄表必须在本 App 存活时被通知，任何 QmlObject 才能经它解析。
        crate::rootqml::mark_app_handles_alive(&app);
        Ok(app)
    }

    /// Whether one installer-strategy string belongs to the shared C++
    /// accepted set (`"in_place"` or `"dual_slot"`). The rule lives in
    /// `prism::Updater`; this only forwards it, so no updater instance is
    /// needed.
    /// 一个安装策略字符串是否属于共享的 C++ 接受集合（`"in_place"` 或
    /// `"dual_slot"`）。规则本体在 `prism::Updater`；这里只做转发，无需更新器
    /// 实例。
    pub fn validate_install_strategy(strategy: &str) -> bool {
        // 校验规则是 C++ 侧共享自由函数，只读策略字符串 (the rule is a shared
        // C++ free function reading nothing but the strategy string).
        crate::bridge_updater::ffi_updater::prism_updater_install_strategy(
            &QString::from(strategy),
        )
    }

    /// Create a window owned by this App. The returned handle borrows the App,
    /// so it cannot outlive it or cross a thread boundary.
    /// 创建由 App 持有的窗口；返回句柄借用 App，因此不会比 App 活得更久，
    /// 也不能跨线程。
    pub fn create_window<'a>(&'a mut self, kind: WindowType) -> Window<'a> {
        let ptr = ffi::prism_app_create_window(self.inner.pin_mut(), kind as i32);
        Window::new(self, ptr)
    }

    /// Create a system tray icon owned by this App. The returned handle borrows
    /// the App and cannot outlive it.
    /// 创建由 App 拥有的托盘图标；返回句柄借用 App，不能比 App 活得久。
    ///
    /// ```compile_fail,E0505
    /// let mut app = prismqml::App::new(None, None, None, None).unwrap();
    /// let tray = app.create_system_tray_icon("", "", true);
    /// drop(app);
    /// tray.show();
    /// ```
    pub fn create_system_tray_icon<'a>(
        &'a mut self,
        icon: &str,
        tooltip: &str,
        menu_on_left_click: bool,
    ) -> SystemTray<'a> {
        let ptr = crate::bridge_services::ffi_services::prism_app_create_system_tray(
            svc_app_ref(self.inner.pin_mut()),
            &QString::from(icon),
            &QString::from(tooltip),
            menu_on_left_click,
        );
        SystemTray::new(self, ptr)
    }

    /// Create the updater owned by this App and inject it as the `appUpdater`
    /// QML context property. Returns `None` when the QML engine is missing.
    /// 创建由 App 拥有的更新器并注入 `appUpdater` QML 上下文属性；引擎缺失时
    /// 返回 `None`。
    ///
    /// ```compile_fail,E0505
    /// let mut app = prismqml::App::new(None, None, None, None).unwrap();
    /// let updater = app.enable_auto_update("owner/name", "1.0.0", "Setup").unwrap();
    /// drop(app);
    /// updater.check_for_update();
    /// ```
    pub fn enable_auto_update<'a>(
        &'a mut self,
        repo: &str,
        current_version: &str,
        asset_keyword: &str,
    ) -> Option<Updater<'a>> {
        self.enable_auto_update_with_strategy(repo, current_version, asset_keyword, "in_place")
    }

    /// Like [`App::enable_auto_update`] but with an explicit installer
    /// strategy (`"in_place"` or `"dual_slot"`, Python's
    /// `install_strategy` constructor argument). An invalid value yields
    /// `None`, mirroring Python's ValueError at construction. The C++
    /// `prism::Updater` owns the strategy from here on: it backs
    /// [`Updater::install_strategy`] and
    /// [`Updater::stage_installer_for_next_launch`], whose dual-slot rules
    /// are shared with the C++ host.
    /// 与 [`App::enable_auto_update`] 相同，但显式指定安装策略
    /// （`"in_place"` 或 `"dual_slot"`，即 Python 的 `install_strategy` 构造
    /// 参数）。非法值返回 `None`，镜像 Python 构造时的 ValueError。此后策略
    /// 归 C++ 的 `prism::Updater` 所有：支撑 [`Updater::install_strategy`] 与
    /// [`Updater::stage_installer_for_next_launch`]，其双槽规则与 C++ 宿主共用。
    pub fn enable_auto_update_with_strategy<'a>(
        &'a mut self,
        repo: &str,
        current_version: &str,
        asset_keyword: &str,
        install_strategy: &str,
    ) -> Option<Updater<'a>> {
        // Create the underlying updater first so the shared C++ validator can
        // run on it, then apply the requested strategy (invalid values fall
        // back to "in_place" there, matching Python's ValueError split).
        // 先创建底层更新器，让共享的 C++ 校验器在它上面运行，再套用请求的策略
        // （非法值在那边回退为 "in_place"，对应 Python 的 ValueError 划分）。
        // Safety: the pointer is owned by this App (unique_ptr) and the handle
        // borrows the App for its whole lifetime.
        // 安全性：指针由本 App 的 unique_ptr 持有，句柄在其整个生命周期内借用
        // 着 App。
        let ptr = unsafe {
            crate::bridge_updater::ffi_updater::prism_app_enable_auto_update(
                crate::rootqml::app_address(self),
                &QString::from(repo),
                &QString::from(current_version),
                &QString::from(asset_keyword),
            )
        };
        if ptr.is_null() {
            return None;
        }
        let updater_ptr = ptr as usize;
        let strategy_is_valid =
            crate::bridge_updater::ffi_updater::prism_updater_install_strategy(
                &QString::from(install_strategy),
            );
        if !strategy_is_valid {
            return None;
        }
        // Hand the validated strategy over before returning the handle; from
        // here the C++ updater owns it.
        // 在交回句柄前把已校验的策略写过去；此后归 C++ 更新器所有。
        Some(Updater::new(self, updater_ptr, install_strategy))
    }

    /// Register a table model as a QML context property, transferring ownership
    /// to the QML engine. The handle is consumed, so it cannot be used or
    /// registered twice after this call.
    /// 把表格模型注册为 QML context property，所有权交给 QML 引擎；句柄被消费，
    /// 因此调用后不能再次使用或重复注册。
    ///
    /// ```compile_fail,E0382
    /// let mut app = prismqml::App::new(None, None, None, None).unwrap();
    /// let model = prismqml::TableListModel::new().unwrap();
    /// app.register_table_model("tableModel", model);
    /// let _ = model.count();
    /// ```
    pub fn register_table_model(&mut self, name: &str, model: TableListModel) -> bool {
        let raw = model.into_raw();
        // Safety: `into_raw` released the Rust owner, so the shim is the only
        // owner; it parents the model to the engine (or deletes it on failure).
        // 安全性：`into_raw` 已释放 Rust 所有权，shim 成为唯一所有者；它会把
        // 模型挂到引擎下（失败时删除）。
        unsafe {
            crate::bridge_services::ffi_services::prism_app_register_table_model(
                svc_app_ref(self.inner.pin_mut()),
                &QString::from(name),
                raw,
            )
        }
    }

    /// Register a SQL list model as a QML context property, transferring
    /// ownership to the QML engine. The handle is consumed, so it cannot be
    /// used or registered twice after this call.
    /// 把 SQL 列表模型注册为 QML context property，所有权交给 QML 引擎；句柄被
    /// 消费，因此调用后不能再次使用或重复注册。
    ///
    /// ```compile_fail,E0382
    /// let mut app = prismqml::App::new(None, None, None, None).unwrap();
    /// let model = prismqml::SqlListModel::new().unwrap();
    /// app.register_sql_model("sqlModel", model);
    /// let _ = model.count();
    /// ```
    pub fn register_sql_model(&mut self, name: &str, model: SqlListModel) -> bool {
        let raw = model.into_raw();
        // Safety: same ownership transfer as `register_table_model`.
        // 安全性：与 `register_table_model` 相同的所有权转移。
        unsafe {
            crate::bridge_services::ffi_services::prism_app_register_sql_model(
                svc_app_ref(self.inner.pin_mut()),
                &QString::from(name),
                raw,
            )
        }
    }

    /// Register a generic Rust-driven list model as a QML context property.
    /// The backend is moved into the C++ model; ownership of the QObject
    /// transfers to the engine (same contract as [`Self::register_table_model`]),
    /// but the returned [`crate::ListModel`] handle keeps mutation calls
    /// working for as long as the model lives - a destroyed model makes them
    /// observably fail instead of crashing.
    /// 把通用 Rust 驱动列表模型注册为 QML context property。后端被移入 C++
    /// 模型；QObject 所有权交给引擎（与 [`Self::register_table_model`] 相同
    /// 契约），但返回的 [`crate::ListModel`] 句柄在模型存活期间保持可调用
    /// 变更方法——模型销毁后它们可观测地失败而不是崩溃。
    pub fn register_list_model<B: super::listmodel::ListModelBackend + 'static>(
        &mut self,
        name: &str,
        backend: B,
    ) -> crate::ListModel {
        let callback = super::listmodel::ListModelCallback::new(backend);
        // cxx-qt marks Box-passing entries safe; `id` still resolves through
        // the shim's QPointer-backed table, and the registration re-parents
        // the same object to the engine.
        // cxx-qt 把传 Box 的入口标记为安全函数；`id` 仍经 shim 的 QPointer
        // 句柄表解析，注册把同一对象重新挂到引擎之下。
        let id = listmodel_ffi::prism_list_model_new(Box::new(callback));
        assert!(id != 0, "prism list model creation failed");
        // Safety: the bridge entry reinterprets `app_address` back into its
        // unique_ptr field, exactly like the R5 context-property entries.
        // 安全性：桥接入口把 `app_address` 重新解释回 unique_ptr 字段，与
        // R5 上下文属性条目完全一致。
        let registered = unsafe {
            super::bridge_root::ffi_root::prism_app_register_list_model(
                super::rootqml::app_address(self),
                &cxx_qt_lib::QString::from(name),
                id,
            )
        };
        assert!(registered, "prism list model registration failed");
        super::ListModel::new(id)
    }

    /// Register a caller-defined cxx-qt QObject as a QML context property.
    /// The QML engine takes ownership of the object.
    /// 把调用方自定义的 cxx-qt QObject 注册为 QML context property。
    /// QML 引擎接管对象所有权。
    ///
    /// # Safety
    ///
    /// `object` must be heap-allocated (for example with `new`), must have no
    /// other owner, and must not be freed by the caller after registration.
    /// Ownership transfers to the QML engine, which deletes it when the engine
    /// is destroyed.
    ///
    /// `object` 必须分配在堆上（例如 `new`），没有其他所有者，注册后调用方
    /// 不得再释放它。所有权交给 QML 引擎，引擎析构时删除该对象。
    pub unsafe fn register_object<Q>(&mut self, name: &str, object: Pin<&mut Q>) -> bool
    where
        Q: Upcast<cxx_qt::QObject>,
    {
        let qobject: Pin<&mut cxx_qt::QObject> = object.upcast_pin();
        // Safety: the caller upholds `register_object`'s documented contract;
        // this function only forwards it to the C++ shim.
        // 安全性：调用方满足 `register_object` 的文档契约；本函数只把它转发
        // 给 C++ shim。
        unsafe {
            ffi::prism_app_register_object(
                self.inner.pin_mut(),
                &QString::from(name),
                qobject,
            )
        }
    }

    /// Set the shared application icon for Qt, windows, splash, and trays.
    /// 设置 Qt、窗口、启动画面与托盘的共享应用图标。
    pub fn set_application_icon(&mut self, icon: &str, colored: bool) {
        ffi::prism_app_set_application_icon(
            self.inner.pin_mut(),
            &QString::from(icon),
            colored,
        );
    }

    /// Enter the Qt event loop.
    /// 进入 Qt 事件循环。
    pub fn exec(&mut self) -> i32 {
        self.exec_inner()
    }

    /// Pump pending events for up to `timeout_ms` milliseconds. This drives
    /// deferred page builds and timer callbacks without entering the loop;
    /// the wasm demo uses it to poll for lazily created page objects.
    /// 泵送最多 `timeout_ms` 毫秒的待处理事件。可在不进事件循环的情况下驱动
    /// 延迟建页与定时器回调；wasm 示例用它轮询懒加载的页面对象。
    pub fn pump_events(&self, timeout_ms: i32) {
        ffi::prism_app_pump_events(&self.inner, timeout_ms);
    }

    /// Locate the QQuickItem named `name` below the window content root. The
    /// returned [`QmlObject`] is a handle-table id: it fails observably
    /// (false / empty) after the item or the App is gone, and it cannot be
    /// forged from an address. The wasm demo uses it to verify lazily built
    /// pages.
    /// 定位窗口 content 根之下名为 `name` 的 QQuickItem。返回的
    /// [`QmlObject`] 是句柄表 id：对象或 App 消失后它可观测地失败
    /// （false / 空），且不能由地址伪造。wasm 示例用它验证懒加载页面。
    pub fn find_item(&self, name: &str) -> Option<QmlObject> {
        let id = ffi::prism_app_find_item(&self.inner, &QString::from(name));
        if id == 0 {
            None
        } else {
            Some(QmlObject::new(id))
        }
    }

    /// Read the bool property `prop` of the item handle from `find_item`.
    /// False when the handle is dead or the property is missing.
    /// 读取 `find_item` 句柄的布尔属性 `prop`。句柄失效或属性缺失时为 false。
    pub fn item_property_bool(&self, item: &QmlObject, prop: &str) -> bool {
        ffi::prism_app_item_property_bool(&self.inner, item.id(), &QString::from(prop))
    }

    /// Handle of the first created window's root object, or `None` when no
    /// window has been built yet. The engine's `rootObjects()` cannot serve
    /// this: QQmlApplicationEngine documents it as "only contain objects
    /// loaded via load() or a convenience constructor", while prism::Window
    /// builds its root with QQmlComponent::create(), which never enters that
    /// list (issue B, run 49502999368: root_object was always 0). The shim
    /// walks `App::instance()->windows()` and reads `Window::rootObject()`
    /// instead. The wasm demo uses this to prove the window exists by reading
    /// the root's object name (`mainWindow`).
    /// 首个已创建窗口根对象的裸句柄；尚未建窗时为 0。引擎 rootObjects()
    /// 不能用于此处：QQmlApplicationEngine 文档契约是「只包含经 load() 或
    /// 便捷构造器加载的对象」，而 prism::Window 用 QQmlComponent::create()
    /// 建根，从不进那个列表（问题 B，run 49502999368：root_object 恒为
    /// 0）。shim 改走 App::instance()->windows() 并读 Window::rootObject()。
    /// wasm 示例用它读取根对象名（`mainWindow`）以证明窗口存在。
    pub fn root_object(&self) -> Option<QmlObject> {
        let id = ffi::prism_app_root_object(&self.inner);
        if id == 0 {
            None
        } else {
            Some(QmlObject::new(id))
        }
    }

    /// Register the app pause callback. The closure is owned by prism::App and
    /// dropped when the App is destroyed or replaced.
    /// 注册应用暂停回调；闭包由 prism::App 持有，App 销毁或被替换时释放。
    pub fn on_pause<F>(&mut self, callback: F) -> bool
    where
        F: Fn() + 'static,
    {
        crate::bridge_services::ffi_services::prism_app_set_pause_callback(
            svc_app_ref(self.inner.pin_mut()),
            Box::new(crate::PauseCallback::new(callback)),
        )
    }

    /// Register the app resume callback. The closure is owned by prism::App and
    /// dropped when the App is destroyed or replaced.
    /// 注册应用恢复回调；闭包由 prism::App 持有，App 销毁或被替换时释放。
    pub fn on_resume<F>(&mut self, callback: F) -> bool
    where
        F: Fn() + 'static,
    {
        crate::bridge_services::ffi_services::prism_app_set_resume_callback(
            svc_app_ref(self.inner.pin_mut()),
            Box::new(crate::ResumeCallback::new(callback)),
        )
    }

    pub(crate) fn exec_inner(&mut self) -> i32 {
        ffi::prism_app_exec(self.inner.pin_mut())
    }

    #[cfg(feature = "selfcheck")]
    pub(crate) fn run_selfcheck_inner(
        &mut self,
        window_ptr: usize,
        second_index: i32,
        model_index: i32,
        artifact_dir: &str,
        backend_name: &str,
        second_app_rejected: bool,
    ) -> i32 {
        // Safety: the pointer comes from this App's create_window and the
        // Window handle keeps the App borrowed for the duration of the call.
        // 安全性：指针来自本 App 的 create_window，且调用期间 Window 句柄
        // 一直借用着 App。
        let window = unsafe { Pin::new_unchecked(&mut *(window_ptr as *mut ffi::Window)) };
        crate::bridge_services::ffi_services::prism_host_run_selfcheck(
            svc_app_ref(self.inner.pin_mut()),
            svc_window_ref(window),
            second_index,
            model_index,
            &QString::from(artifact_dir),
            &QString::from(backend_name),
            second_app_rejected,
        )
    }
}

impl Drop for App {
    /// Clear the shim's handle table so every [`crate::QmlObject`] held by
    /// the caller fails observably instead of resolving into freed memory,
    /// then run the bounded task-shutdown guard. The timeout mirrors Python
    /// `_task_exit_guard.EXIT_GUARD_TIMEOUT_MS = 5000`: cancel everything
    /// still running and wait behind one shared deadline; tasks that outlive
    /// it only warn, they never hang the teardown. A dedicated QThread still
    /// running at process teardown aborts on Windows (0xC0000409), which is
    /// exactly what this guard prevents.
    /// 清空 shim 的句柄表，调用方持有的每个 [`crate::QmlObject`] 都改为可观测地
    /// 失败，而不是解析进已释放的内存；随后执行有界任务收尾守卫。超时对齐
    /// Python `_task_exit_guard.EXIT_GUARD_TIMEOUT_MS = 5000`：取消全部仍在
    /// 运行的任务并在同一共享截止后等待；超出者仅告警，绝不挂住拆除。独立
    /// QThread 在进程拆除时仍在运行会在 Windows 上中止（0xC0000409），此守卫
    /// 正是为防止它而设。
    fn drop(&mut self) {
        crate::task_runner::shutdown_on_app_drop();
        crate::rootqml::clear_app_handles();
    }
}

/// Ask the running [`App`] event loop to quit.
/// 请求正在运行的 [`App`] 事件循环退出。
///
/// This is a free function instead of `App::quit(&self)` because the typical
/// caller is a `'static` callback (for example the [`SingleInstance`]
/// second-instance handler), which cannot borrow the `App`. The C++ side
/// checks for an application instance first, so calling it before `App::new`
/// or after the `App` is destroyed is a no-op.
/// 这是自由函数而不是 `App::quit(&self)`：典型调用方是 `'static` 回调
/// （例如 [`SingleInstance`] 的第二实例处理器），无法借用 `App`。C++ 侧会
/// 先检查应用实例是否存在，因此在 `App::new` 之前或 `App` 销毁之后调用都是
/// 空操作。
///
/// [`SingleInstance`]: crate::SingleInstance
pub fn quit() {
    ffi::prism_quit();
}
