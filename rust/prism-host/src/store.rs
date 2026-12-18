// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over `prism::Store`.
//! `prism::Store` 的类型化门面。

use std::marker::PhantomData;
use std::pin::Pin;
use std::ptr;

use cxx::UniquePtr;
use cxx_qt_lib::QString;

use crate::callbacks::run_guarded;
use crate::bridge_services::ffi_services as ffi;

/// One store value. `Null` is used for missing values and the old value of a
/// first-time watch callback. `I32` maps to `QVariant(int)` and `I64` to
/// `QVariant(qlonglong)`; the variant read back follows the stored `QVariant`
/// type, except that model rows map in-range `qlonglong` cells to `I32`.
/// 一个 store 值。`Null` 用于缺失值和首次 watch 的旧值。`I32` 对应
/// `QVariant(int)`，`I64` 对应 `QVariant(qlonglong)`；读回的变体跟随所存
/// `QVariant` 的类型，但模型行会把 i32 范围内的 `qlonglong` 单元格映射为 `I32`。
#[derive(Clone, Debug, PartialEq)]
pub enum StoreValue {
    Null,
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    String(String),
}

impl StoreValue {
    // Kind codes match `partsOf` in shim_services.cpp.
    // kind 编码与 shim_services.cpp 的 `partsOf` 一致。
    fn from_parts(kind: i32, bool_value: bool, int_value: i32, int64_value: i64,
                  real_value: f64, string_value: &QString) -> Self {
        match kind {
            1 => Self::Bool(bool_value),
            2 => Self::I32(int_value),
            3 => Self::F64(real_value),
            4 => Self::String(string_value.to_string()),
            5 => Self::I64(int64_value),
            _ => Self::Null,
        }
    }
}

/// Typed facade over `prism::Store`. Methods use a shared borrow; the store is
/// a single-threaded GUI-side object and the C++ side provides interior
/// mutability.
/// `prism::Store` 的类型化门面。方法使用共享借用；store 是 GUI 侧单线程对象，
/// 可变性由 C++ 侧提供。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::Store>();
/// ```
pub struct Store {
    inner: UniquePtr<ffi::Store>,
}

impl Store {
    pub fn new(name: &str) -> Result<Self, String> {
        let inner = crate::bridge_services::ffi_services::prism_store_new(&QString::from(name));
        if inner.is_null() {
            Err("prism::Store construction failed".to_owned())
        } else {
            Ok(Self { inner })
        }
    }

    fn raw(&self) -> *mut ffi::Store {
        self.inner
            .as_ref()
            .map(|store| store as *const ffi::Store as *mut ffi::Store)
            .unwrap_or(ptr::null_mut())
    }

    fn raw_const(&self) -> *const ffi::Store {
        self.inner
            .as_ref()
            .map(|store| store as *const ffi::Store)
            .unwrap_or(ptr::null())
    }

    pub fn define(&self, key: &str, default: Option<StoreValue>) {
        let key = QString::from(key);
        let store = self.raw();
        match default {
            Some(StoreValue::Bool(value)) => unsafe {
                crate::bridge_services::ffi_services::prism_store_define_bool(store, &key, value);
            },
            Some(StoreValue::I32(value)) => unsafe {
                crate::bridge_services::ffi_services::prism_store_define_i32(store, &key, value);
            },
            Some(StoreValue::I64(value)) => unsafe {
                crate::bridge_services::ffi_services::prism_store_define_i64(store, &key, value);
            },
            Some(StoreValue::F64(value)) => unsafe {
                crate::bridge_services::ffi_services::prism_store_define_f64(store, &key, value);
            },
            Some(StoreValue::String(value)) => unsafe {
                crate::bridge_services::ffi_services::prism_store_define_string(store, &key, &QString::from(value.as_str()));
            },
            Some(StoreValue::Null) | None => unsafe {
                crate::bridge_services::ffi_services::prism_store_define(store, &key);
            },
        }
    }

    pub fn get(&self, key: &str) -> Option<StoreValue> {
        let key = QString::from(key);
        let store = self.raw_const();
        let kind = unsafe { crate::bridge_services::ffi_services::prism_store_get_kind(store, &key) };
        match kind {
            1 => Some(StoreValue::Bool(unsafe {
                crate::bridge_services::ffi_services::prism_store_get_bool(store, &key)
            })),
            2 => Some(StoreValue::I32(unsafe {
                crate::bridge_services::ffi_services::prism_store_get_i32(store, &key)
            })),
            3 => Some(StoreValue::F64(unsafe {
                crate::bridge_services::ffi_services::prism_store_get_f64(store, &key)
            })),
            4 => Some(StoreValue::String(unsafe {
                crate::bridge_services::ffi_services::prism_store_get_string(store, &key).to_string()
            })),
            5 => Some(StoreValue::I64(unsafe {
                crate::bridge_services::ffi_services::prism_store_get_i64(store, &key)
            })),
            _ => None,
        }
    }

    pub fn set(&self, key: &str, value: StoreValue, force: bool) {
        let key = QString::from(key);
        let store = self.raw();
        match value {
            StoreValue::Bool(value) => unsafe {
                crate::bridge_services::ffi_services::prism_store_set_bool(store, &key, value, force);
            },
            StoreValue::I32(value) => unsafe {
                crate::bridge_services::ffi_services::prism_store_set_i32(store, &key, value, force);
            },
            StoreValue::I64(value) => unsafe {
                crate::bridge_services::ffi_services::prism_store_set_i64(store, &key, value, force);
            },
            StoreValue::F64(value) => unsafe {
                crate::bridge_services::ffi_services::prism_store_set_f64(store, &key, value, force);
            },
            StoreValue::String(value) => unsafe {
                crate::bridge_services::ffi_services::prism_store_set_string(
                    store, &key, &QString::from(value.as_str()), force,
                );
            },
            StoreValue::Null => unsafe {
                crate::bridge_services::ffi_services::prism_store_set_null(store, &key, force);
            },
        }
    }

    pub fn reset(&self, key: Option<&str>) {
        unsafe {
            crate::bridge_services::ffi_services::prism_store_reset(self.raw(), &QString::from(key.unwrap_or("")));
        }
    }

    pub fn batch(&self) -> BatchGuard<'_> {
        BatchGuard {
            _guard: unsafe { crate::bridge_services::ffi_services::prism_store_batch(self.raw()) },
            _store: PhantomData,
        }
    }

    pub fn watch<F>(&self, key: &str, callback: F) -> WatchGuard<'_>
    where
        F: Fn(StoreValue, StoreValue) + 'static,
    {
        let callback = Box::new(WatchCallback::new(callback));
        let token = unsafe {
            crate::bridge_services::ffi_services::prism_store_watch(self.raw(), &QString::from(key), callback)
        };
        WatchGuard {
            token,
            _store: PhantomData,
        }
    }

    pub fn watch_all<F>(&self, callback: F) -> WatchGuard<'_>
    where
        F: Fn(&str, StoreValue, StoreValue) + 'static,
    {
        let callback = Box::new(GlobalWatchCallback::new(callback));
        let token = unsafe { crate::bridge_services::ffi_services::prism_store_watch_all(self.raw(), callback) };
        WatchGuard {
            token,
            _store: PhantomData,
        }
    }
}

/// RAII batch guard; dropping it ends the C++ `prism::BatchGuard`.
/// RAII 批量守卫；drop 时结束 C++ `prism::BatchGuard`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::BatchGuard<'static>>();
/// ```
pub struct BatchGuard<'a> {
    _guard: UniquePtr<ffi::BatchGuard>,
    _store: PhantomData<&'a Store>,
}

/// RAII unwatch guard; dropping it cancels the C++ watcher.
/// RAII 取消监听守卫；drop 时取消 C++ watcher。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::WatchGuard<'static>>();
/// ```
pub struct WatchGuard<'a> {
    token: u64,
    _store: PhantomData<&'a Store>,
}

impl Drop for WatchGuard<'_> {
    fn drop(&mut self) {
        // Safety: `token` was returned by this store's `watch`/`watchAll`, and
        // the guard borrows the store, so the watcher is still registered and
        // the captured `this` is alive. The bridge function is `unsafe`
        // because a forged or stale token would run a dangling C++ lambda.
        // 安全性：`token` 由该 store 的 `watch`/`watchAll` 返回，且守卫借用
        // 着 store，watcher 仍注册、被捕获的 `this` 仍存活。桥接函数是
        // `unsafe` 的，因为伪造或过期的 token 会执行悬垂的 C++ lambda。
        unsafe {
            crate::bridge_services::ffi_services::prism_store_unwatch(self.token);
        }
    }
}

#[doc(hidden)]
pub struct WatchCallback(Box<dyn Fn(StoreValue, StoreValue) + 'static>);

impl WatchCallback {
    pub(crate) fn new<F: Fn(StoreValue, StoreValue) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn call(
        &self,
        new_kind: i32,
        new_bool: bool,
        new_int: i32,
        new_int64: i64,
        new_real: f64,
        new_string: &QString,
        old_kind: i32,
        old_bool: bool,
        old_int: i32,
        old_int64: i64,
        old_real: f64,
        old_string: &QString,
    ) {
        let new_value =
            StoreValue::from_parts(new_kind, new_bool, new_int, new_int64,
                                   new_real, new_string);
        let old_value =
            StoreValue::from_parts(old_kind, old_bool, old_int, old_int64,
                                   old_real, old_string);
        run_guarded("store.watch", || (self.0)(new_value, old_value));
    }
}

#[doc(hidden)]
pub struct GlobalWatchCallback(Box<dyn Fn(&str, StoreValue, StoreValue) + 'static>);

impl GlobalWatchCallback {
    pub(crate) fn new<F: Fn(&str, StoreValue, StoreValue) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn call(
        &self,
        key: &QString,
        new_kind: i32,
        new_bool: bool,
        new_int: i32,
        new_int64: i64,
        new_real: f64,
        new_string: &QString,
        old_kind: i32,
        old_bool: bool,
        old_int: i32,
        old_int64: i64,
        old_real: f64,
        old_string: &QString,
    ) {
        let key = key.to_string();
        let new_value =
            StoreValue::from_parts(new_kind, new_bool, new_int, new_int64,
                                   new_real, new_string);
        let old_value =
            StoreValue::from_parts(old_kind, old_bool, old_int, old_int64,
                                   old_real, old_string);
        run_guarded("store.watchAll", || (self.0)(&key, new_value, old_value));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{Store, StoreValue};

    // 2^32 does not fit i32, so it must stay I64 through define/set/get and
    // both watch values instead of reading back as Null.
    // 2^32 放不进 i32，因此 define/set/get 与 watch 的新旧值都必须保持为
    // I64，而不是读回 Null。
    #[test]
    fn i64_round_trips_through_get_and_watch() {
        const BIG: i64 = 4_294_967_296;
        let store = Store::new("i64-test").expect("store construction failed");
        store.define("big", Some(StoreValue::I64(BIG)));
        assert_eq!(store.get("big"), Some(StoreValue::I64(BIG)));

        let seen = Rc::new(RefCell::new(Vec::new()));
        {
            let seen = Rc::clone(&seen);
            let _guard = store.watch("big", move |new, old| {
                seen.borrow_mut().push((new, old));
            });
            store.set("big", StoreValue::I64(-BIG), false);
        }
        assert_eq!(store.get("big"), Some(StoreValue::I64(-BIG)));
        assert_eq!(
            *seen.borrow(),
            vec![(StoreValue::I64(-BIG), StoreValue::I64(BIG))]
        );

        store.reset(Some("big"));
        assert_eq!(store.get("big"), Some(StoreValue::I64(BIG)));
    }
}

// ==================== QML facade QML 门面 ====================

use crate::store_qml::ffi_store_qml as _store_qml_ffi;

impl Store {
    /// Register this store as the QML context property `name`, mirroring
    /// Python's `Store.as_qml()` plus the engine registration that follows it.
    /// The facade is a cxx-qt QObject exposing the `name` property, the
    /// `value(key)` / `setValue(key, value)` / `snapshot()` invokables and a
    /// `changed(key, newValue, oldValue)` signal forwarded from this store's
    /// Qt signals; QML reads and writes through it and receives notifications.
    /// The handle is consumed: afterwards the QML engine owns both the facade
    /// and the underlying store, exactly like Python retaining its wrapper
    /// until `close()`.
    /// 把本 store 注册为 QML 上下文属性 `name`，镜像 Python 的
    /// `Store.as_qml()` 及其后的引擎注册。门面是暴露 `name` 属性、
    /// `value(key)` / `setValue(key, value)` / `snapshot()` invokable 与
    /// `changed(key, newValue, oldValue)` 信号（由本 store 的 Qt 信号转发）的
    /// cxx-qt QObject；QML 经它读写并收到通知。句柄被消费：此后 QML 引擎同时
    /// 拥有门面与底层 store，与 Python 保留包装直到 `close()` 相同。
    pub fn register_qml(self, app: &mut crate::App, name: &str) -> bool {
        // Construct the QObject on the C++ side, then pin it in place: the
        // allocation is heap-stable, so the Pin address stays valid for the
        // whole registration. The install call borrows the object by shared
        // reference; nothing else may drop it while the borrow is live.
        // 在 C++ 侧构造 QObject，然后原地固定：分配在堆上保持稳定，因此 Pin
        // 地址在整个注册期间有效。install 以共享引用借用该对象；借用存活期间
        // 不得有其他持有者释放它。
        let facade_ptr = unsafe { _store_qml_ffi::prism_store_facade_create() };
        if facade_ptr.is_null() {
            return false;
        }
        let mut facade: Pin<Box<crate::StoreQmlFacade>> = unsafe {
            Pin::new_unchecked(Box::from_raw(facade_ptr))
        };
        let store_ptr = self.raw() as usize;
        // Write the store address into the backing struct first, through the
        // inherent Pin-based setter (the C++ object holds its Rust struct
        // behind a heap Box member, so no cast of the object address reaches
        // it). Safety: the box owns the object exclusively here; the mutable
        // borrow ends before install() takes its shared borrow.
        // 先把 store 地址经固有 Pin setter 写进后备结构体（C++ 对象经堆上
        // Box 成员持有其 Rust 结构体，因此对对象地址做转换够不到它）。安全
        // 性：此刻 box 独占该对象；可变借用在 install() 取得共享借用前结束。
        crate::StoreQmlFacade::set_store_ptr(Pin::as_mut(&mut facade), store_ptr);
        let installed = unsafe {
            // The two bridge modules declare their opaque Store as separate
            // zero-sized Rust types over the same C++ object; the transmute
            // bridges them (both are repr(transparent) ZSTs). The receiver's
            // UniquePtr keeps that object alive across the call.
            // 两个桥接模块把各自的不透明 Store 声明为覆盖同一 C++ 对象的独立
            // 零大小 Rust 类型；transmute 在两者间转接（均为 repr(transparent)
            // 的 ZST）。接收者的 UniquePtr 使该对象存活越过本次调用。
            let store_ref: &_store_qml_ffi::Store =
                std::mem::transmute::<&ffi::Store, &_store_qml_ffi::Store>(
                    &*self.raw_const(),
                );
            _store_qml_ffi::prism_store_facade_install(
                crate::rootqml::app_address(app),
                store_ref,
                &QString::from(name),
                &*facade,
            )
        };
        if !installed {
            // The engine never took the facade; dropping the box drops the
            // QObject, and this method's receiver drop frees the store — the
            // same outcome as Python raising at as_qml()/registration time.
            // 引擎没有接管门面；drop 这个 box 释放 QObject，本方法的接收者
            // drop 释放 store——与 Python 在 as_qml()/注册时抛错的结果相同。
            return false;
        }
        // Ownership of the facade transferred to the engine. Keep the store
        // alive alongside it: the connect and every invokable borrow it until
        // the App tears down, exactly like Python retaining its wrapper.
        // Remember the store address so bind_qml and the facade callbacks can
        // resolve it again after this method forgets its receiver.
        // 门面所有权已交给引擎。让 store 随其共存：connect 与每个 invokable
        // 都会借用它直到 App 拆解，与 Python 保留包装的行为相同。记住 store
        // 地址，使 bind_qml 与门面回调在本方法 forget 接收者之后仍能解析它。
        INSTALLED_FACADE_HANDLES.with(|handles| {
            handles.borrow_mut().insert(store_ptr);
        });
        std::mem::forget(self);
        true
    }
    /// mirroring Python's `Store.values()` snapshot: read keys then values
    /// back-to-back (both run synchronously on the GUI thread). Empty before
    /// [`Store::register_qml`] or for an uninstalled store.
    /// Return one stable bindable object for a key, mirroring Python's
    /// `Store.bind(key)` (`python/state/store.py`): repeated calls for the same
    /// key hand back the same object, whose `value` property carries notify so
    /// QML can declare real bindings against it. Returns `None` when the store
    /// has no QML engine to own the object.
    /// 为一个键返回稳定的可绑定对象，镜像 Python 的 `Store.bind(key)`
    /// （`python/state/store.py`）：同一键的重复调用交回同一个对象，其
    /// `value` 属性携带 notify，因此 QML 可以对它声明真正的绑定。没有可供
    /// 引擎持有该对象的 QML 引擎时返回 `None`。
    pub fn bind_qml(&mut self, key: &str) -> Option<crate::StoreBinding> {
        if self.raw().is_null() {
            return None;
        }
        // Reuse the cached object for this key, exactly like Python's
        // per-key binding cache. One App per process makes the thread-local
        // slot exact, same as the installed-facade registry below.
        // 复用本键已缓存的对象，与 Python 的按键绑定缓存一致。每进程一个
        // App，线程本地槽位因此精确，与下方已安装门面登记表相同。
        let store_address = self.raw() as usize;
        if let Some(handle) = STORE_BINDING_CACHE.with(|cache| {
            cache
                .borrow()
                .get(&(store_address, key.to_owned()))
                .copied()
        }) {
            return Some(crate::StoreBinding {
                store_ptr: store_address,
                object: handle,
            });
        }
        // Construct on the C++ side and pin in place, then stash the raw
        // address and key through the inherent setter before the object is
        // handed anywhere — the same order register_qml uses for the facade.
        // 在 C++ 侧构造并原地固定，随后在对象被交出去之前经固有 setter 存入
        // 裸地址与键——与 register_qml 处理门面的顺序一致。
        let raw_ptr = unsafe { crate::bridge_services::ffi_services::prism_store_binding_create() };
        if raw_ptr == 0 {
            return None;
        }
        let ptr = raw_ptr as *mut _store_qml_ffi::StoreBinding;
        if ptr.is_null() {
            return None;
        }
        let mut object: Pin<Box<_store_qml_ffi::StoreBinding>> = unsafe {
            Pin::new_unchecked(Box::from_raw(ptr))
        };
        _store_qml_ffi::StoreBinding::set_store_ptr(
            Pin::as_mut(&mut object),
            self.raw() as usize,
            &QString::from(key),
        );
        // Register the observation before the object can reach QML, so the
        // first store mutation after binding already notifies it.
        // 在对象可能到达 QML 之前登记观察，使绑定后的首次 store 变更即通知它。
        let watched = unsafe {
            crate::bridge_services::ffi_services::prism_store_binding_watch(self.raw(), &QString::from(key))
        };
        if !watched {
            return None;
        }
        // The QObject leaks into the engine's ownership from here on: QML
        // holds it through the returned handle until close() or teardown.
        // Dropping this Pin would delete the C++ object out from under QML.
        // 从这里起该 QObject 进入引擎所有权：QML 经返回句柄持有它直到
        // close() 或拆除。drop 这个 Pin 会在 QML 之下删除 C++ 对象。
        std::mem::forget(object);
        STORE_BINDING_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .insert((store_address, key.to_owned()), ptr as usize);
        });
        Some(crate::StoreBinding {
            store_ptr: store_address,
            object: ptr as usize,
        })
    }

    /// A point-in-time copy of the whole store, mirroring Python's
    /// `StoreObject.snapshot()` (which returns `values()` as a QVariantMap).
    /// The C++ shim assembles the map in one pass on the GUI thread; empty
    /// before [`Store::register_qml`] or for an unregistered store.
    /// 整个 store 的时刻副本，镜像 Python 的 `StoreObject.snapshot()`（把
    /// `values()` 以 QVariantMap 返回）。C++ shim 在 GUI 线程一次性组装该
    /// 映射；[`Store::register_qml`] 之前或未注册的 store 为空。
    pub fn snapshot(&self) -> Vec<(String, crate::ffi::QVariant)> {
        self.snapshot_map()
            .map(|map| {
                map.iter()
                    .map(|(key, value)| (key.to_string(), value.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A copy of the live store map, or None when the store was never
    /// registered through [`Store::register_qml`]; the C++ side fills it
    /// synchronously on the GUI thread.
    /// 活动 store 映射的副本；未经 [`Store::register_qml`] 注册时为 None。
    /// C++ 侧在 GUI 线程同步填充它。
    fn snapshot_map(&self) -> Option<ffi::QMap_QString_QVariant> {
        Self::is_registered(self)?;
        // Safety: the returned map owns its data (cxx-qt moves it across);
        // Store::values() stays alive until the next mutation and none runs
        // between this call and the C++ read.
        // 安全性：返回的映射持有自己的数据（cxx-qt 移动过界）；
        // Store::values() 保活到下次变更，本调用到 C++ 读取之间没有变更。
        Some(unsafe { crate::bridge_services::ffi_services::prism_store_facade_snapshot(self.raw()) })
    }

    /// Whether this store went through [`Store::register_qml`], so its QML
    /// facade — and with it the connect and every invokable — is alive.
    /// 本 store 是否经 [`Store::register_qml`] 注册，即其 QML 门面（连同
    /// connect 与每个 invokable）是否存活。
    fn is_registered(store: &Store) -> Option<()> {
        INSTALLED_FACADE_HANDLES
            .with(|handles| handles.borrow().contains(&(store.raw() as usize)).then_some(()))
    }
}

/// A stable handle to one per-key binding object created by
/// [`Store::bind_qml`], mirroring Python's `Store.bind(key)` return value. QML
/// reads `value`, writes through `setValue`, and stops observing with `close`
/// on the underlying object; this handle only carries its addresses so the
/// store can hand the same object back for repeated binds of one key. The
/// object itself outlives this handle until `close()` or App teardown.
/// 指向 [`Store::bind_qml`] 创建的一个按键绑定对象的稳定句柄，镜像 Python 的
/// `Store.bind(key)` 返回值。QML 在底层对象上读 `value`、经 `setValue` 写入、
/// 以 `close` 停止观察；本句柄只承载其地址，使 store 能对同一键的重复 bind
/// 交回同一个对象。对象本身比本句柄活得更久，直到 `close()` 或 App 拆除。
#[derive(Clone, Copy, Debug)]
pub struct StoreBinding {
    pub(crate) store_ptr: usize,
    pub(crate) object: usize,
}

impl StoreBinding {
    /// Raw address of the binding QObject this handle refers to; never zero
    /// for a handle returned by [`Store::bind_qml`].
    /// 本句柄所指绑定 QObject 的裸地址；[`Store::bind_qml`] 返回的句柄绝不为零。
    pub fn address(&self) -> usize {
        self.object
    }

    /// Raw address of the observed `prism::Store`.
    /// 被观察的 `prism::Store` 的裸地址。
    pub fn store_address(&self) -> usize {
        self.store_ptr
    }
}

thread_local! {
    /// Binding objects per (raw store address, key), filled by bind_qml; the
    /// GUI-thread-only table that mirrors Python's per-key binding cache.
    /// 每个 (裸 store 地址, 键) 的绑定对象，由 bind_qml 填入；镜像 Python
    /// 按键绑定缓存的仅 GUI 线程表。
    static STORE_BINDING_CACHE: std::cell::RefCell<std::collections::HashMap<
        (usize, String),
        usize,
    >> = std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// Raw store addresses of registered stores, filled by register_qml;
    /// GUI-thread only like every other store entry.
    /// 已注册 store 的裸地址集合，由 register_qml 填充；与所有其他 store 条目
    /// 一样仅在 GUI 线程访问。
    static INSTALLED_FACADE_HANDLES: std::cell::RefCell<std::collections::HashSet<usize>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}
