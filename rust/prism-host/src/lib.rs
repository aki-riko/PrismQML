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

#![allow(non_snake_case)]

use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use cxx::UniquePtr;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("prism/App.h");
        #[namespace = "prism"]
        type App;

        include!("prism/Window.h");
        #[namespace = "prism"]
        type Window;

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
        fn prism_app_register_object(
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

        fn prism_host_run_selfcheck(
            app: Pin<&mut App>,
            window: Pin<&mut Window>,
            second_index: i32,
            artifact_dir: &QString,
            backend_name: &QString,
        ) -> i32;
    }
}

/// Window type, matching `prism::WindowType` (0/1/2).
/// 窗口类型，与 `prism::WindowType`（0/1/2）对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WindowType {
    Split = 0,
    Bar = 1,
    Filled = 2,
}

/// Navigation position, matching `prism::NavPosition`.
/// 导航位置，与 `prism::NavPosition` 对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum NavPosition {
    Top = 0,
    Bottom = 1,
}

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
/// use prism_host::{App, WindowType};
///
/// let mut app = App::new(None, None, None).unwrap();
/// let mut window = app.create_window(WindowType::Bar);
/// drop(app);
/// window.show();
/// ```
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prism_host::App>();
/// ```
pub struct App {
    inner: UniquePtr<qobject::App>,
    // Rc is !Send + !Sync, so App can never cross a thread boundary.
    // Rc 是 !Send + !Sync，保证 App 永远不能跨线程移动。
    _not_send_sync: PhantomData<Rc<()>>,
}

impl App {
    /// Create the prism application. `import_path` empty lets prism resolve the
    /// QML module directory from its compiled-in default (a source-tree
    /// absolute path, so the binary only runs on the build machine).
    /// 创建 prism 应用；`import_path` 为空时由 prism 使用编译期默认值解析 QML
    /// 目录（源码树绝对路径，因此产物只能在构建机上运行）。
    pub fn new(
        import_path: Option<&str>,
        config_path: Option<&str>,
        persist_appearance: Option<bool>,
    ) -> Result<Self, String> {
        if APP_CREATED.swap(true, Ordering::SeqCst) {
            return Err("prism::App can only be constructed once per process".to_owned());
        }

        let inner = qobject::prism_app_new(
            &QString::from(import_path.unwrap_or("")),
            &QString::from(config_path.unwrap_or("")),
            persist_appearance.unwrap_or(false),
            persist_appearance.is_some(),
        );
        if inner.is_null() {
            APP_CREATED.store(false, Ordering::SeqCst);
            return Err("prism::App construction failed".to_owned());
        }

        Ok(Self {
            inner,
            _not_send_sync: PhantomData,
        })
    }

    /// Create a window owned by this App. The returned handle borrows the App,
    /// so it cannot outlive it or cross a thread boundary.
    /// 创建由 App 持有的窗口；返回句柄借用 App，因此不会比 App 活得更久，
    /// 也不能跨线程。
    pub fn create_window<'a>(&'a mut self, kind: WindowType) -> Window<'a> {
        let ptr = qobject::prism_app_create_window(self.inner.pin_mut(), kind as i32);
        Window {
            app: self,
            ptr,
            _not_send_sync: PhantomData,
        }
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
        qobject::prism_app_register_object(
            self.inner.pin_mut(),
            &QString::from(name),
            qobject,
        )
    }

    /// Enter the Qt event loop.
    /// 进入 Qt 事件循环。
    pub fn exec(&mut self) -> i32 {
        self.exec_inner()
    }

    fn exec_inner(&mut self) -> i32 {
        qobject::prism_app_exec(self.inner.pin_mut())
    }

    #[cfg(feature = "selfcheck")]
    fn run_selfcheck_inner(
        &mut self,
        window_ptr: usize,
        second_index: i32,
        artifact_dir: &str,
        backend_name: &str,
    ) -> i32 {
        // Safety: the pointer comes from this App's create_window and the
        // Window handle keeps the App borrowed for the duration of the call.
        // 安全性：指针来自本 App 的 create_window，且调用期间 Window 句柄
        // 一直借用着 App。
        let window = unsafe { Pin::new_unchecked(&mut *(window_ptr as *mut qobject::Window)) };
        qobject::prism_host_run_selfcheck(
            self.inner.pin_mut(),
            window,
            second_index,
            &QString::from(artifact_dir),
            &QString::from(backend_name),
        )
    }
}

/// Typed facade over `prism::Window`. The handle borrows the App and is neither
/// `Send` nor `Sync`.
/// `prism::Window` 的类型化门面；句柄借用 App，且既不是 `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prism_host::Window<'static>>();
/// ```
pub struct Window<'a> {
    app: &'a mut App,
    ptr: usize,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Window<'_> {
    fn pin(&mut self) -> Pin<&mut qobject::Window> {
        assert!(self.ptr != 0, "prism::Window pointer is null");
        // Safety: the pointer comes from prism::App::createWindow and the App
        // is borrowed by this handle for its whole lifetime.
        // 安全性：指针来自 prism::App::createWindow，且本句柄在其整个生命周期内
        // 借用着 App。
        unsafe { Pin::new_unchecked(&mut *(self.ptr as *mut qobject::Window)) }
    }

    pub fn set_window_title(&mut self, title: &str) {
        qobject::prism_window_set_title(self.pin(), &QString::from(title));
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        qobject::prism_window_resize(self.pin(), width, height);
    }

    pub fn set_splash(&mut self, enabled: bool, icon: &str, title: &str, subtitle: &str) {
        qobject::prism_window_set_splash(
            self.pin(),
            enabled,
            &QString::from(icon),
            &QString::from(title),
            &QString::from(subtitle),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_page(
        &mut self,
        page_qml_url: &str,
        icon: &str,
        text: &str,
        position: NavPosition,
        selectable: bool,
        visible: bool,
        parent_text: &str,
    ) -> i32 {
        qobject::prism_window_add_page(
            self.pin(),
            &QString::from(page_qml_url),
            &QString::from(icon),
            &QString::from(text),
            position as i32,
            selectable,
            visible,
            &QString::from(parent_text),
        )
    }

    pub fn add_page_simple(
        &mut self,
        page_qml_url: &str,
        icon: &str,
        text: &str,
        position: NavPosition,
    ) -> i32 {
        self.add_page(page_qml_url, icon, text, position, true, true, "")
    }

    pub fn navigate_to(&mut self, index: i32) {
        qobject::prism_window_navigate_to(self.pin(), index);
    }

    pub fn show(&mut self) {
        qobject::prism_window_show(self.pin());
    }

    /// Enter the Qt event loop through the App borrowed by this window.
    /// 通过本窗口借用的 App 进入 Qt 事件循环。
    pub fn exec(&mut self) -> i32 {
        self.app.exec_inner()
    }

    /// Run the R1 self-check against this window; enabled by the `selfcheck`
    /// feature only. This starts the event loop and returns the process exit
    /// code.
    /// 对本窗口运行 R1 自检；仅在 `selfcheck` feature 下编译。它会启动事件
    /// 循环并返回进程退出码。
    #[cfg(feature = "selfcheck")]
    pub fn run_selfcheck(
        &mut self,
        second_index: i32,
        artifact_dir: &str,
        backend_name: &str,
    ) -> i32 {
        let ptr = self.ptr;
        self.app
            .run_selfcheck_inner(ptr, second_index, artifact_dir, backend_name)
    }
}
