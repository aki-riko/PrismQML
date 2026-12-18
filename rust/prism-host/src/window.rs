// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Window types and the `prism::Window` facade.
//! 窗口类型与 `prism::Window` 门面。

use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt_lib::QString;

use crate::app::App;
use crate::ffi;

/// Window type, matching `prism::WindowType` (0/1/2).
/// 窗口类型，与 `prism::WindowType`（0/1/2）对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WindowType {
    Split = 0,
    Bar = 1,
    LeftNavigation = 2,
}

/// Navigation position, matching `prism::NavPosition`.
/// 导航位置，与 `prism::NavPosition` 对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum NavPosition {
    Top = 0,
    Bottom = 1,
}

/// Typed facade over `prism::Window`. The handle borrows the App and is neither
/// `Send` nor `Sync`.
/// `prism::Window` 的类型化门面；句柄借用 App，且既不是 `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::Window<'static>>();
/// ```
pub struct Window<'a> {
    app: &'a mut App,
    ptr: usize,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl<'a> Window<'a> {
    pub(crate) fn new(app: &'a mut App, ptr: usize) -> Self {
        Self {
            app,
            ptr,
            _not_send_sync: PhantomData,
        }
    }

    /// The App handle this window borrows, as a mutable reference to the
    /// stored reference so the caller can re-borrow `'static` through it.
    /// Crate-internal: the wasm demo leaks the App through the window so
    /// `main()` can drive the event loop after `setup()` returns. The lib-only
    /// targets (basic example, selfcheck) never call it; the wasm demo does.
    /// `main()` 在 `setup()` 返回后继续驱动事件循环。lib 单独编译的目标
    /// （basic 示例、自检）不会调用它；wasm 示例会调用。
    pub fn app_mut(&mut self) -> &mut &'a mut App {
        &mut self.app
    }

    /// Pump pending events for up to `timeout_ms` milliseconds through the App
    /// this window borrows. The wasm demo polls for lazily built page objects
    /// from inside a timer callback with it.
    /// 经本窗口借用的 App 泵送最多 `timeout_ms` 毫秒的待处理事件。wasm 示例在
    /// 定时器回调内用它轮询懒加载的页面对象。
    pub fn pump_events(&mut self, timeout_ms: i32) {
        self.app.pump_events(timeout_ms);
    }
}

impl Window<'_> {
    fn pin(&mut self) -> Pin<&mut ffi::Window> {
        assert!(self.ptr != 0, "prism::Window pointer is null");
        // Safety: the pointer comes from prism::App::createWindow and the App
        // is borrowed by this handle for its whole lifetime.
        // 安全性：指针来自 prism::App::createWindow，且本句柄在其整个生命周期内
        // 借用着 App。
        unsafe { Pin::new_unchecked(&mut *(self.ptr as *mut ffi::Window)) }
    }

    pub fn set_window_title(&mut self, title: &str) {
        ffi::prism_window_set_title(self.pin(), &QString::from(title));
    }

    pub fn set_translated_window_title(&mut self, translation_key: &str) {
        ffi::prism_window_set_translated_title(
            self.pin(),
            &QString::from(translation_key),
        );
    }

    pub fn set_window_icon(&mut self, url: &str, colored: bool) {
        ffi::prism_window_set_icon(self.pin(), &QString::from(url), colored);
    }

    pub fn set_caption_action(
        &mut self,
        icon: &str,
        tooltip: &str,
        enabled: bool,
        visible: bool,
    ) {
        ffi::prism_window_set_caption_action(
            self.pin(),
            &QString::from(icon),
            &QString::from(tooltip),
            enabled,
            visible,
        );
    }

    pub fn clear_caption_action(&mut self) {
        ffi::prism_window_clear_caption_action(self.pin());
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        ffi::prism_window_resize(self.pin(), width, height);
    }

    pub fn set_splash(&mut self, enabled: bool, icon: &str, title: &str, subtitle: &str) {
        ffi::prism_window_set_splash(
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
        ffi::prism_window_set_translated_splash(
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
        ffi::prism_window_add_page(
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
        ffi::prism_window_add_translated_page(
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
        ffi::prism_window_add_group(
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
        ffi::prism_window_add_translated_group(
            self.pin(),
            &QString::from(translation_key),
            &QString::from(icon),
            visible,
        )
    }

    pub fn navigate_to(&mut self, index: i32) {
        ffi::prism_window_navigate_to(self.pin(), index);
    }

    pub fn show(&mut self) {
        ffi::prism_window_show(self.pin());
    }

    pub fn go_back(&mut self) -> bool {
        ffi::prism_window_go_back(self.pin())
    }

    pub fn can_go_back(&mut self) -> bool {
        ffi::prism_window_can_go_back(self.pin())
    }

    pub fn has_previous_page(&mut self) -> bool {
        ffi::prism_window_has_previous_page(self.pin())
    }

    /// The window's root object as an opaque [`crate::QmlObject`] handle, or
    /// `None` before the window was built. The handle is a table id backed by
    /// a QPointer: it fails observably after the window or App is gone and
    /// cannot be forged from an address. Hosts whose final executable lives
    /// outside this crate (e.g. the iOS probe's Qt executable) keep using the
    /// raw-address C exports (`prism_ios_probe_root`), which are not part of
    /// the typed facade.
    /// 窗口根对象的不透明 [`crate::QmlObject`] 句柄；窗口尚未构建时为 `None`。
    /// 句柄是 QPointer 支撑的句柄表 id：窗口或 App 消失后它可观测地失败，且不
    /// 能由地址伪造。最终可执行体位于本 crate 之外的宿主（例如 iOS 探针的 Qt
    /// 可执行体）继续使用裸地址 C 导出（`prism_ios_probe_root`），它们不属于
    /// 类型化门面。
    pub fn root_object(&mut self) -> Option<crate::QmlObject> {
        let id = ffi::prism_window_root_object(self.pin());
        if id == 0 {
            None
        } else {
            Some(crate::QmlObject::new(id))
        }
    }

    pub fn is_valid(&mut self) -> bool {
        ffi::prism_window_is_valid(self.pin())
    }

    /// Grab the window's rendered scene and save it as an image file at
    /// `path`; the format follows the file extension. Returns `false` when
    /// the window root is not a `QQuickWindow`; otherwise it calls
    /// `grabWindow().save(path)` and returns `true` without asserting on the
    /// save result — `QImage::save` reports failure for a null image
    /// (qtbase v6.11.1 `src/gui/image/qimage.cpp:3951-3957` `isNull()`
    /// early-return and `src/gui/image/qimagewriter.cpp:671-678`
    /// `InvalidImageError`), while `cpp/gallery/main.cpp:126-138` prints its
    /// marker line without checking either. Callers that care should verify
    /// the saved file themselves.
    /// 抓取窗口渲染场景并存为 `path` 处的图片文件，格式随扩展名。仅当窗口根
    /// 不是 `QQuickWindow` 时返回 `false`；否则调用 `grabWindow().save(path)`
    /// 后返回 `true`，不对 save 的结果下断言——`QImage::save` 对空图片会报
    /// 失败（qtbase v6.11.1 `src/gui/image/qimage.cpp:3951-3957` 的
    /// `isNull()` 早退与 `src/gui/image/qimagewriter.cpp:671-678` 的
    /// `InvalidImageError`），而 `cpp/gallery/main.cpp:126-138` 不检查两者、
    /// 照打标记行。关心的调用方应自行验证存下的文件。
    pub fn grab_save(&mut self, path: &str) -> bool {
        ffi::prism_window_grab_save(self.pin(), &QString::from(path))
    }

    /// The raw `prism::Window *` kept by this handle. The probe uses it to
    /// build `&mut Window` references inside `Fn()` callbacks (which cannot
    /// borrow the handle itself); the pointer stays valid for the App's
    /// lifetime, and the callback runs on the Qt GUI thread.
    /// 本句柄持有的裸 `prism::Window *`。探针在 `Fn()` 回调内用它构造
    /// `&mut Window` 引用（回调无法可变借用句柄本身）；指针在 App 生命周期内
    /// 有效，回调运行于 Qt GUI 线程。
    pub fn window_ptr(&self) -> usize {
        self.ptr
    }

    /// Register the bottom navigation-item callback. The closure is owned by
    /// the prism Window and dropped when the Window is destroyed or replaced.
    /// 注册底部导航项回调；闭包由 prism Window 持有，Window 销毁或被替换时释放。
    pub fn on_bottom_item_clicked<F>(&mut self, callback: F) -> bool
    where
        F: Fn(i32) + 'static,
    {
        ffi::prism_window_set_bottom_callback(
            self.pin(),
            Box::new(crate::BottomClickedCallback::new(callback)),
        )
    }

    /// Register the current-page callback, the Rust mirror of Python's
    /// `currentIndexChanged = Signal(int)`. Navigation clicks, history pops and
    /// programmatic `navigate_to` all fire exactly once with the new page index,
    /// matching Python's `setCurrentIndex() -> currentIndexChanged`. The closure
    /// is owned by the prism Window.
    /// 注册当前页变化回调，对应 Python 的 `currentIndexChanged = Signal(int)`。
    /// 导航点击、历史弹栈与编程式 `navigate_to` 都会以新页面索引触发且仅一次，
    /// 与 Python 的 `setCurrentIndex() -> currentIndexChanged` 一致。闭包由
    /// prism Window 持有。
    pub fn on_current_page_changed<F>(&mut self, callback: F) -> bool
    where
        F: Fn(i32) + 'static,
    {
        ffi::prism_window_set_current_page_callback(
            self.pin(),
            Box::new(crate::CurrentPageChangedCallback::new(callback)),
        )
    }

    /// Register the caption-action callback. The closure is owned by the prism
    /// Window and dropped when the Window is destroyed or replaced.
    /// 注册标题栏动作回调；闭包由 prism Window 持有，Window 销毁或被替换时释放。
    pub fn on_caption_action_triggered<F>(&mut self, callback: F) -> bool
    where
        F: Fn() + 'static,
    {
        ffi::prism_window_set_caption_callback(
            self.pin(),
            Box::new(crate::CaptionActionCallback::new(callback)),
        )
    }

    /// Register the close-request callback. Returning normally without calling
    /// `CloseEvent::ignore` accepts the close; `ignore` cancels it.
    /// 注册关闭请求回调。未调用 `CloseEvent::ignore` 即接受关闭；调用则取消。
    pub fn on_closing<F>(&mut self, callback: F) -> bool
    where
        F: Fn(&mut crate::CloseEvent) + 'static,
    {
        ffi::prism_window_set_closing_callback(
            self.pin(),
            Box::new(crate::ClosingCallback::new(callback)),
        )
    }

    /// Enter the Qt event loop through the App borrowed by this window.
    /// 通过本窗口借用的 App 进入 Qt 事件循环。
    pub fn exec(&mut self) -> i32 {
        self.app.exec_inner()
    }

    /// Run the R1 self-check against this window; enabled by the `selfcheck`
    /// feature only. This starts the event loop and returns the process exit
    /// code. `model_index` is the navigation index of the model probe page, or
    /// -1 to skip the model checks.
    /// 对本窗口运行 R1 自检；仅在 `selfcheck` feature 下编译。它会启动事件
    /// 循环并返回进程退出码。`model_index` 是模型探针页的导航索引，-1 表示
    /// 跳过模型检查。
    #[cfg(feature = "selfcheck")]
    pub fn run_selfcheck(
        &mut self,
        second_index: i32,
        model_index: i32,
        artifact_dir: &str,
        backend_name: &str,
        second_app_rejected: bool,
    ) -> i32 {
        let ptr = self.ptr;
        self.app.run_selfcheck_inner(
            ptr,
            second_index,
            model_index,
            artifact_dir,
            backend_name,
            second_app_rejected,
        )
    }
}
