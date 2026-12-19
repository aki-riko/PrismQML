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
use crate::bridge_root::ffi_root as _root_ffi;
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
    /// Lazy-loading state and the queued page-creation list; lives in
    /// [`crate::window_pages`] because that module owns the scheduling.
    /// 懒加载状态与排队建页列表；归属 [`crate::window_pages`]，因为调度由该模块
    /// 持有。
    lazy: crate::window_pages::LazyLoadingState,
    _not_send_sync: PhantomData<Rc<()>>,
}

/// One overlay source for [`Window::add_overlay`].
/// [`Window::add_overlay`] 的一种覆盖层来源。
pub enum OverlaySource<'a> {
    /// An already-created component handle. 已创建组件的句柄。
    Handle(&'a crate::QmlObject),
    /// A QML URL loaded into a fresh root object. 加载为新根对象的 QML URL。
    Url(&'a str),
}

pub use crate::window_pages::QueuedPageCreationState;

impl<'a> Window<'a> {
    pub(crate) fn new(app: &'a mut App, ptr: usize) -> Self {
        Self {
            app,
            ptr,
            lazy: crate::window_pages::LazyLoadingState::default(),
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
    /// this window borrows, creating any queued page first. This is what makes
    /// [`Window::queue_page_creation`] observable: the Rust host has no
    /// independent timer of its own, so the event-loop turn the caller drives
    /// is the only scheduler there is.
    /// 经本窗口借用的 App 泵送最多 `timeout_ms` 毫秒的待处理事件，并先创建已排队
    /// 的页面。这使 [`Window::queue_page_creation`] 可被观测：Rust 宿主没有自己的
    /// 独立定时器，因此调用方驱动的这一轮事件循环就是唯一的调度器。
    ///
    /// The wasm demo polls for lazily built page objects from inside a timer
    /// callback with it.
    /// wasm 示例在定时器回调内用它轮询懒加载的页面对象。
    pub fn pump_events(&mut self, timeout_ms: i32) {
        self.flush_queued_page_creation();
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

    // ==================== Python-parity window extensions Python 对齐窗口扩展 ====================

    /// Attach one QML component instance or URL as an overlay above the whole
    /// window content, mirroring Python's `Window.addOverlay` (which reparents
    /// a widget's QML item into the window's content item). Pass either a live
    /// [`crate::QmlObject`] handle of an already-created component or a QML
    /// URL string; the returned handle addresses the attached overlay so hosts
    /// can read its properties afterwards. Returns `None` when the window has
    /// no content area yet or the App is gone.
    /// 把一个 QML 组件实例或 URL 作为覆盖整个窗口内容的覆盖层挂上，镜像 Python
    /// 的 `Window.addOverlay`（它把控件的 QML 项重设到窗口的内容项之下）。传入
    /// 已创建组件的活动 [`crate::QmlObject`] 句柄或 QML URL 字符串；返回的句柄
    /// 指向已挂载的覆盖层，供宿主随后读取其属性。窗口尚无内容区或 App 已消失
    /// 时返回 `None`。
    pub fn add_overlay(&mut self, overlay: OverlaySource<'_>) -> Option<crate::QmlObject> {
        let content = self.content_item()?;
        match overlay {
            OverlaySource::Handle(handle) => {
                if !handle.is_alive() {
                    return None;
                }
                if !_root_ffi::prism_window_set_parent_item(
                    handle.id(),
                    content.id(),
                ) {
                    return None;
                }
                Some(*handle)
            }
            OverlaySource::Url(url) => {
                let address = crate::rootqml::app_address(self.app);
                if !_root_ffi::prism_app_load_root(address, &QString::from(url)) {
                    return None;
                }
                let id = _root_ffi::prism_app_last_root_handle(address);
                if id == 0 {
                    return None;
                }
                let loaded = crate::QmlObject::new(id);
                if !_root_ffi::prism_window_set_parent_item(
                    loaded.id(),
                    content.id(),
                ) {
                    return None;
                }
                Some(loaded)
            }
        }
    }

    /// The window's content container handle, mirroring Python's
    /// `getContentItem`: the QObject named "contentContainer" below the shell
    /// root, falling back to the window's own contentItem. `None` before the
    /// window is built or after it is gone.
    /// 窗口内容容器的句柄，镜像 Python 的 `getContentItem`：外壳根之下名为
    /// "contentContainer" 的 QObject，找不到时回退到窗口自身的 contentItem。
    /// 窗口尚未构建或已消失时为 `None`。
    pub fn content_item(&mut self) -> Option<crate::QmlObject> {
        let root = self.root_object()?;
        let id = _root_ffi::prism_window_content_item(root.id());
        if id == 0 {
            None
        } else {
            Some(crate::QmlObject::new(id))
        }
    }

    /// Switch the application language at runtime with immediate effect,
    /// mirroring Python's `Window.setLanguage`: invokes the shell's
    /// `setLanguage(lang)` through the meta-object system, which forwards to
    /// the Translator singleton and refreshes every translated binding. False
    /// when the shell has no such method or the window is gone.
    /// 运行时立即切换应用语言，镜像 Python 的 `Window.setLanguage`：经元对象
    /// 系统调用外壳的 `setLanguage(lang)`，后者转发到 Translator 单例并刷新
    /// 每个翻译绑定。外壳没有该方法或窗口已消失时为 false。
    pub fn set_language(&mut self, language: &str) -> bool {
        let Some(root) = self.root_object() else {
            return false;
        };
        _root_ffi::prism_window_set_language(root.id(), &QString::from(language))
    }

    /// Enable or disable the Mica backdrop effect on this window, mirroring
    /// Python's `Window.setMicaEffectEnabled` (a plain property write; the
    /// QML side applies DWM itself). Read it back with
    /// [`Window::is_mica_effect_enabled`].
    /// 启用或停用本窗口的 Mica 背景效果，镜像 Python 的
    /// `Window.setMicaEffectEnabled`（普通属性写入；QML 侧自行应用 DWM）。用
    /// [`Window::is_mica_effect_enabled`] 回读。
    pub fn set_mica_effect_enabled(&mut self, enabled: bool) {
        if let Some(root) = self.root_object() {
            self.app
                .set_property_bool(&root, "micaEnabled", enabled);
        }
    }

    /// Whether the Mica backdrop effect is enabled on this window; false when
    /// the window is gone or the property does not exist. Mirrors Python's
    /// `Window.isMicaEffectEnabled` reading the same QML authority value.
    /// 本窗口的 Mica 背景效果是否启用；窗口已消失或属性不存在时为 false。镜像
    /// Python 的 `Window.isMicaEffectEnabled` 读取同一 QML 权威值。
    pub fn is_mica_effect_enabled(&mut self) -> bool {
        self.root_object()
            .and_then(|root| root.property_bool("micaEnabled"))
            .unwrap_or(false)
    }

    /// Enable or disable lazy page loading, mirroring Python's
    /// `Window.setLazyLoading` (property write plus host-side state used by
    /// the queue gate in [`crate::window_pages`]).
    /// 启用或停用页面懒加载，镜像 Python 的 `Window.setLazyLoading`（属性写入
    /// 加上宿主侧状态，供 [`crate::window_pages`] 的队列门槛使用）。
    pub fn set_lazy_loading(&mut self, enabled: bool) {
        if let Some(root) = self.root_object() {
            self.app.set_property_bool(&root, "lazyLoading", enabled);
        }
        self.pages_mut().set_enabled(enabled);
    }

    /// The lazy-loading style index (0 = ring indicator, 1 = skeleton), the
    /// property-write half of Python's `Window.setLazyLoadingStyle`.
    /// 懒加载展示形式索引（0=环形指示器，1=骨架屏），Python 的
    /// `Window.setLazyLoadingStyle` 的属性写入半边。
    pub fn set_lazy_loading_style(&mut self, style: i32) {
        if let Some(root) = self.root_object() {
            self.app
                .set_property_i32(&root, "lazyLoadingStyle", style);
        }
    }

    /// Queue one page for creation without navigating to it; see
    /// [`crate::window_pages::QueuedPages::queue`] for the gates and the
    /// missing-scheduler difference.
    /// 把一个页面排队创建而不导航过去；门槛与缺失调度器的差异见
    /// [`crate::window_pages::QueuedPages::queue`]。
    pub fn queue_page_creation(&mut self, index: i32) -> bool {
        self.pages_mut().queue(index)
    }

    /// Remove one queued page before it is created; false when the index is
    /// not queued. Covers Python's `cancelPagePrewarm` queued case only.
    /// 在页面被创建前把其移出队列；索引未排队时为 false。只覆盖 Python 的
    /// `cancelPagePrewarm` 的排队情形。
    pub fn cancel_queued_page_creation(&mut self, index: i32) -> bool {
        self.pages_mut().cancel(index)
    }

    /// Whether a page has already been created for this index. Mirrors the
    /// `_pages` membership Python checks before queuing; false for a row that
    /// holds no page.
    /// 该索引的页面是否已创建。镜像 Python 排队前检查的 `_pages` 成员关系；
    /// 该行不携带页面时为 false。
    pub fn has_page_created(&mut self, index: i32) -> bool {
        self.pages_mut().is_created(index)
    }

    /// Create one queued page now instead of waiting for the next event-loop
    /// turn: the index leaves the queue exactly when its page comes into
    /// existence. False when the index was not queued or creation failed.
    /// 立即创建一个已排队的页面而不等下一轮事件循环：索引恰在其页面真的存在
    /// 时离开队列。索引未排队或创建失败时为 false。
    pub fn create_queued_page_now(&mut self, index: i32) -> bool {
        self.pages_mut().create_now(index)
    }

    /// Create every queued page whose shell container exists, in queue order,
    /// and report how many were created.
    /// 按队列顺序创建容器已就绪的全部已排队页面，并报告建成的数量。
    pub fn flush_queued_page_creation(&mut self) -> usize {
        self.pages_mut().flush()
    }

    /// Diagnostic state of the queued-page list. This is the subset of
    /// Python's `pagePrewarmState` the Rust host actually tracks — no
    /// scheduling flag, in-flight index or budget accounting, because no
    /// frame-budget scheduler runs here; see README.
    /// 排队页面列表的诊断状态。这是 Python 的 `pagePrewarmState` 中 Rust 宿主
    /// 真正跟踪的子集——没有调度标志、在途索引或预算核算，因为这里不跑帧预算
    /// 调度器；见 README。
    pub fn queued_page_creation_state(&self) -> QueuedPageCreationState<'_> {
        self.lazy.state_view()
    }

    /// Borrow the lazy-loading state together with the window's address, so the
    /// queue module can reach `prism::Window` through the same FFI.
    /// 同时借用懒加载状态与窗口地址，使队列模块经同一 FFI 到达 `prism::Window`。
    fn pages_mut(&mut self) -> crate::window_pages::QueuedPages<'_> {
        // Read the navigation index before borrowing the state: current_index
        // reaches through the App and would collide with that borrow.
        // 先读导航索引再借状态：current_index 要经 App，与那次借用冲突。
        let current = self.current_index();
        crate::window_pages::QueuedPages::new(
            &mut self.lazy,
            self.ptr,
            current,
        )
    }

    /// The current navigation page index, mirroring Python's `currentIndex`
    /// property: read live from the shell's `currentIndex` QML property, which
    /// every navigation path updates. -1 when the window is gone.
    /// 当前导航页面索引，镜像 Python 的 `currentIndex` 属性：从外壳的
    /// `currentIndex` QML 属性实时读取，每条导航路径都会更新它。窗口已消失时
    /// 为 -1。
    pub fn current_index(&mut self) -> i32 {
        self.root_object()
            .and_then(|root| root.property_i32("currentIndex"))
            .unwrap_or(-1)
    }

    /// Configure and enable the window's splash surface, mirroring Python's
    /// `Window.showSplash(icon, title, subtitle)` (`window_core.py`): each of
    /// the three arguments replaces its recorded value only when non-empty, so
    /// passing an empty string keeps whatever was configured before, and the
    /// surface is turned on. No-op for the recorded values before the window
    /// exists.
    /// 配置并启用窗口的启动表面，镜像 Python 的
    /// `Window.showSplash(icon, title, subtitle)`（`window_core.py`）：三项分别只在
    /// 非空时覆盖各自已记录的值，因此传空串保留此前配置的值，并且该表面被打开。
    /// 窗口尚不存在时对已记录值为空操作。
    pub fn show_splash(&mut self, icon: &str, title: &str, subtitle: &str) {
        ffi::prism_window_configure_splash(
            self.pin(),
            &QString::from(icon),
            &QString::from(title),
            &QString::from(subtitle),
        );
        // The C++ path only configures the pre-show splash; asking for a
        // re-show through the pending-property channel covers the case where the
        // window already exists, like Python's cached-and-flushed values do.
        // C++ 路径只配置 show 前的启动画面；经待处理属性通道请求重新显示覆盖窗口
        // 已存在的场合，与 Python 缓存后冲刷的值行为一致。
        if let Some(root) = self.root_object() {
            _root_ffi::prism_window_show_splash(root.id());
        }
    }

    /// Turn the splash surface on or off without touching its recorded
    /// icon/title/subtitle, mirroring Python's `Window.setSplashEnabled`.
    /// 打开或关闭启动表面而不改动其已记录的 icon/title/subtitle，镜像 Python 的
    /// `Window.setSplashEnabled`。
    pub fn set_splash_enabled(&mut self, enabled: bool) {
        ffi::prism_window_set_splash_enabled(self.pin(), enabled);
    }

    /// Window control over this host-created shell window, using the same
    /// [`QuickWindowControl`] group as app-owned roots: activate, raise, hide,
    /// close, maximize/minimize, visibility queries, size limits and title.
    /// 对本宿主创建的外壳窗口的控制，使用与应用自有根相同的
    /// [`QuickWindowControl`] 组：激活、置顶、隐藏、关闭、最大化/最小化、可见性
    /// 查询、尺寸限制与标题。
    pub fn window_control(&mut self) -> Option<crate::QuickWindowControl<'_>> {
        let root = self.root_object()?;
        Some(self.app.window_control(&root))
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
        crate::bridge_services::ffi_services::prism_window_set_bottom_callback(
            crate::app::svc_window_ref(self.pin()),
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
        crate::bridge_services::ffi_services::prism_window_set_current_page_callback(
            crate::app::svc_window_ref(self.pin()),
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
        crate::bridge_services::ffi_services::prism_window_set_caption_callback(
            crate::app::svc_window_ref(self.pin()),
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
        crate::bridge_services::ffi_services::prism_window_set_closing_callback(
            crate::app::svc_window_ref(self.pin()),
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
