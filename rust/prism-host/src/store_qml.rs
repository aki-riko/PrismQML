// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! The QML-facing Store facade: a cxx-qt QObject mirroring Python's
//! `StoreObject` (`prismqml/python/state/_store_runtime.py`). QML reads and
//! writes Rust-created `prism::Store` values through it and receives changed
//! notifications:
//!
//! - `name` property plus `value(key)` / `setValue(key, value)` /
//!   `snapshot()` invokables mirror `StoreObject`'s slots;
//! - the `changed(key, newValue, oldValue)` signal mirrors
//!   `StoreObject.changed`, forwarded from `prism::Store`'s Qt signals;
//! - [`crate::App::register_store`] registers the facade as a QML context
//!   property and transfers ownership to the engine, like `register_table_model`.
//!
//! QML 面向的 Store 门面：镜像 Python `StoreObject`
//! （`prismqml/python/state/_store_runtime.py`）的 cxx-qt QObject。QML 经它
//! 读写 Rust 创建的 `prism::Store` 并收到变化通知：
//!
//! - `name` 属性与 `value(key)` / `setValue(key, value)` / `snapshot()`
//!   invokable 镜像 `StoreObject` 的 slot；
//! - `changed(key, newValue, oldValue)` 信号镜像 `StoreObject.changed`，由
//!   `prism::Store` 的 Qt 信号转发；
//! - [`crate::App::register_store`] 把门面注册为 QML 上下文属性并把所有权交给
//!   引擎，与 `register_table_model` 相同。
//!
//! Differences from Python, both documented in the README: Python's
//! `bind(key)` returns a stable per-key binding object with a notify-carrying
//! `value` property — this facade has no such objects, QML re-reads
//! `value(key)` instead; and `snapshot()` returns parallel key/value lists
//! because cxx-qt-lib has no QVariantMap bridge type.
//! 与 Python 的两处差异（README 已记载）：Python 的 `bind(key)` 返回携带
//! notify 属性的稳定按键绑定对象——本门面没有此类对象，QML 改为重读
//! `value(key)`；`snapshot()` 因 cxx-qt-lib 无 QVariantMap 桥接类型而返回
//! 平行的键/值列表。

use std::pin::Pin;

use cxx_qt_lib::{QString, QVariant};

use crate::ffi;

/// The Rust backing struct of the generated QObject; one field per exposed
/// property. cxx-qt requires `Default` because the C++ side default-constructs
/// the object before initialization.
/// 生成 QObject 的 Rust 后备结构体；每个暴露属性一个字段。cxx-qt 要求
/// `Default`，因为 C++ 侧在初始化前默认构造该对象。
pub struct StoreQmlFacadeRust {
    pub name: QString,
    /// The facade's own handle-table id, stashed by install() so every
    /// invokable can resolve its store through the shim's tables.
    /// 门面自己的句柄表 id，由 install() 存入，使每个 invokable 都能经 shim
    /// 的句柄表解析其 store。
    pub handle_id: usize,
    /// Raw `prism::Store *` stashed by prism_store_facade_install; zero until
    /// then. Not a QObject address and never a handle-table id.
    /// 由 prism_store_facade_install 存入的裸 `prism::Store *`；此前为零。
    /// 不是 QObject 地址，也绝不是句柄表 id。
    pub store_ptr: usize,
}

impl Default for StoreQmlFacadeRust {
    fn default() -> Self {
        Self {
            name: QString::from(""),
            store_ptr: 0,
            handle_id: 0,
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

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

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
        #[qproperty(QString, name)]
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

        // Mirror StoreObject.setValue(str, object) -> bool.
        // 镜像 StoreObject.setValue(str, object) -> bool。
        #[qinvokable]
        fn set_value(self: Pin<&mut StoreQmlFacade>, key: &QString, value: &QVariant) -> bool;

    }

    unsafe extern "C++" {
        // Connect this store's Qt `changed` signal to the facade object's
        // QML `changed` signal (a direct QObject::connect, mirroring Python's
        // StoreObject forwarding its StoreSignals.changed), stash the raw
        // store address into the facade's Rust backing struct, and register
        // the facade as context property `name`. Returns whether the
        // registration succeeded.
        // 把本 store 的 Qt `changed` 信号连到门面对象的 QML `changed` 信号
        // （直接的 QObject::connect，镜像 Python 中 StoreObject 转发其
        // StoreSignals.changed），把裸 store 地址存入门面的 Rust 后备结构体，
        // 并把门面注册为上下文属性 `name`。返回注册是否成功。
        unsafe fn prism_store_facade_install(
            app: usize,
            store: *mut Store,
            name: &QString,
            facade_handle: usize,
            facade: *mut StoreQmlFacade,
        ) -> bool;

        // Remove one installed store entry when its Rust owner is dropped
        // before registration completes; returns whether an entry existed.
        // Rust 所有者在注册完成前被 drop 时移除一个已安装的 store 条目；
        // 返回是否存在该条目。
        unsafe fn prism_store_facade_remove(store: *mut Store) -> bool;

        // Construct one facade QObject on the C++ side (its generated default
        // constructor); register_qml pins and installs it afterwards.
        // 在 C++ 侧构造一个门面 QObject（其生成的默认构造器）；register_qml
        // 随后固定并安装它。
        unsafe fn prism_store_facade_create() -> *mut StoreQmlFacade;

        // Mirror StoreObject.snapshot(): point-in-time state copy. Python
        // returns one dict; cxx-qt 0.10 invokables and qsignals cannot carry
        // QString/QStringList/QList/QVariant by value (verified against the
        // generator's type table), so the snapshot halves live as module-level
        // bridge functions taking the facade handle id — QML calls them as
        // `storeqmlKeys(facade)` / `storeqmlValues(facade)` through an import
        // of this crate's qmldir-free module, or hosts call them from Rust.
        // Read keys then values back-to-back: both run synchronously on the
        // GUI thread, so no entry appears between them. See README.
        // 镜像 StoreObject.snapshot()：当前状态的时刻副本。Python 返回单个
        // dict；经对生成器类型表的实测验证，cxx-qt 0.10 的 invokable 与信号都
        // 不能按值携带 QString/QStringList/QList/QVariant，因此快照的两半以
        // 模块级桥接函数承载、接收门面对象句柄 id——QML 经本 crate 的导入调用
        // `storeqmlKeys(facade)` / `storeqmlValues(facade)`，宿主也可从 Rust
        // 调用。先读键再紧接着读值：两者都在 GUI 线程同步运行，其间不会有新
        // 条目出现。见 README。
        // The declarations themselves live in the shared shim header (see
        // above); calling them goes through this module's unsafe extern.
        // 声明本身位于共享 shim 头文件中（见上）；调用经本模块的 unsafe extern。
        unsafe fn prism_store_snapshot_keys(handle: usize) -> QStringList;
        unsafe fn prism_store_snapshot_values(handle: usize) -> QList_QVariant;
    }

    extern "Rust" {
        // Write the raw store address and the handle-table id into one
        // facade's Rust backing struct; defined at the bottom of this module
        // where the real struct definition lives.
        // 把裸 store 地址与句柄表 id 写入门面的 Rust 后备结构体；定义在本模块
        // 底部真实结构体定义旁边。
        fn prism_store_facade_set_ptr(
            facade: &StoreQmlFacade,
            store_ptr: usize,
            handle_id: usize,
        );
    }
}


impl ffi_store_qml::StoreQmlFacade {
    /// Read one store value through `prism::Store::get`; invalid variants map
    /// to an empty QVariant, like Python's StoreObject.value returning None.
    /// 经 `prism::Store::get` 读取一个 store 值；无效变体映射为空 QVariant，
    /// 与 Python 的 StoreObject.value 返回 None 相同。
    pub fn value(mut self: Pin<&mut Self>, key: &QString) -> QVariant {
        let store = Self::store_of(self.as_mut());
        unsafe { crate::ffi::prism_store_get_variant(store, key) }
    }

    /// Write one store value through `prism::Store::set` (force=false, like
    /// Python's StoreObject.setValue which calls plain set()). Returns true;
    /// the C++ set never fails for a live store.
    /// 经 `prism::Store::set` 写入一个 store 值（force=false，与 Python 的
    /// StoreObject.setValue 调普通 set() 相同）。返回 true；活动 store 上的
    /// C++ set 不会失败。
    pub fn set_value(mut self: Pin<&mut Self>, key: &QString, value: &QVariant) -> bool {
        let store = Self::store_of(self.as_mut());
        unsafe { crate::ffi::prism_store_set_variant(store, key, value, false) };
        true
    }

    /// Point-in-time state copy as parallel key/value lists, mirroring
    /// Python's snapshot(); see the bridge comment for the split.
    /// 当前状态的时刻副本，以平行键/值列表表示，镜像 Python 的 snapshot()；
    /// 拆分原因见桥接处注释。


    // The installed store address lives in the facade object itself: install()
    // stashes it there so every invokable resolves through the same pointer
    // the connect used. Storing a raw address is safe because register_qml
    // forgets the Store only after a successful install.
    // 已安装的 store 地址存放在门面对象本身：install() 把它存入其中，使每个
    // invokable 都经 connect 所用的同一指针解析。存裸地址是安全的，因为
    // register_qml 只在安装成功后才 forget 该 Store。
    fn store_of(mut facade: Pin<&mut Self>) -> *mut ffi::Store {
        // The address was stashed by prism_store_facade_install from a
        // UniquePtr<Store> verified non-null; register_qml forgets the Store
        // after a successful install, keeping it alive for every call.
        // 地址由 prism_store_facade_install 从验证过非空的 UniquePtr<Store>
        // 存入；register_qml 在安装成功后 forget 该 Store，使其在每次调用期间
        // 保持存活。
        let rust: Pin<&mut StoreQmlFacadeRust> =
            cxx_qt::CxxQtType::rust_mut(facade.as_mut());
        rust.store_ptr as *mut ffi::Store
    }
}


/// Write the install-time pair into one facade's backing struct. The C++
/// backing struct embeds the Rust struct at offset zero (single inheritance,
/// no virtual bases), so a shared reference to the QObject is also a shared
/// reference to its Rust struct; install writes once before any call and the
/// engine never moves the struct afterwards.
/// 把安装时的键值对写入门面的后备结构体。C++ 后备结构体在偏移零处内嵌 Rust
/// 结构体（单继承、无虚基类），因此门面对象的共享引用也是其 Rust 结构体的共享
/// 引用；install 在任何调用前写入一次，之后引擎不再移动该结构体。
fn prism_store_facade_set_ptr(
    facade: &ffi_store_qml::StoreQmlFacade,
    store_ptr: usize,
    handle_id: usize,
) {
    // Safety: install() runs exactly once per facade, before any reader of
    // these fields exists; no other &mut alias is live at this point.
    // 安全性：每个门面恰好运行一次 install，且在这些字段的任何读者存在之前；
    // 此时没有其他活动的 &mut 别名。
    let rust: *mut StoreQmlFacadeRust =
        facade as *const ffi_store_qml::StoreQmlFacade
            as *mut StoreQmlFacadeRust;
    unsafe {
        (*rust).store_ptr = store_ptr;
        (*rust).handle_id = handle_id;
    }
}
