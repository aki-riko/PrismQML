// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed Rust host API over the existing C++ `prism` static library.
//! 在现有 C++ `prism` 静态库之上提供类型化的 Rust 宿主 API。
//!
//! The framework services (engine, context objects, image providers, window
//! shell, Mica/DWM) stay in `prism`; this crate only adds a typed Rust facade
//! and an application-owned QObject backend.
//! 框架服务（引擎、context、image provider、窗口壳、Mica/DWM）仍由 `prism`
//! 提供；本 crate 只增加类型化 Rust 门面和应用自有 QObject 后端。

#![allow(non_snake_case)]

use std::pin::Pin;

use cxx::UniquePtr;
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

        include!("prism_host_shim.h");

        fn prism_app_new(
            import_path: &QString,
            config_path: &QString,
            persist: bool,
            has_persist: bool,
        ) -> UniquePtr<App>;

        fn prism_app_create_window(app: Pin<&mut App>, kind: i32) -> usize;
        fn prism_app_exec(app: Pin<&mut App>) -> i32;
        fn prism_app_install_backend(app: Pin<&mut App>, name: &QString) -> bool;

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

    extern "RustQt" {
        #[qobject]
        #[qproperty(i32, clicks)]
        #[qproperty(QString, hostName)]
        type HostBackend = super::HostBackendRust;

        #[qinvokable]
        fn bump(self: Pin<&mut HostBackend>);
    }

    impl cxx_qt::Constructor<()> for HostBackend {}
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

/// Application-owned QObject exposed to QML as a context property.
/// 以 context property 暴露给 QML 的应用自有 QObject。
pub struct HostBackendRust {
    pub clicks: i32,
    pub hostName: QString,
}

impl Default for HostBackendRust {
    fn default() -> Self {
        Self {
            clicks: 0,
            hostName: QString::from("rust"),
        }
    }
}

impl qobject::HostBackend {
    pub fn bump(mut self: Pin<&mut Self>) {
        let next = *self.clicks() + 1;
        self.as_mut().set_clicks(next);
    }
}

impl cxx_qt::Initialize for qobject::HostBackend {
    #[allow(unused_variables)]
    fn initialize(self: Pin<&mut Self>) {}
}

/// Typed facade over `prism::App`. `prism::App` owns the Qt application,
/// QML engine, and every window created from it.
/// `prism::App` 的类型化门面；Qt 应用、QML 引擎和所有窗口都由它持有。
pub struct App {
    inner: UniquePtr<qobject::App>,
}

impl App {
    /// Create the prism application. `import_path` empty lets prism resolve the
    /// QML module directory from its compiled-in default.
    /// 创建 prism 应用；`import_path` 为空时由 prism 使用编译期默认值解析 QML 目录。
    pub fn new(
        import_path: Option<&str>,
        config_path: Option<&str>,
        persist_appearance: Option<bool>,
    ) -> Result<Self, String> {
        let inner = qobject::prism_app_new(
            &QString::from(import_path.unwrap_or("")),
            &QString::from(config_path.unwrap_or("")),
            persist_appearance.unwrap_or(false),
            persist_appearance.is_some(),
        );
        if inner.is_null() {
            Err("prism::App construction failed".to_owned())
        } else {
            Ok(Self { inner })
        }
    }

    /// Create a window owned by this App. The returned handle must not outlive
    /// the App.
    /// 创建由 App 持有的窗口；返回的句柄不得比 App 活得更久。
    pub fn create_window(&mut self, kind: WindowType) -> Window {
        Window {
            ptr: qobject::prism_app_create_window(self.inner.pin_mut(), kind as i32),
        }
    }

    /// Create the crate's Rust `HostBackend` QObject, parent it to the engine,
    /// and expose it as the named context property.
    /// 创建本 crate 的 Rust `HostBackend` QObject，挂到引擎上并注册为指定名称的
    /// context property。
    pub fn install_backend(&mut self, name: &str) -> bool {
        qobject::prism_app_install_backend(self.inner.pin_mut(), &QString::from(name))
    }

    /// Enter the Qt event loop.
    /// 进入 Qt 事件循环。
    pub fn exec(&mut self) -> i32 {
        qobject::prism_app_exec(self.inner.pin_mut())
    }

    /// Run the R1 self-check against an already-built window; this starts the
    /// event loop and returns the process exit code.
    /// 对已构建好的窗口运行 R1 自检；它会启动事件循环并返回进程退出码。
    pub fn run_selfcheck(
        &mut self,
        window: &mut Window,
        second_index: i32,
        artifact_dir: &str,
        backend_name: &str,
    ) -> i32 {
        qobject::prism_host_run_selfcheck(
            self.inner.pin_mut(),
            window.pin(),
            second_index,
            &QString::from(artifact_dir),
            &QString::from(backend_name),
        )
    }
}

/// Typed facade over `prism::Window`. The pointer is owned by `prism::App`.
/// `prism::Window` 的类型化门面；指针所有权属于 `prism::App`。
pub struct Window {
    ptr: usize,
}

impl Window {
    fn pin(&mut self) -> Pin<&mut qobject::Window> {
        assert!(self.ptr != 0, "prism::Window pointer is null");
        // Safety: the pointer comes from prism::App::createWindow and the App
        // outlives this handle by API contract.
        // 安全性：指针来自 prism::App::createWindow，且按 API 合同 App 比本句柄活得久。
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
}
