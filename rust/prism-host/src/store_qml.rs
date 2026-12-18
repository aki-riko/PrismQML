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
//! Differences from Python, both documented in the README: Python's
//! `bind(key)` returns a stable per-key binding object with a notify-carrying
//! `value` property — this facade has no such objects, QML re-reads
//! `value(key)` instead; and the snapshot lives in Rust-side parallel lists
//! because cxx-qt-lib has no QVariantMap bridge type.
//! 与 Python 的两处差异（README 已记载）：Python 的 `bind(key)` 返回携带
//! notify 属性的稳定按键绑定对象——本门面没有此类对象，QML 改为重读
//! `value(key)`；快照以 Rust 侧平行列表承载，因 cxx-qt-lib 无 QVariantMap
//! 桥接类型。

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
                crate::ffi::prism_store_set_variant(store, &diagKey, &diagValue, true);
            }
            eprintln!("DBG rust-invoked diag write done");
            return QVariant::from(&true);
        }
        unsafe { crate::ffi::prism_store_get_variant(store, key) }
    }

    /// Write one store value through `prism::Store::set` (force=false, like
    /// Python's StoreObject.setValue which calls plain set()). Returns true;
    /// the C++ set never fails for a live store.
    /// 经 `prism::Store::set` 写入一个 store 值（force=false，与 Python 的
    /// StoreObject.setValue 调普通 set() 相同）。返回 true；活动 store 上的
    /// C++ set 不会失败。
    pub fn setValue(mut self: Pin<&mut Self>, key: &QString, value: &QVariant) -> bool {
        let store = Self::store_of(self.as_mut());
        unsafe { crate::ffi::prism_store_set_variant(store, key, value, false) };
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
    fn store_of(facade: Pin<&mut Self>) -> *mut crate::ffi::Store {
        // The address was stashed by register_qml from a verified non-null
        // UniquePtr<Store>; register_qml forgets the Store after a successful
        // install, keeping it alive for every call.
        // 地址由 register_qml 从验证过非空的 UniquePtr<Store> 存入；
        // register_qml 在安装成功后 forget 该 Store，使其在每次调用期间保持
        // 存活。
        let rust: Pin<&mut StoreQmlFacadeRust> = cxx_qt::CxxQtType::rust_mut(facade);
        rust.store_ptr as *mut crate::ffi::Store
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