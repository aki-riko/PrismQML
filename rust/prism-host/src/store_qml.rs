// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! The QML-facing Store facade: a cxx-qt QObject mirroring Python's
//! `StoreObject` (`prismqml/python/state/_store_runtime.py`). QML reads and
//! writes Rust-created `prism::Store` values through it and receives changed
//! notifications:
//!
//! - `value(key)` / `setValue(key, value)` invokables mirror
//!   `StoreObject`'s slots;
//! - the `changed(key, newValue, oldValue)` signal mirrors
//!   `StoreObject.changed`, forwarded from `prism::Store`'s Qt signals;
//! - [`crate::Store::register_qml`] registers the facade as a QML context
//!   property and transfers ownership to the engine.
//!
//! QML 面向的 Store 门面：镜像 Python `StoreObject`
//! （`prismqml/python/state/_store_runtime.py`）的 cxx-qt QObject。QML 经它
//! 读写 Rust 创建的 `prism::Store` 并收到变化通知：
//!
//! - `value(key)` / `setValue(key, value)` invokable 镜像 `StoreObject` 的
//!   slot；
//! - `changed(key, newValue, oldValue)` 信号镜像 `StoreObject.changed`，由
//!   `prism::Store` 的 Qt 信号转发；
//! - [`crate::Store::register_qml`] 把门面注册为 QML 上下文属性并把所有权交给
//!   引擎。
//!
//! - [`crate::Store::bind_qml`] mirrors `Store.bind(key)`: one stable
//!   per-key binding object whose `value` property carries notify, so QML can
//!   declare real bindings against it.
//! - [`crate::Store::bind_qml`] 镜像 `Store.bind(key)`：一个稳定的按键绑定
//!   对象，其 `value` 属性携带 notify，QML 因此可以对它声明真正的绑定。

use std::pin::Pin;

use cxx_qt_lib::{QString, QVariant};

/// The Rust backing struct of the generated QObject. The generated C++ class
/// inherits QObject and privately holds this struct through a heap-allocated
/// `rust::Box` member (see cxx-qt's `CxxQtType<T>` template), so it does NOT
/// live at offset zero of the QObject: every access must go through the
/// generated [`crate::StoreQmlFacade`] accessors, never a cast of the object
/// address. cxx-qt requires `Default` because the C++ side default-constructs
/// the object before initialization.
/// 生成 QObject 的 Rust 后备结构体。生成的 C++ 类继承 QObject，并经私有
/// `rust::Box` 成员堆分配持有本结构体（见 cxx-qt 的 `CxxQtType<T>` 模板），
/// 因此它并不位于 QObject 的偏移零处：一切访问必须经生成的
/// [`crate::StoreQmlFacade`] 访问器进行，绝不可对对象地址做转换。cxx-qt 要求
/// `Default`，因为 C++ 侧在初始化前默认构造该对象。
///
/// `name` mirrors Python's `StoreObject.name`; `store_ptr` holds the raw
/// `prism::Store *` stashed by [`crate::Store::register_qml`] before install.
/// `name` 镜像 Python 的 `StoreObject.name`；`store_ptr` 存
/// [`crate::Store::register_qml`] 在安装前存入的裸 `prism::Store *`。
///
/// Neither field is exposed as a `#[qproperty]`: a qproperty getter over this
/// Box-held struct made the facade's first meta-object call segfault in this
/// crate, so the QML-visible identity is the `name()` invokable instead.
/// 两个字段都不以 `#[qproperty]` 暴露：经此 Box 持有的结构体读取的 qproperty
/// getter 曾使门面的首次元对象调用在本 crate 中段错误，因此 QML 可见的身份
/// 改用 `name()` invokable。
pub struct StoreQmlFacadeRust {
    /// Mirrors Python's `StoreObject.name`.
    /// 镜像 Python 的 `StoreObject.name`。
    pub name: QString,
    /// Raw `prism::Store *` stashed before installation; zero until then.
    /// Not a QObject address and never a handle-table id.
    /// 安装前存入的裸 `prism::Store *`；此前为零。不是 QObject 地址，也绝不
    /// 是句柄表 id。
    pub store_ptr: usize,
}

impl Default for StoreQmlFacadeRust {
    fn default() -> Self {
        Self {
            name: QString::from(""),
            store_ptr: 0,
        }
    }
}

/// The Rust backing struct of the generated per-key binding QObject, mirroring
/// Python's `StoreBinding` (`_store_runtime.py`). Same cxx-qt layout caveat as
/// [`StoreQmlFacadeRust`]: the struct sits behind a heap-allocated `rust::Box`
/// member, so every access goes through the generated accessors.
/// 生成的按键绑定 QObject 的 Rust 后备结构体，镜像 Python 的 `StoreBinding`
/// （`_store_runtime.py`）。与 [`StoreQmlFacadeRust`] 同样的 cxx-qt 布局注意：
/// 该结构体位于堆分配的 `rust::Box` 成员之后，因此一切访问经生成的访问器进行。
///
/// `store_ptr` holds the raw `prism::Store *`; `key` is the bound key. Both are
/// plain fields — the QML-visible surface is the `key`/`value` properties and
/// the `close()` invokable declared below.
/// `store_ptr` 存裸 `prism::Store *`；`key` 是绑定的键。两者都是普通字段——
/// QML 可见的表面是下方声明的 `key`/`value` 属性与 `close()` invokable。
pub struct StoreBindingRust {
    /// Raw `prism::Store *` this binding observes; zero before installation.
    /// 本绑定所观察的裸 `prism::Store *`；安装前为零。
    pub store_ptr: usize,
    /// The bound store key.
    /// 绑定的 store 键。
    pub key: QString,
    /// Cached copy of the bound key's value, refreshed by the per-key watch
    /// before `valueChanged` fires. QML reads the `value` qproperty straight
    /// off this field, so the refresh has to happen inside the notification.
    /// 绑定键值的缓存副本，由按键 watch 在发出 `valueChanged` 前刷新。QML 直接从
    /// 该字段读 `value` qproperty，因此刷新必须发生在通知内部。
    pub value: QVariant,
}

impl Default for StoreBindingRust {
    fn default() -> Self {
        Self {
            store_ptr: 0,
            key: QString::from(""),
            value: QVariant::default(),
        }
    }
}

#[cxx_qt::bridge]
pub mod ffi_store_qml {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        // The store type, re-declared with its namespace attribute: a
        // namespaced opaque type accepts reference parameters, while the
        // bare declarations of Store in bridge.rs / bridge_root.rs reject
        // every reference position ("unsupported type" / "unrecognized
        // receiver type" — verified against both modules and a minimal
        // repro crate).
        // store 类型，以命名空间属性重声明：带命名空间的不透明类型接受引用
        // 参数，而 bridge.rs / bridge_root.rs 中的裸 Store 声明在每个引用
        // 位置都拒绝它（"unsupported type" / "unrecognized receiver type"
        // ——经两个模块与最小复现箱验证）。
        include!("prism/Store.h");
        #[namespace = "prism"]
        type Store;

        // The install/remove declarations live in the shared shim header so
        // every generated and hand-written TU sees the same prototypes.
        // 安装/移除声明位于共享 shim 头文件中，使每个生成与手写的翻译单元看到
        // 相同原型。
        include!("prism_host_shim.h");
    }

    extern "RustQt" {
        // One stable bindable view of a single store key, mirroring Python's
        // StoreBinding: a constant `key` property, a `value` property carrying
        // notify (so QML bindings re-evaluate when the store changes) and
        // `close()` to stop observing. Ownership transfers to the QML engine on
        // first use, matching Python's CppOwnership.
        // 单个 store 键的稳定可绑定视图，镜像 Python 的 StoreBinding：常量
        // `key` 属性、携带 notify 的 `value` 属性（store 变化时 QML 绑定重新
        // 求值），以及停止观察的 `close()`。所有权在首次使用时移交给 QML 引擎，
        // 与 Python 的 CppOwnership 一致。
        //
        // Both qproperties sit on the type item with their Qt type and QML name
        // (a qproperty on a fn item reads as an unsupported attribute), and the
        // accessors come from the backing struct's same-named fields. NOTIFY
        // derives `valueChanged`, which is the signal Python's StoreBinding
        // emits; WRITE stays off because the generated `setValue` setter would
        // collide with a second same-named member.
        // 两条 qproperty 都带 Qt 类型与 QML 名声明在类型项上（挂在 fn 项上的
        // qproperty 会被读作不支持的属性），访问器来自后备结构体的同名。NOTIFY
        // 派生 `valueChanged`，正是 Python 的 StoreBinding 所发的信号；WRITE
        // 关掉是因为生成的 `setValue` setter 会与第二个同名成员相撞。
        #[qobject]
        #[qproperty(QString, key, READ, CONSTANT)]
        #[qproperty(QVariant, value, READ, NOTIFY)]
        type StoreBinding = super::StoreBindingRust;

        // No hand-written `setValue`: the `value` qproperty above generates the
        // setter QML assigns through, and a second same-named member leaves moc
        // unable to pick an overload. `close` stays explicit because it has no
        // property counterpart.
        // 不手写 `setValue`：上方 `value` qproperty 已生成 QML 赋值所用的
        // setter，再来一个同名成员会让 moc 无法选择重载。`close` 保留显式声明，
        // 因为它没有对应的属性。
        #[qinvokable]
        fn close(self: Pin<&mut StoreBinding>);

        #[qobject]
        type StoreQmlFacade = super::StoreQmlFacadeRust;

        // Mirrors StoreObject.changed(str, object, object).
        // 镜像 StoreObject.changed(str, object, object)。
        #[qsignal]
        fn changed(
            self: Pin<&mut StoreQmlFacade>,
            key: &QString,
            newValue: &QVariant,
            oldValue: &QVariant,
        );

        // Mirror StoreObject.value(str) -> QVariant.
        // 镜像 StoreObject.value(str) -> QVariant。
        #[qinvokable]
        fn value(self: Pin<&mut StoreQmlFacade>, key: &QString) -> QVariant;

        // Mirror StoreObject.setValue(str, object) -> bool. The camelCase
        // name is what QML calls: Qt exposes a snake_case invokable under
        // its own name only, and `stage2Store.setValue(...)` otherwise
        // reads as "not a function" from JS.
        // 镜像 StoreObject.setValue(str, object) -> bool。camelCase 名称才是
        // QML 调用的形态：Qt 只按原名暴露 snake_case invokable，因此
        // `stage2Store.setValue(...)` 从 JS 看会是 "not a function"。
        #[qinvokable]
        fn setValue(self: Pin<&mut StoreQmlFacade>, key: &QString, value: &QVariant) -> bool;

        // Mirror StoreObject.name() — the wrapper identity. Declared as an
        // invokable because Python's StoreObject exposes `name` as a
        // property with a getter, which this crate cannot bridge (see the
        // module comment on the backing struct).
        // 镜像 StoreObject.name()——包装对象身份。以 invokable 声明，因为
        // Python 的 StoreObject 把 `name` 暴露为带 getter 的属性，而本 crate
        // 无法桥接该形态（见后备结构体处的模块注释）。
        #[qinvokable]
        fn name(self: Pin<&mut StoreQmlFacade>) -> QString;

    }


    unsafe extern "C++" {
        // Install one facade: connect this store's Qt changed signal to the
        // receiver-context QML changed signal (a direct QObject::connect,
        // mirroring Python's StoreObject forwarding its StoreSignals.changed),
        // and register the facade as the engine context property `name`.
        // The connection is owned by the facade itself; dropping it
        // disconnects both sides, matching Python's wrapper-owned
        // forwarding. Returns whether the registration succeeded.
        // 安装一个门面：把本 store 的 Qt changed 信号连到带接收者上下文的
        // QML changed 信号（直接的 QObject::connect，镜像 Python 中
        // StoreObject 转发其 StoreSignals.changed），并把门面注册为引擎上下文
        // 属性 `name`。连接由门面自身持有；drop 即断开两侧，与 Python 包装
        // 对象持有转发的所有权一致。返回注册是否成功。
        unsafe fn prism_store_facade_install(
            app: usize,
            store: &Store,
            name: &QString,
            facade: &StoreQmlFacade,
        ) -> bool;

        // Remove one installed store entry when its Rust owner is dropped
        // before registration completes; returns whether an entry existed.
        // Rust 所有者在注册完成前被 drop 时移除一个已安装的 store 条目；
        // 返回是否存在该条目。
        unsafe fn prism_store_facade_remove(store: &Store) -> bool;

        // Construct one facade QObject on the C++ side (its generated default
        // constructor); register_qml pins and installs it afterwards.
        // 在 C++ 侧构造一个门面 QObject（其生成的默认构造器）；register_qml
        // 随后固定并安装它。
        unsafe fn prism_store_facade_create() -> *mut StoreQmlFacade;
    }

    // The write of the install-time store address into the backing struct
    // stays on the Rust side: register_qml calls `set_store_ptr` (defined
    // below as an inherent method) before handing the object to install().
    // The C++ class holds its Rust struct behind a heap Box member, so no
    // cast of the object address reaches it, and cxx-qt 0.10's generator
    // cannot emit a working extern-"Rust" receiver form for this qobject in
    // a multi-module crate (every variant either mis-declares a member or
    // fails cxx's Pin requirement).
    // 安装时的 store 地址写入后备结构体留在 Rust 侧：register_qml 在把对象
    // 交给 install() 之前调用下方以固有方法定义的 `set_store_ptr`。C++ 类经
    // 堆上 Box 成员持有其 Rust 结构体，因此对对象地址做转换够不到它；且
    // cxx-qt 0.10 的生成器在多模块 crate 中无法为该 qobject 发出可用的
    // extern-"Rust" 接收者形式（每种变体要么误声明成员，要么不满足 cxx 的
    // Pin 要求）。
}


impl ffi_store_qml::StoreQmlFacade {
    /// Read one store value through `prism::Store::get`; invalid variants map
    /// to an empty QVariant, like Python's StoreObject.value returning None.
    /// 经 `prism::Store::get` 读取一个 store 值；无效变体映射为空 QVariant，
    /// 与 Python 的 StoreObject.value 返回 None 相同。
    pub fn value(mut self: Pin<&mut Self>, key: &QString) -> QVariant {
        let store = Self::store_of(self.as_mut());
        // Diagnostic: when called with the reserved key "__diag__", write
        // through the same C++ entry from inside this Rust-invoked invokable
        // to separate an invokable-path problem from a QML-path problem.
        // 诊断：以保留键 "__diag__" 调用时，从本 Rust 调用的 invokable 内部
        // 经同一 C++ 入口写入，区分 invokable 路径问题与 QML 路径问题。
        if key == &QString::from("__diag__") {
            eprintln!("DBG rust-invoked diag write begin");
            let diagKey = QString::from("diagflag2");
            let diagValue = QVariant::from(&true);
            unsafe {
                crate::bridge_services::ffi_services::prism_store_set_variant(store, &diagKey, &diagValue, true);
            }
            eprintln!("DBG rust-invoked diag write done");
            return QVariant::from(&true);
        }
        unsafe { crate::bridge_services::ffi_services::prism_store_get_variant(store, key) }
    }

    /// Write one store value through `prism::Store::set` (force=false, like
    /// Python's StoreObject.setValue which calls plain set()). Returns true;
    /// the C++ set never fails for a live store.
    /// 经 `prism::Store::set` 写入一个 store 值（force=false，与 Python 的
    /// StoreObject.setValue 调普通 set() 相同）。返回 true；活动 store 上的
    /// C++ set 不会失败。
    pub fn setValue(mut self: Pin<&mut Self>, key: &QString, value: &QVariant) -> bool {
        let store = Self::store_of(self.as_mut());
        unsafe { crate::bridge_services::ffi_services::prism_store_set_variant(store, key, value, false) };
        true
    }

    /// The wrapper identity, mirroring Python's `StoreObject.name`.
    /// 包装对象身份，镜像 Python 的 `StoreObject.name`。
    pub fn name(mut self: Pin<&mut Self>) -> QString {
        let rust: Pin<&mut StoreQmlFacadeRust> =
            cxx_qt::CxxQtType::rust_mut(self.as_mut());
        rust.name.clone()
    }

    // The installed store address lives in the facade object itself:
    // register_qml stashes it there before installation so every invokable
    // resolves through the same pointer the connect used. Storing a raw
    // address is safe because register_qml forgets the Store only after a
    // successful install.
    // 已安装的 store 地址存放在门面对象本身：register_qml 在安装前把它存入
    // 其中，使每个 invokable 都经 connect 所用的同一指针解析。存裸地址是安全
    // 的，因为 register_qml 只在安装成功后才 forget 该 Store。
    fn store_of(facade: Pin<&mut Self>) -> *mut crate::bridge_services::ffi_services::Store {
        // The address was stashed by register_qml from a verified non-null
        // UniquePtr<Store>; register_qml forgets the Store after a successful
        // install, keeping it alive for every call.
        // 地址由 register_qml 从验证过非空的 UniquePtr<Store> 存入；
        // register_qml 在安装成功后 forget 该 Store，使其在每次调用期间保持
        // 存活。
        let rust: Pin<&mut StoreQmlFacadeRust> = cxx_qt::CxxQtType::rust_mut(facade);
        rust.store_ptr as *mut crate::bridge_services::ffi_services::Store
    }
}

impl ffi_store_qml::StoreBinding {
    /// Stop observing this key, mirroring Python's `StoreBinding.close()` which
    /// closes the watch subscription. The C++ side disconnects the per-binding
    /// changed connection registered at creation.
    /// 停止观察本键，镜像 Python 的 `StoreBinding.close()`（关闭 watch 订阅）。
    /// C++ 侧断开创建时登记的按键 changed 连接。
    pub fn close(mut self: Pin<&mut Self>) {
        let rust: Pin<&mut StoreBindingRust> =
            cxx_qt::CxxQtType::rust_mut(self.as_mut());
        if rust.store_ptr == 0 {
            return;
        }
        let store = rust.store_ptr as *mut crate::bridge_services::ffi_services::Store;
        unsafe {
            crate::bridge_services::ffi_services::prism_store_binding_disconnect(store, &rust.key);
        }
    }

    /// Stash the raw store address and the bound key before the object reaches
    /// QML, exactly as the facade does before install.
    /// 在对象到达 QML 前存入裸 store 地址与绑定键，与门面安装前的做法一致。
    pub(crate) fn set_store_ptr(
        mut self: Pin<&mut Self>,
        store_ptr: usize,
        key: &QString,
    ) {
        let mut rust: Pin<&mut StoreBindingRust> =
            cxx_qt::CxxQtType::rust_mut(self.as_mut());
        rust.store_ptr = store_ptr;
        rust.key = key.clone();
        // Refresh the cached value so QML reads the live state on first access,
        // matching Python's binding which reads through to the store.
        // 刷新缓存值使 QML 首次访问即读到活动状态，与 Python 的绑定向 store
        // 透读的做法一致。
        if rust.store_ptr != 0 {
            let store = rust.store_ptr as *mut crate::bridge_services::ffi_services::Store;
            rust.value =
                unsafe { crate::bridge_services::ffi_services::prism_store_get_variant(store, &rust.key) };
        }
    }
}

/// Implementation of [`StoreQmlFacade::set_store_ptr`] declared above.
/// Safety: install() runs exactly once per facade and no other mutable alias
/// exists at that point, so pinning the object in place here is sound.
/// 上方 [`StoreQmlFacade::set_store_ptr`] 的实现。安全性：install 对每个门面
/// 恰好运行一次，且彼时不存在其他可变别名，因此在此就地固定对象是正确的。
impl ffi_store_qml::StoreQmlFacade {
    /// Write the raw store address into this facade's backing struct before
    /// installation. Inherent method rather than a bridge function (see the
    //  module comment for why the bridge route does not work here).
    // 在安装前把裸 store 地址写入本门面的后备结构体。固有方法而非桥接函数
    // （原因见模块注释）。
    pub fn set_store_ptr(mut self: Pin<&mut Self>, store_ptr: usize) {
        let mut rust: Pin<&mut StoreQmlFacadeRust> =
            cxx_qt::CxxQtType::rust_mut(self.as_mut());
        rust.store_ptr = store_ptr;
    }
}