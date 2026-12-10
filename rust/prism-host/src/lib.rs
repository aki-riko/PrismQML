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

        fn prism_set_theme(theme: i32);
        fn prism_get_theme() -> i32;
        fn prism_set_skin(skin: i32);
        fn prism_get_skin() -> i32;
        fn prism_is_dark() -> bool;
        fn prism_set_accent_color(color: &QString);
        fn prism_get_accent_color() -> QString;
        fn prism_set_reduce_motion(enabled: bool);
        fn prism_is_reduce_motion() -> bool;

        fn prism_host_run_selfcheck(
            app: Pin<&mut App>,
            window: Pin<&mut Window>,
            second_index: i32,
            artifact_dir: &QString,
            backend_name: &QString,
            second_app_rejected: bool,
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

/// Light/dark theme, matching `prism::Theme` (0/1/2).
/// 明暗主题，与 `prism::Theme`（0/1/2）对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Theme {
    Light = 0,
    Dark = 1,
    Auto = 2,
}

impl TryFrom<i32> for Theme {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Light),
            1 => Ok(Self::Dark),
            2 => Ok(Self::Auto),
            other => Err(other),
        }
    }
}

/// Skin (design language), matching `prism::Skin` (0/1/2/3).
/// 皮肤（设计语言），与 `prism::Skin`（0/1/2/3）对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Skin {
    Fluent = 0,
    Neobrutalism = 1,
    VintageTicket = 2,
    Neumorphism = 3,
}

impl TryFrom<i32> for Skin {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Fluent),
            1 => Ok(Self::Neobrutalism),
            2 => Ok(Self::VintageTicket),
            3 => Ok(Self::Neumorphism),
            other => Err(other),
        }
    }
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

    /// Set the shared application icon for Qt, windows, splash, and trays.
    /// 设置 Qt、窗口、启动画面与托盘的共享应用图标。
    pub fn set_application_icon(&mut self, icon: &str, colored: bool) {
        qobject::prism_app_set_application_icon(
            self.inner.pin_mut(),
            &QString::from(icon),
            colored,
        );
    }

    // Theme functions live on App so safe code cannot call them before a Qt
    // application exists. The C++ functions are process-global.
    // 主题函数放在 App 上，使安全代码无法在 Qt 应用存在之前调用；C++ 侧是
    // 进程级自由函数。
    pub fn set_theme(&mut self, theme: Theme) {
        qobject::prism_set_theme(theme as i32);
    }

    pub fn get_theme(&self) -> Theme {
        match Theme::try_from(qobject::prism_get_theme()) {
            Ok(theme) => theme,
            Err(raw) => {
                eprintln!("prism-host: prism::Theme returned unknown value {raw}");
                debug_assert!(false, "prism::Theme returned unknown value {raw}");
                Theme::Auto
            }
        }
    }

    pub fn set_skin(&mut self, skin: Skin) {
        qobject::prism_set_skin(skin as i32);
    }

    pub fn get_skin(&self) -> Skin {
        match Skin::try_from(qobject::prism_get_skin()) {
            Ok(skin) => skin,
            Err(raw) => {
                eprintln!("prism-host: prism::Skin returned unknown value {raw}");
                debug_assert!(false, "prism::Skin returned unknown value {raw}");
                Skin::Fluent
            }
        }
    }

    pub fn is_dark(&self) -> bool {
        qobject::prism_is_dark()
    }

    pub fn set_accent_color(&mut self, color: &str) {
        qobject::prism_set_accent_color(&QString::from(color));
    }

    pub fn get_accent_color(&self) -> String {
        qobject::prism_get_accent_color().to_string()
    }

    pub fn set_reduce_motion(&mut self, enabled: bool) {
        qobject::prism_set_reduce_motion(enabled);
    }

    pub fn is_reduce_motion(&self) -> bool {
        qobject::prism_is_reduce_motion()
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
        second_app_rejected: bool,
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
            second_app_rejected,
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

    pub fn set_translated_window_title(&mut self, translation_key: &str) {
        qobject::prism_window_set_translated_title(
            self.pin(),
            &QString::from(translation_key),
        );
    }

    pub fn set_window_icon(&mut self, url: &str, colored: bool) {
        qobject::prism_window_set_icon(self.pin(), &QString::from(url), colored);
    }

    pub fn set_caption_action(
        &mut self,
        icon: &str,
        tooltip: &str,
        enabled: bool,
        visible: bool,
    ) {
        qobject::prism_window_set_caption_action(
            self.pin(),
            &QString::from(icon),
            &QString::from(tooltip),
            enabled,
            visible,
        );
    }

    pub fn clear_caption_action(&mut self) {
        qobject::prism_window_clear_caption_action(self.pin());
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

    pub fn set_translated_splash(
        &mut self,
        enabled: bool,
        icon: &str,
        title_key: &str,
        subtitle_key: &str,
    ) {
        qobject::prism_window_set_translated_splash(
            self.pin(),
            enabled,
            &QString::from(icon),
            &QString::from(title_key),
            &QString::from(subtitle_key),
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

    #[allow(clippy::too_many_arguments)]
    pub fn add_translated_page(
        &mut self,
        page_qml_url: &str,
        icon: &str,
        translation_key: &str,
        position: NavPosition,
        selectable: bool,
        visible: bool,
        parent_text: &str,
    ) -> i32 {
        qobject::prism_window_add_translated_page(
            self.pin(),
            &QString::from(page_qml_url),
            &QString::from(icon),
            &QString::from(translation_key),
            position as i32,
            selectable,
            visible,
            &QString::from(parent_text),
        )
    }

    pub fn add_group(
        &mut self,
        text: &str,
        icon: &str,
        position: NavPosition,
        visible: bool,
    ) -> i32 {
        qobject::prism_window_add_group(
            self.pin(),
            &QString::from(text),
            &QString::from(icon),
            position as i32,
            visible,
        )
    }

    pub fn add_translated_group(
        &mut self,
        translation_key: &str,
        icon: &str,
        visible: bool,
    ) -> i32 {
        qobject::prism_window_add_translated_group(
            self.pin(),
            &QString::from(translation_key),
            &QString::from(icon),
            visible,
        )
    }

    pub fn navigate_to(&mut self, index: i32) {
        qobject::prism_window_navigate_to(self.pin(), index);
    }

    pub fn show(&mut self) {
        qobject::prism_window_show(self.pin());
    }

    pub fn go_back(&mut self) -> bool {
        qobject::prism_window_go_back(self.pin())
    }

    pub fn can_go_back(&mut self) -> bool {
        qobject::prism_window_can_go_back(self.pin())
    }

    pub fn has_previous_page(&mut self) -> bool {
        qobject::prism_window_has_previous_page(self.pin())
    }

    pub fn is_valid(&mut self) -> bool {
        qobject::prism_window_is_valid(self.pin())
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
        second_app_rejected: bool,
    ) -> i32 {
        let ptr = self.ptr;
        self.app.run_selfcheck_inner(
            ptr,
            second_index,
            artifact_dir,
            backend_name,
            second_app_rejected,
        )
    }
}
