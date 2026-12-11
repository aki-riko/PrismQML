// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over `prism::Store`.
//! `prism::Store` 的类型化门面。

use std::marker::PhantomData;
use std::ptr;

use cxx::UniquePtr;
use cxx_qt_lib::QString;

use crate::callbacks::run_guarded;
use crate::ffi;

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
/// assert_send::<prism_host::Store>();
/// ```
pub struct Store {
    inner: UniquePtr<ffi::Store>,
}

impl Store {
    pub fn new(name: &str) -> Result<Self, String> {
        let inner = ffi::prism_store_new(&QString::from(name));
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
                ffi::prism_store_define_bool(store, &key, value);
            },
            Some(StoreValue::I32(value)) => unsafe {
                ffi::prism_store_define_i32(store, &key, value);
            },
            Some(StoreValue::I64(value)) => unsafe {
                ffi::prism_store_define_i64(store, &key, value);
            },
            Some(StoreValue::F64(value)) => unsafe {
                ffi::prism_store_define_f64(store, &key, value);
            },
            Some(StoreValue::String(value)) => unsafe {
                ffi::prism_store_define_string(store, &key, &QString::from(value.as_str()));
            },
            Some(StoreValue::Null) | None => unsafe {
                ffi::prism_store_define(store, &key);
            },
        }
    }

    pub fn get(&self, key: &str) -> Option<StoreValue> {
        let key = QString::from(key);
        let store = self.raw_const();
        let kind = unsafe { ffi::prism_store_get_kind(store, &key) };
        match kind {
            1 => Some(StoreValue::Bool(unsafe {
                ffi::prism_store_get_bool(store, &key)
            })),
            2 => Some(StoreValue::I32(unsafe {
                ffi::prism_store_get_i32(store, &key)
            })),
            3 => Some(StoreValue::F64(unsafe {
                ffi::prism_store_get_f64(store, &key)
            })),
            4 => Some(StoreValue::String(unsafe {
                ffi::prism_store_get_string(store, &key).to_string()
            })),
            5 => Some(StoreValue::I64(unsafe {
                ffi::prism_store_get_i64(store, &key)
            })),
            _ => None,
        }
    }

    pub fn set(&self, key: &str, value: StoreValue, force: bool) {
        let key = QString::from(key);
        let store = self.raw();
        match value {
            StoreValue::Bool(value) => unsafe {
                ffi::prism_store_set_bool(store, &key, value, force);
            },
            StoreValue::I32(value) => unsafe {
                ffi::prism_store_set_i32(store, &key, value, force);
            },
            StoreValue::I64(value) => unsafe {
                ffi::prism_store_set_i64(store, &key, value, force);
            },
            StoreValue::F64(value) => unsafe {
                ffi::prism_store_set_f64(store, &key, value, force);
            },
            StoreValue::String(value) => unsafe {
                ffi::prism_store_set_string(
                    store, &key, &QString::from(value.as_str()), force,
                );
            },
            StoreValue::Null => unsafe {
                ffi::prism_store_set_null(store, &key, force);
            },
        }
    }

    pub fn reset(&self, key: Option<&str>) {
        unsafe {
            ffi::prism_store_reset(self.raw(), &QString::from(key.unwrap_or("")));
        }
    }

    pub fn batch(&self) -> BatchGuard<'_> {
        BatchGuard {
            _guard: unsafe { ffi::prism_store_batch(self.raw()) },
            _store: PhantomData,
        }
    }

    pub fn watch<F>(&self, key: &str, callback: F) -> WatchGuard<'_>
    where
        F: Fn(StoreValue, StoreValue) + 'static,
    {
        let callback = Box::new(WatchCallback::new(callback));
        let token = unsafe {
            ffi::prism_store_watch(self.raw(), &QString::from(key), callback)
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
        let token = unsafe { ffi::prism_store_watch_all(self.raw(), callback) };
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
/// assert_send::<prism_host::BatchGuard<'static>>();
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
/// assert_send::<prism_host::WatchGuard<'static>>();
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
            ffi::prism_store_unwatch(self.token);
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
