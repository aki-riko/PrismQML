// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Opaque QML object handles, application-root-QML loading, value-typed
//! context properties, and QApplication-level values. A [`QmlObject`] is a
//! table id minted by the C++ shim (a QPointer entry per handle): it can only
//! come from host functions, never from a raw address, and every call through
//! it fails observably (false / None) after the App or the object is gone.
//! 不透明 QML 对象句柄、应用根 QML 加载、值类型上下文属性与 QApplication 级
//! 取值。[`QmlObject`] 是 C++ shim 签发的句柄表 id（每个句柄一条 QPointer）：
//! 只能来自宿主函数、不能由裸地址构造，App 或对象销毁后每次调用都可观测地
//! 失败（false / None）。

use cxx_qt_lib::{QMapPair_QString_QVariant, QMap, QStringList, QString, QVariant};

use crate::app::App;
use crate::bridge_root::ffi_root as _root_ffi;

// The root bridge takes the prism::App as a raw address: a second
// UniquePtr<prism::App> generated in that module would duplicate cxx's
// unique_ptr runtime symbols at link time (LNK2005 against bridge.rs).
// Safety contract for every caller: the address stays valid while the App is
// alive, and the GUI thread performs every call. The shim additionally checks
// its own App-alive flag before touching anything.
// 根桥接以裸地址接收 prism::App：该模块再生成一份 UniquePtr<prism::App> 会在
// 链接期与 bridge.rs 的 cxx unique_ptr 运行时符号重复（LNK2005）。每个调用方的
// 安全契约：App 存活期间地址有效，且所有调用都在 GUI 线程进行。shim 在触碰
// 任何对象前还会检查自己的 App 存活标志。
pub(crate) fn app_address(app: &App) -> usize {
    // The shim reinterprets the address back into
    // `const std::unique_ptr<prism::App> *`; cxx passes usize verbatim.
    // shim 把地址重新解释回 `const std::unique_ptr<prism::App> *`；cxx 原样
    // 传递 usize。
    std::ptr::addr_of!(app.inner) as usize
}

/// One live QML/QObject handle. Constructible only by host functions
/// ([`App::load_root`], [`QmlObject::find_child_by_name`],
/// [`QmlObject::child_at`], [`App::root_object`], [`crate::Window::root_object`]);
/// there is no public constructor from an address. The id resolves through
/// the shim's QPointer-backed table on every call: a destroyed object makes
/// every method fail (false / None) instead of dangling.
/// 一个活动 QML/QObject 句柄。只能由宿主函数构造（[`App::load_root`]、
/// [`QmlObject::find_child_by_name`]、[`QmlObject::child_at`]、
/// [`App::root_object`]、[`crate::Window::root_object`]）；没有公开的按地址
/// 构造器。id 在每次调用时经 shim 的 QPointer 句柄表解析：对象销毁后每个方法
/// 都失败（false / None）而不是悬空。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QmlObject {
    id: usize,
}

impl QmlObject {
    pub(crate) fn new(id: usize) -> Self {
        Self { id }
    }


    /// The table id, for diagnostics and for passing to the shim-backed
    /// methods below. Not a QObject address: constructing a `QmlObject` from
    /// arbitrary integers is possible only through `new`, which is
    /// crate-private.
    /// 句柄表 id，供诊断与传给下方的 shim 门面方法。不是 QObject 地址：只有
    /// crate 私有的 `new` 能构造 `QmlObject`，任意整数无法直接变成句柄。
    pub fn id(&self) -> usize {
        self.id
    }

    /// Deliver pending `DeferredDelete` events, mirroring what a real event
    /// loop does when control returns to it. `QCoreApplication::processEvents`
    /// documentation states a local loop driven by consecutive calls does not
    /// process `DeferredDelete`, and `QObject::deleteLater` (which QML
    /// `destroy()` goes through) deletes only once control returns to the
    /// loop that queued it. Self-check builds only; the R5 destroyed-handle
    /// check calls it after the QML-side `destroy()`.
    /// 投递挂起的 `DeferredDelete` 事件，镜像真实事件循环在控制权交还时的行为。
    /// `QCoreApplication::processEvents` 文档写明靠连续调用推进的本地循环不处理
    /// `DeferredDelete`；`QObject::deleteLater`（QML `destroy()` 走它）只在控制
    /// 权回到排队它的循环时才删除。仅自检构建可用；R5 销毁句柄检查在 QML 侧
    /// `destroy()` 后调用它。
    #[cfg(feature = "selfcheck")]
    pub fn flush_deferred_delete(&self) {
        let _ = self;
        _root_ffi::prism_selfcheck_flush_deferred_delete();
    }

    /// The underlying QObject's address for probe hosts whose C ABI consumes
    /// real pointers (iOS probe executable). `None` when the handle is empty
    /// or the object behind it is gone. Not part of the typed facade: gated
    /// behind the `ios-probe` feature like the selfcheck-only entries.
    /// 底层 QObject 的地址，供 C ABI 消费真指针的探针宿主（iOS 探针可执行体）
    /// 使用。句柄为空或背后对象已消失时为 `None`。不属于类型化门面：与仅自检
    /// 入口一样以 `ios-probe` feature 门控。
    #[cfg(feature = "ios-probe")]
    pub fn raw_qobject_for_probe(&self) -> Option<usize> {
        if self.id == 0 {
            return None;
        }
        // The bridge declares this safe: the shim resolves the id through
        // its QPointer table and returns either a live object or null.
        // 桥接将其声明为安全函数：shim 经其 QPointer 句柄表解析该 id，返回存活
        // 对象或空指针。
        // Safety: the shim resolves the id through its QPointer table and
        // returns either a live object or null; the pointer is only used to
        // obtain its address within this expression.
        // 安全性：shim 经其 QPointer 句柄表解析该 id，返回存活对象或空指针；
        // 裸指针仅在本表达式内用于取地址。
        let ptr =
            unsafe { crate::bridge_root::host_probe_ffi::prism_host_resolve_object(self.id) };
        if ptr.is_null() {
            None
        } else {
            Some(ptr as usize)
        }
    }

    /// Whether the underlying object is still alive (the App is alive and the
    /// QPointer has not cleared). False after the object was destroyed or the
    /// App dropped.
    /// 底层对象是否仍存活（App 存活且 QPointer 未置空）。对象销毁或 App drop
    /// 后为 false。
    pub fn is_alive(&self) -> bool {
        if self.id == 0 {
            return false;
        }
        // Safety: the shim only reads its handle table here.
        // 安全性：shim 在此只读自己的句柄表。
        unsafe { _root_ffi::prism_object_is_alive(self.id) }
    }

    /// Recursively find a descendant by `objectName`, depth-first in
    /// declaration order. `None` when nothing matches or the subtree is gone.
    /// A Gitora-shaped QtObject root keeps its Fluent.Windows window among
    /// its QObject children, so this reaches it without any C++ cast.
    /// 按 `objectName` 深度优先递归查找后代（声明顺序）。未命中或子树已消失返回
    /// `None`。Gitora 风格的 QtObject 根把 Fluent.Windows 窗口放在其 QObject
    /// 子对象中，因此无需任何 C++ 转换即可经它到达该窗口。
    pub fn find_child_by_name(&self, name: &str) -> Option<QmlObject> {
        self.find_child_inner(name)
    }

    fn find_child_inner(&self, name: &str) -> Option<QmlObject> {
        if self.object_name() == name {
            return Some(*self);
        }
        let count = self.child_count();
        for index in 0..count {
            if let Some(child) = self.child_at(index) {
                if let Some(hit) = child.find_child_inner(name) {
                    return Some(hit);
                }
            }
        }
        None
    }

    /// Number of direct children; 0 when the object is gone.
    /// 直接子项数量；对象已消失时为 0。
    pub fn child_count(&self) -> i32 {
        let mut count = 0;
        while self.child_at(count).is_some() {
            count += 1;
        }
        count
    }

    /// The child handle at `index`, or `None` when out of range or the parent
    /// is gone.
    /// `index` 处的子对象句柄；越界或父对象已消失时为 `None`。
    pub fn child_at(&self, index: i32) -> Option<QmlObject> {
        let id = child_at_id(self.id, index);
        if id == 0 {
            None
        } else {
            Some(QmlObject::new(id))
        }
    }

    /// The `objectName` of this object; empty when the object is gone.
    /// 本对象的 `objectName`；对象已消失时为空串。
    pub fn object_name(&self) -> String {
        if self.id == 0 {
            return String::new();
        }
        // The bridge declares this safe: the shim resolves via its table.
        // 桥接将其声明为安全函数：shim 经句柄表解析。
        _root_ffi::prism_object_object_name(self.id).to_string()
    }

    /// Invoke the meta-object method `name` with no arguments. False when the
    /// method was not found, not invoked, or the object/App is gone; the
    /// return value itself is read through the property getters (QML methods
    /// can write a property first).
    /// 以无参数调用元对象方法 `name`。方法未找到、调用失败或对象/App 已消失时为
    /// false；返回值本身经属性 getter 读取（QML 方法可先写属性）。
    pub fn invoke(&self, name: &str) -> bool {
        invoke_with_arg(self, name, None)
    }

    /// Invoke the meta-object method `name` with one string argument.
    /// 以一个字符串参数调用元对象方法 `name`。
    pub fn invoke_string(&self, name: &str, arg: &str) -> bool {
        let value = QVariant::from(&QString::from(arg));
        invoke_with_arg(self, name, Some(&value))
    }

    /// Invoke the meta-object method `name` with one integer argument.
    /// 以一个整数参数调用元对象方法 `name`。
    pub fn invoke_int(&self, name: &str, arg: i32) -> bool {
        let value = QVariant::from(&arg);
        invoke_with_arg(self, name, Some(&value))
    }

    /// Invoke the meta-object method `name` with one boolean argument.
    /// 以一个布尔参数调用元对象方法 `name`。
    pub fn invoke_bool(&self, name: &str, arg: bool) -> bool {
        let value = QVariant::from(&arg);
        invoke_with_arg(self, name, Some(&value))
    }

    /// Read one object property as bool / i32 / f64 / String. `None` when the
    /// object is gone, the App is dropped, or the property does not exist on
    /// the object; writes go through [`App::set_property_*`] on the same
    /// handle.
    /// 把一个对象属性读为 bool / i32 / f64 / String。对象已消失、App 已 drop 或
    /// 属性不存在时为 `None`；写入用同一句柄上 App 的 `set_property_*`。
    pub fn property_bool(&self, prop: &str) -> Option<bool> {
        read_property(self, prop).map(|v| v.value_or_default::<bool>())
    }

    pub fn property_i32(&self, prop: &str) -> Option<i32> {
        read_property(self, prop).map(|v| v.value_or_default::<i32>())
    }

    pub fn property_f64(&self, prop: &str) -> Option<f64> {
        read_property(self, prop).map(|v| v.value_or_default::<f64>())
    }

    pub fn property_string(&self, prop: &str) -> Option<String> {
        read_property(self, prop).map(|v| v.value_or_default::<QString>().to_string())
    }
}

fn read_property(object: &QmlObject, prop: &str) -> Option<QVariant> {
    if object.id == 0 {
        return None;
    }
    // Safety: the shim resolves the id through its QPointer table and never
    // dereferences a dead entry.
    // 安全性：shim 经其 QPointer 句柄表解析 id，绝不解引用已失效条目。
    // Safety: the shim resolves the id through its QPointer table and never
    // dereferences a dead entry.
    // 安全性：shim 经其 QPointer 句柄表解析 id，绝不解引用已失效条目。
    let variant =
        unsafe { _root_ffi::prism_object_property_qvariant(object.id, &QString::from(prop)) };
    if !variant.is_valid() {
        return None;
    }
    Some(variant)
}

fn invoke_with_arg(object: &QmlObject, name: &str, arg: Option<&QVariant>) -> bool {
    if object.id == 0 {
        return false;
    }
    // Safety: the shim resolves the id; the optional QVariant is borrowed only
    // for the synchronous call.
    // 安全性：shim 解析该 id；可选 QVariant 仅在同步调用期间被借用。
    let name = QString::from(name);
    // Safety: the shim resolves the id; the optional QVariant is borrowed only
    // for the synchronous call.
    // 安全性：shim 解析该 id；可选 QVariant 仅在同步调用期间被借用。
    match arg {
        Some(value) => unsafe {
            _root_ffi::prism_object_invoke_qarg(object.id, &name, true, value)
        },
        None => unsafe {
            _root_ffi::prism_object_invoke_qarg(object.id, &name, false, std::ptr::null())
        },
    }
}

fn child_at_id(parent: usize, index: i32) -> usize {
    if parent == 0 {
        return 0;
    }
    // The bridge declares this safe: the shim resolves via its tables.
    // 桥接将其声明为安全函数：shim 经句柄表解析。
    _root_ffi::prism_app_child_at_id(parent, index)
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
    pub fn load_root(&self, url: &str) -> Result<QmlObject, String> {
        if !_root_ffi::prism_app_load_root(app_address(self), &QString::from(url)) {
            return Err(format!("failed to load root QML: {url}"));
        }
        let id = _root_ffi::prism_app_root_handle(app_address(self));
        if id == 0 {
            return Err("root QML loaded without a root object".to_owned());
        }
        Ok(QmlObject::new(id))
    }

    /// Window control over an app-owned root window (any [`QmlObject`] whose
    /// subtree contains the QQuickWindow, e.g. the result of
    /// [`App::load_root`]). Mirrors the Python Window methods:
    /// activate/raise/hide/close/show_maximized/show_minimized/show_normal/
    /// is_visible/is_maximized/is_minimized/set_minimum_size/
    /// set_maximum_size/window_title/resize. The window is located below the
    /// handle by walking QObject children on every call, so a QtObject root
    /// with a Fluent.Windows instance inside works without any cast, and the
    /// window may still be created when the handle is taken. After the window
    /// or the App is gone every method fails observably (false / empty).
    /// 对应用自有根窗口（子树内含 QQuickWindow 的任意 [`QmlObject`]，例如
    /// [`App::load_root`] 的结果）的窗口控制，镜像 Python Window 的同组方法。
    /// 每次调用都重新经遍历 QObject 子对象定位句柄之下的窗口，因此内含
    /// Fluent.Windows 实例的 QtObject 根无需任何转换即可控制，且取句柄时窗口
    /// 可以尚未创建。窗口或 App 消失后每个方法都可观测地失败（false / 空）。
    pub fn window_control<'a>(&'a self, object: &QmlObject) -> QuickWindowControl<'a> {
        QuickWindowControl { object: *object, _app: std::marker::PhantomData }
    }

    /// Write one object property on a handle. A dead handle or dropped App is
    /// a silent no-op (the QML binding simply never sees the write). QML
    /// bindings on that property re-evaluate like any other property write.
    /// 在句柄上写入对象属性。句柄已失效或 App 已 drop 时为静默空操作（QML 绑定
    /// 根本看不到这次写入）。该属性上的 QML 绑定与普通属性写入一样重新求值。
    pub fn set_property_bool(&mut self, object: &QmlObject, prop: &str, value: bool) {
        // The bridge declares these safe: the shim resolves via its table.
        // 桥接将其声明为安全函数：shim 经句柄表解析。
        _root_ffi::prism_object_set_property_bool(object.id, &QString::from(prop), value);
    }

    pub fn set_property_i32(&mut self, object: &QmlObject, prop: &str, value: i32) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_object_set_property_int(object.id, &QString::from(prop), value);
    }

    pub fn set_property_f64(&mut self, object: &QmlObject, prop: &str, value: f64) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_object_set_property_real(object.id, &QString::from(prop), value);
    }

    pub fn set_property_string(&mut self, object: &QmlObject, prop: &str, value: &str) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_object_set_property_string(
            object.id,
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

/// Crate-internal App lifecycle helpers for the handle table: called from
/// `App::new` (mark alive) and `Drop for App` (clear the table). The bridge
/// declares both safe.
/// 句柄表的 crate 内部 App 生命周期助手：由 `App::new`（置存活）与
/// `Drop for App`（清表）调用。桥接将两者声明为安全函数。
pub(crate) fn mark_app_handles_alive(app: &App) {
    let _ = app;
    _root_ffi::prism_handles_set_app_alive(true);
}

pub(crate) fn clear_app_handles() {
    _root_ffi::prism_handles_clear();
}

/// Window-control handle over an app-owned root window, returned by
/// [`App::window_control`]. Every method re-resolves the QQuickWindow below
/// the stored handle id on each call, so the window may be created after the
/// handle is taken; after the window or App is gone every method fails
/// observably.
/// [`App::window_control`] 返回的应用根窗口控制句柄。每个方法都在调用时重新解析
/// 所存句柄 id 之下的 QQuickWindow，因此取句柄之后窗口再创建也有效；窗口或 App
/// 消失后每个方法都可观测地失败。
pub struct QuickWindowControl<'a> {
    object: QmlObject,
    _app: std::marker::PhantomData<&'a App>,
}

impl QuickWindowControl<'_> {
    pub fn show(&mut self) {
        // The bridge declares these safe: dead entries are no-ops inside the
        // shim.
        // 桥接将其声明为安全函数：失效条目在 shim 内是空操作。
        _root_ffi::prism_quick_window_show(self.object.id);
    }

    /// Activate the window and give it focus (`requestActivate`).
    /// 激活窗口并使其获得焦点（`requestActivate`）。
    pub fn activate(&mut self) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_activate(self.object.id);
    }

    /// Raise the window above its sibling windows (`raise_`).
    /// 把窗口提升到同级窗口之上（`raise_`）。
    pub fn raise(&mut self) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_raise(self.object.id);
    }

    pub fn hide(&mut self) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_hide(self.object.id);
    }

    /// Accept the close request; false when no window was found below the
    /// handle, the handle is dead, or the close was refused. Mirrors Python's
    /// `Window.close`.
    /// 接受关闭请求；句柄之下未找到窗口、句柄已失效或关闭被拒时为 false。镜像
    /// Python 的 `Window.close`。
    pub fn close(&mut self) -> bool {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_close(self.object.id)
    }

    pub fn show_maximized(&mut self) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_show_maximized(self.object.id);
    }

    pub fn show_minimized(&mut self) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_show_minimized(self.object.id);
    }

    pub fn show_normal(&mut self) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_show_normal(self.object.id);
    }

    pub fn is_visible(&mut self) -> bool {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_is_visible(self.object.id)
    }

    pub fn is_maximized(&mut self) -> bool {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_is_maximized(self.object.id)
    }

    pub fn is_minimized(&mut self) -> bool {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_is_minimized(self.object.id)
    }

    pub fn set_minimum_size(&mut self, width: i32, height: i32) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_set_minimum_size(self.object.id, width, height);
    }

    pub fn set_maximum_size(&mut self, width: i32, height: i32) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_set_maximum_size(self.object.id, width, height);
    }

    /// The window title; empty when no window was found below the handle or
    /// the handle is dead.
    /// 窗口标题；句柄之下未找到窗口或句柄已失效时为空串。
    pub fn window_title(&mut self) -> String {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_title(self.object.id).to_string()
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        // Safety: as above. / 安全性：同上。
        _root_ffi::prism_quick_window_resize(self.object.id, width, height);
    }
}