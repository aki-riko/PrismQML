// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Application-owned root QML loading, value-typed context properties, and
//! QApplication-level values. Handles are raw QObject addresses: valid while
//! the App lives and the object is not destroyed.
//! 应用根 QML 加载、值类型上下文属性与 QApplication 级取值。句柄是裸 QObject
//! 地址：在 App 存活且对象未销毁期间有效。

use cxx_qt_lib::{QMapPair_QString_QVariant, QMap, QStringList, QString, QVariant};

use crate::app::App;
use crate::bridge_root::ffi_root as _root_ffi;

// The root bridge takes the prism::App as a raw address: a second
// UniquePtr<prism::App> generated in that module would duplicate cxx's
// unique_ptr runtime symbols at link time (LNK2005 against bridge.rs).
// Safety contract for every caller: the address stays valid while the App is
// alive, and the GUI thread performs every call.
// 根桥接以裸地址接收 prism::App：该模块再生成一份 UniquePtr<prism::App> 会在
// 链接期与 bridge.rs 的 cxx unique_ptr 运行时符号重复（LNK2005）。每个调用方的
// 安全契约：App 存活期间地址有效，且所有调用都在 GUI 线程进行。
fn app_address(app: &App) -> usize {
    // The shim reinterprets the address back into
    // `const std::unique_ptr<prism::App> *`; cxx passes usize verbatim.
    // shim 把地址重新解释回 `const std::unique_ptr<prism::App> *`；cxx 原样
    // 传递 usize。
    std::ptr::addr_of!(app.inner) as usize
}

/// One loaded application root object. The handle borrows nothing: it stays
/// valid while the App lives and the underlying QObject is not destroyed.
/// 一个已加载的应用根对象。句柄不借用任何引用：只要 App 存活且底层 QObject
/// 未被销毁就保持有效。
pub struct RootObject {
    // Raw App pointer like Window::window_ptr: the App must outlive every
    // use of the handle, but Rust borrow checking must not force the caller
    // to drop the handle before calling other App methods. All object work
    // goes through plain addresses on the GUI thread.
    // 与 Window::window_ptr 相同的裸 App 指针：App 必须比句柄的每次使用活得久，
    // 但借用检查不得强迫调用方先丢句柄再调 App 的其他方法。所有对象操作都在
    // GUI 线程上经纯地址进行。
    app: *const App,
    ptr: usize,
}

impl RootObject {
    pub(crate) fn new(app: &App, ptr: usize) -> Self {
        Self {
            app: app as *const App,
            ptr,
        }
    }

    /// The App this handle borrows. Safety contract: the App must outlive
    /// this handle; dropping the App first invalidates every call below.
    /// 本句柄借用的 App。安全契约：App 必须比本句柄活得久；先释放 App 会使
    /// 下面每个调用失效。
    fn app_ref(&self) -> &App {
        // Safety: documented lifetime contract above; the pointer comes from
        // App::load_root while the App is alive.
        // 安全性：上方文档化的生命周期契约；指针来自 App 存活期间的
        // App::load_root。
        unsafe { &*self.app }
    }

    /// The raw address behind this handle, for [`App::window_control`].
    /// 本句柄背后的裸地址，供 [`App::window_control`] 使用。
    pub fn as_raw(&self) -> usize {
        self.ptr
    }

    /// Number of direct children at `object`: with object 0, every object
    /// loaded via `load_root`; otherwise the children of that object
    /// (`children()` only — no childItems(), see the C++ side).
    /// `object` 处的直接子项数量：为 0 时是经 `load_root` 加载的全部对象；否则
    /// 是该对象的子项（只走 `children()`——不走 childItems()，见 C++ 侧）。
    pub fn child_count(&self, object: usize) -> i32 {
        let mut count = 0;
        while _root_ffi::prism_app_child_at(app_address(self.app_ref()), object, count) != 0 {
            count += 1;
        }
        count
    }

    /// The child handle at `index`, or 0 when out of range.
    /// `index` 处的子项句柄；越界时返回 0。
    pub fn child_at(&self, object: usize, index: i32) -> usize {
        _root_ffi::prism_app_child_at(app_address(self.app_ref()), object, index)
    }

    /// Recursively find a descendant by `objectName`, depth-first in
    /// declaration order. Returns 0 when nothing matches. A Gitora-shaped
    /// QtObject root keeps its Fluent.Windows window among its QObject
    /// children, so this reaches it without any C++ cast.
    /// 按 `objectName` 深度优先递归查找后代（声明顺序），未命中返回 0。Gitora
    /// 风格的 QtObject 根把 Fluent.Windows 窗口放在其 QObject 子对象中，因此
    /// 无需任何 C++ 转换即可经它到达该窗口。
    pub fn find_child_by_name(&self, object: usize, name: &str) -> usize {
        self.find_child_by_name_inner(object, name)
    }

    fn find_child_by_name_inner(&self, object: usize, name: &str) -> usize {
        if object != 0 && self.object_name(object) == name {
            return object;
        }
        let count = self.child_count(object);
        for index in 0..count {
            let child = self.child_at(object, index);
            if child == 0 {
                continue;
            }
            let hit = self.find_child_by_name_inner(child, name);
            if hit != 0 {
                return hit;
            }
        }
        0
    }

    /// The `objectName` of one handle (empty for handle 0).
    /// 某个句柄的 `objectName`（句柄 0 为空串）。
    pub fn object_name(&self, object: usize) -> String {
        self.app_ref().object_name(object)
    }

    /// Invoke the meta-object method `name` with no arguments. False when the
    /// method was not found or not invoked; the return value itself is read
    /// through the property getters (QML methods can write a property first).
    /// 以无参数调用元对象方法 `name`。方法未找到或调用失败时为 false；返回值本身
    /// 经属性 getter 读取（QML 方法可先写属性再返回）。
    pub fn invoke(&self, object: usize, name: &str) -> bool {
        invoke_with_arg(object, name, None)
    }

    /// Invoke the meta-object method `name` with one string argument.
    /// 以一个字符串参数调用元对象方法 `name`。
    pub fn invoke_string(&self, object: usize, name: &str, arg: &str) -> bool {
        let value = QVariant::from(&QString::from(arg));
        invoke_with_arg(object, name, Some(&value))
    }

    /// Invoke the meta-object method `name` with one integer argument.
    /// 以一个整数参数调用元对象方法 `name`。
    pub fn invoke_int(&self, object: usize, name: &str, arg: i32) -> bool {
        let value = QVariant::from(&arg);
        invoke_with_arg(object, name, Some(&value))
    }

    /// Invoke the meta-object method `name` with one boolean argument.
    /// 以一个布尔参数调用元对象方法 `name`。
    pub fn invoke_bool(&self, object: usize, name: &str, arg: bool) -> bool {
        let value = QVariant::from(&arg);
        invoke_with_arg(object, name, Some(&value))
    }

    /// Read one object property as bool / i32 / f64 / String. A missing
    /// property yields the type's default value; writes go through the App's
    /// `set_property_*` methods on the same handle.
    /// 把一个对象属性读为 bool / i32 / f64 / String。属性缺失时返回该类型的默认
    /// 值；写入用同一句柄上 App 的 `set_property_*` 方法。
    pub fn property_bool(&self, object: usize, prop: &str) -> bool {
        read_property(object, prop).value_or_default::<bool>()
    }

    pub fn property_i32(&self, object: usize, prop: &str) -> i32 {
        read_property(object, prop).value_or_default::<i32>()
    }

    pub fn property_f64(&self, object: usize, prop: &str) -> f64 {
        read_property(object, prop).value_or_default::<f64>()
    }

    pub fn property_string(&self, object: usize, prop: &str) -> String {
        read_property(object, prop)
            .value_or_default::<QString>()
            .to_string()
    }
}

fn read_property(object: usize, prop: &str) -> QVariant {
    // Safety: the handle is a live QObject address this crate returned while
    // the App lives; the shim only reads its property on the GUI thread.
    // 安全性：句柄是 App 存活期间由本 crate 返回的活动 QObject 地址；shim 只在
    // GUI 线程上读取其属性。
    unsafe { _root_ffi::prism_object_property_qvariant(object, &QString::from(prop)) }
}

fn invoke_with_arg(object: usize, name: &str, arg: Option<&QVariant>) -> bool {
    // Safety: as `read_property`; the optional QVariant is borrowed only for
    // the synchronous call.
    // 安全性：同 `read_property`；可选 QVariant 仅在同步调用期间被借用。
    let name = QString::from(name);
    match arg {
        // Safety: `value` outlives the call as a local.
        // 安全性：`value` 作为局部变量在整个调用期间存活。
        Some(value) => unsafe { _root_ffi::prism_object_invoke_qarg(object, &name, true, value) },
        None => unsafe { _root_ffi::prism_object_invoke_qarg(object, &name, false, std::ptr::null()) },
    }
}

impl App {
    /// Load one application root document (a local path, `file:` URL or any
    /// URL the engine resolves) through the QML engine and return its first
    /// root object. The Rust counterpart of C++/Python
    /// `app.engine().load(url)` — use it for apps that bring their own
    /// `main.qml` instead of `create_window`. Register value context
    /// properties first: QML resolves them at load time.
    /// 经 QML 引擎加载一个应用根文档（本地路径、`file:` URL 或引擎可解析的任意
    /// URL）并返回其首个根对象。对应 C++/Python 的 `app.engine().load(url)`
    /// ——供自带 `main.qml` 的应用使用，替代 `create_window`。值类型上下文属性
    /// 必须先注册：QML 在加载期解析它们。
    pub fn load_root(&self, url: &str) -> Result<RootObject, String> {
        if !_root_ffi::prism_app_load_root(app_address(self), &QString::from(url)) {
            return Err(format!("failed to load root QML: {url}"));
        }
        let ptr = _root_ffi::prism_app_child_at(app_address(self), 0, 0);
        if ptr == 0 {
            return Err("root QML loaded without a root object".to_owned());
        }
        Ok(RootObject::new(self, ptr))
    }

    /// Window control over an app-owned root window (the handle from
    /// [`App::load_root`] or the window handle from
    /// [`crate::Window::root_object`]). Mirrors the Python Window methods:
    /// activate/raise/hide/close/show_maximized/show_minimized/show_normal/
    /// is_visible/is_maximized/is_minimized/set_minimum_size/
    /// set_maximum_size/window_title/resize. The window is located below the
    /// handle by walking QObject children on every call, so a QtObject root
    /// with a Fluent.Windows instance inside works without any cast, and the
    /// window may still be created when the handle is taken.
    /// 对应用自有根窗口（[`App::load_root`] 的句柄或 [`crate::Window::root_object`]
    /// 的窗口句柄）的窗口控制，镜像 Python Window 的同组方法。每次调用都重新
    /// 经遍历 QObject 子对象定位句柄之下的窗口，因此内含 Fluent.Windows 实例的
    /// QtObject 根无需任何转换即可控制，且取句柄时窗口可以尚未创建。
    pub fn window_control<'a>(&'a self, object: usize) -> QuickWindowControl<'a> {
        QuickWindowControl { _app: self, object }
    }

    /// Write one object property on a raw handle (results of
    /// `RootObject::find_child_by_name` included). QML bindings on that
    /// property re-evaluate like any other property write.
    /// 在裸句柄上写入对象属性（含 `RootObject::find_child_by_name` 的结果）。
    /// 该属性上的 QML 绑定与普通属性写入一样重新求值。
    pub fn set_property_bool(&mut self, object: usize, prop: &str, value: bool) {
        _root_ffi::prism_object_set_property_bool(object, &QString::from(prop), value);
    }

    pub fn set_property_i32(&mut self, object: usize, prop: &str, value: i32) {
        _root_ffi::prism_object_set_property_int(object, &QString::from(prop), value);
    }

    pub fn set_property_f64(&mut self, object: usize, prop: &str, value: f64) {
        _root_ffi::prism_object_set_property_real(object, &QString::from(prop), value);
    }

    pub fn set_property_string(&mut self, object: usize, prop: &str, value: &str) {
        _root_ffi::prism_object_set_property_string(
            object,
            &QString::from(prop),
            &QString::from(value),
        );
    }

    // ==================== Value-typed context properties 值类型上下文属性 ====================

    /// Register `value` as the string context property `name`, readable from
    /// every QML document loaded afterwards (including documents already
    /// loaded: they resolve the name lazily). False when `name` already holds
    /// a non-string context property; see also [`App::register_context_bool`]
    /// and friends.
    /// 把 `value` 注册为字符串上下文属性 `name`，其后加载的所有 QML 文档均可读
    /// （已加载的文档也可以：名称是惰性解析的）。`name` 已持有非字符串上下文属性
    /// 时为 false；另见 [`App::register_context_bool`] 等同族方法。
    pub fn register_context_string(&mut self, name: &str, value: &str) -> bool {
        _root_ffi::prism_app_register_context_string(
            app_address(self),
            &QString::from(name),
            &QString::from(value),
        )
    }

    /// Register a boolean context property; see [`App::register_context_string`].
    /// 注册布尔上下文属性；参见 [`App::register_context_string`]。
    pub fn register_context_bool(&mut self, name: &str, value: bool) -> bool {
        _root_ffi::prism_app_register_context_bool(app_address(self), &QString::from(name), value)
    }

    /// Register an integer context property; see
    /// [`App::register_context_string`].
    /// 注册整数上下文属性；参见 [`App::register_context_string`]。
    pub fn register_context_i32(&mut self, name: &str, value: i32) -> bool {
        _root_ffi::prism_app_register_context_int(app_address(self), &QString::from(name), value)
    }

    /// Register a floating-point context property; see
    /// [`App::register_context_string`].
    /// 注册浮点上下文属性；参见 [`App::register_context_string`]。
    pub fn register_context_f64(&mut self, name: &str, value: f64) -> bool {
        _root_ffi::prism_app_register_context_real(app_address(self), &QString::from(name), value)
    }

    /// Register a string-list context property; see
    /// [`App::register_context_string`].
    /// 注册字符串列表上下文属性；参见 [`App::register_context_string`]。
    pub fn register_context_string_list(&mut self, name: &str, values: &[&str]) -> bool {
        let list: QStringList = values.iter().map(|item| QString::from(*item)).collect();
        _root_ffi::prism_app_register_context_string_list(
            app_address(self),
            &QString::from(name),
            &list,
        )
    }

    /// Register a string-to-value map context property (the Gitora `AppInfo`
    /// shape). A repeated key keeps the last value, matching QVariantMap
    /// insertion; see also [`App::register_context_string`].
    /// 注册字符串到值的 map 上下文属性（Gitora 的 `AppInfo` 形态）。重复键保留最后
    /// 一个值，与 QVariantMap 插入语义一致；参见 [`App::register_context_string`]。
    pub fn register_context_map(&mut self, name: &str, values: &[(&str, &str)]) -> bool {
        let mut map: QMap<QMapPair_QString_QVariant> = Default::default();
        for (key, value) in values {
            map.insert_clone(&QString::from(*key), &QVariant::from(&QString::from(*value)));
        }
        _root_ffi::prism_app_register_context_map(app_address(self), &QString::from(name), &map)
    }

    /// Read back one registered context property; see
    /// [`App::register_context_string`]. An unregistered name yields the
    /// type's default value.
    /// 回读一个已注册的上下文属性；参见 [`App::register_context_string`]。未注册的
    /// 名称返回该类型的默认值。
    pub fn context_string(&self, name: &str) -> String {
        _root_ffi::prism_app_context_string(app_address(self), &QString::from(name)).to_string()
    }

    pub fn context_bool(&self, name: &str) -> bool {
        _root_ffi::prism_app_context_bool(app_address(self), &QString::from(name))
    }

    pub fn context_i32(&self, name: &str) -> i32 {
        _root_ffi::prism_app_context_int(app_address(self), &QString::from(name))
    }

    pub fn context_f64(&self, name: &str) -> f64 {
        _root_ffi::prism_app_context_real(app_address(self), &QString::from(name))
    }

    /// The registered string list; unregistered or empty yields no items.
    /// 已注册的字符串列表；未注册或为空时没有元素。
    pub fn context_string_list(&self, name: &str) -> Vec<String> {
        _root_ffi::prism_app_context_string_list(app_address(self), &QString::from(name))
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// The registered map as `(key, value)` pairs in Qt container order;
    /// unregistered or empty yields no entries.
    /// 已注册的 map 按 Qt 容器顺序输出为 `(键, 值)` 对；未注册或为空时没有条目。
    pub fn context_map(&self, name: &str) -> Vec<(String, String)> {
        let map: QMap<QMapPair_QString_QVariant> =
            _root_ffi::prism_app_context_map(app_address(self), &QString::from(name));
        map.iter()
            .map(|(key, value)| {
                (
                    key.to_string(),
                    value.value_or_default::<QString>().to_string(),
                )
            })
            .collect()
    }

    // ==================== QApplication-level values QApplication 级取值 ====================

    /// Process pending application events without entering the loop, like
    /// Python's `App.processEvents()`.
    /// 不进事件循环地处理待处理的应用事件，对应 Python 的 `App.processEvents()`。
    pub fn process_events(&mut self) {
        _root_ffi::prism_qapp_process_events();
    }

    /// Set the application name, like Python's `App.setApplicationName()`.
    /// Read it back with [`App::application_name`].
    /// 设置应用名，对应 Python 的 `App.setApplicationName()`；用
    /// [`App::application_name`] 回读。
    pub fn set_application_name(&mut self, name: &str) {
        _root_ffi::prism_qapp_set_application_name(&QString::from(name));
    }

    /// Set the application version; read it back with
    /// [`App::application_version`].
    /// 设置应用版本；用 [`App::application_version`] 回读。
    pub fn set_application_version(&mut self, version: &str) {
        _root_ffi::prism_qapp_set_application_version(&QString::from(version));
    }

    /// Set the organization name; read it back with
    /// [`App::organization_name`].
    /// 设置组织名；用 [`App::organization_name`] 回读。
    pub fn set_organization_name(&mut self, name: &str) {
        _root_ffi::prism_qapp_set_organization_name(&QString::from(name));
    }

    /// Set the application display name; read it back with
    /// [`App::application_display_name`].
    /// 设置应用显示名；用 [`App::application_display_name`] 回读。
    pub fn set_application_display_name(&mut self, name: &str) {
        _root_ffi::prism_qapp_set_application_display_name(&QString::from(name));
    }

    pub fn application_name(&self) -> String {
        _root_ffi::prism_qapp_application_name().to_string()
    }

    pub fn application_version(&self) -> String {
        _root_ffi::prism_qapp_application_version().to_string()
    }

    pub fn organization_name(&self) -> String {
        _root_ffi::prism_qapp_organization_name().to_string()
    }

    pub fn application_display_name(&self) -> String {
        _root_ffi::prism_qapp_application_display_name().to_string()
    }
}

/// Window-control handle over an app-owned root window, returned by
/// [`App::window_control`]. Every method resolves the QQuickWindow below the
/// stored address on each call, so the window may be created after the handle
/// is taken.
/// [`App::window_control`] 返回的应用根窗口控制句柄。每个方法都在调用时重新解析
/// 所存地址之下的 QQuickWindow，因此取句柄之后窗口再创建也有效。
pub struct QuickWindowControl<'a> {
    _app: &'a App,
    object: usize,
}

impl QuickWindowControl<'_> {
    pub fn show(&mut self) {
        _root_ffi::prism_quick_window_show(self.object);
    }

    /// Activate the window and give it focus (`requestActivate`).
    /// 激活窗口并使其获得焦点（`requestActivate`）。
    pub fn activate(&mut self) {
        _root_ffi::prism_quick_window_activate(self.object);
    }

    /// Raise the window above its sibling windows (`raise_`).
    /// 把窗口提升到同级窗口之上（`raise_`）。
    pub fn raise(&mut self) {
        _root_ffi::prism_quick_window_raise(self.object);
    }

    pub fn hide(&mut self) {
        _root_ffi::prism_quick_window_hide(self.object);
    }

    /// Accept the close request; false when no window was found below the
    /// handle or the close was refused. Mirrors Python's `Window.close`.
    /// 接受关闭请求；句柄之下未找到窗口或关闭被拒时为 false。镜像 Python 的
    /// `Window.close`。
    pub fn close(&mut self) -> bool {
        _root_ffi::prism_quick_window_close(self.object)
    }

    pub fn show_maximized(&mut self) {
        _root_ffi::prism_quick_window_show_maximized(self.object);
    }

    pub fn show_minimized(&mut self) {
        _root_ffi::prism_quick_window_show_minimized(self.object);
    }

    pub fn show_normal(&mut self) {
        _root_ffi::prism_quick_window_show_normal(self.object);
    }

    pub fn is_visible(&mut self) -> bool {
        _root_ffi::prism_quick_window_is_visible(self.object)
    }

    pub fn is_maximized(&mut self) -> bool {
        _root_ffi::prism_quick_window_is_maximized(self.object)
    }

    pub fn is_minimized(&mut self) -> bool {
        _root_ffi::prism_quick_window_is_minimized(self.object)
    }

    pub fn set_minimum_size(&mut self, width: i32, height: i32) {
        _root_ffi::prism_quick_window_set_minimum_size(self.object, width, height);
    }

    pub fn set_maximum_size(&mut self, width: i32, height: i32) {
        _root_ffi::prism_quick_window_set_maximum_size(self.object, width, height);
    }

    /// The window title; empty when no window was found below the handle.
    /// 窗口标题；句柄之下未找到窗口时为空串。
    pub fn window_title(&mut self) -> String {
        _root_ffi::prism_quick_window_title(self.object).to_string()
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        _root_ffi::prism_quick_window_resize(self.object, width, height);
    }
}