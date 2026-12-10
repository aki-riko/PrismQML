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
use crate::qobject;

/// One store value. `Null` is used for missing values and the old value of a
/// first-time watch callback.
/// 一个 store 值。`Null` 用于缺失值和首次 watch 的旧值。
#[derive(Clone, Debug, PartialEq)]
pub enum StoreValue {
    Null,
    Bool(bool),
    I32(i32),
    F64(f64),
    String(String),
}

impl StoreValue {
    fn from_parts(kind: i32, bool_value: bool, int_value: i32, real_value: f64,
                  string_value: &QString) -> Self {
        match kind {
            1 => Self::Bool(bool_value),
            2 => Self::I32(int_value),
            3 => Self::F64(real_value),
            4 => Self::String(string_value.to_string()),
            _ => Self::Null,
        }
    }
}

/// Typed facade over `prism::Store`. Methods use a shared borrow; the store is
/// a single-threaded GUI-side object and the C++ side provides interior
/// mutability.
/// `prism::Store` 的类型化门面。方法使用共享借用；store 是 GUI 侧单线程对象，
/// 可变性由 C++ 侧提供。
pub struct Store {
    inner: UniquePtr<qobject::Store>,
}

impl Store {
    pub fn new(name: &str) -> Result<Self, String> {
        let inner = qobject::prism_store_new(&QString::from(name));
        if inner.is_null() {
            Err("prism::Store construction failed".to_owned())
        } else {
            Ok(Self { inner })
        }
    }

    fn raw(&self) -> *mut qobject::Store {
        self.inner
            .as_ref()
            .map(|store| store as *const qobject::Store as *mut qobject::Store)
            .unwrap_or(ptr::null_mut())
    }

    fn raw_const(&self) -> *const qobject::Store {
        self.inner
            .as_ref()
            .map(|store| store as *const qobject::Store)
            .unwrap_or(ptr::null())
    }

    pub fn define(&self, key: &str, default: Option<StoreValue>) {
        let key = QString::from(key);
        let store = self.raw();
        match default {
            Some(StoreValue::Bool(value)) => unsafe {
                qobject::prism_store_define_bool(store, &key, value);
            },
            Some(StoreValue::I32(value)) => unsafe {
                qobject::prism_store_define_i32(store, &key, value);
            },
            Some(StoreValue::F64(value)) => unsafe {
                qobject::prism_store_define_f64(store, &key, value);
            },
            Some(StoreValue::String(value)) => unsafe {
                qobject::prism_store_define_string(store, &key, &QString::from(value.as_str()));
            },
            Some(StoreValue::Null) | None => unsafe {
                qobject::prism_store_define(store, &key);
            },
        }
    }

    pub fn get(&self, key: &str) -> Option<StoreValue> {
        let key = QString::from(key);
        let store = self.raw_const();
        let kind = unsafe { qobject::prism_store_get_kind(store, &key) };
        match kind {
            1 => Some(StoreValue::Bool(unsafe {
                qobject::prism_store_get_bool(store, &key)
            })),
            2 => Some(StoreValue::I32(unsafe {
                qobject::prism_store_get_i32(store, &key)
            })),
            3 => Some(StoreValue::F64(unsafe {
                qobject::prism_store_get_f64(store, &key)
            })),
            4 => Some(StoreValue::String(unsafe {
                qobject::prism_store_get_string(store, &key).to_string()
            })),
            _ => None,
        }
    }

    pub fn set(&self, key: &str, value: StoreValue, force: bool) {
        let key = QString::from(key);
        let store = self.raw();
        match value {
            StoreValue::Bool(value) => unsafe {
                qobject::prism_store_set_bool(store, &key, value, force);
            },
            StoreValue::I32(value) => unsafe {
                qobject::prism_store_set_i32(store, &key, value, force);
            },
            StoreValue::F64(value) => unsafe {
                qobject::prism_store_set_f64(store, &key, value, force);
            },
            StoreValue::String(value) => unsafe {
                qobject::prism_store_set_string(
                    store, &key, &QString::from(value.as_str()), force,
                );
            },
            StoreValue::Null => unsafe {
                qobject::prism_store_set_null(store, &key, force);
            },
        }
    }

    pub fn reset(&self, key: Option<&str>) {
        unsafe {
            qobject::prism_store_reset(self.raw(), &QString::from(key.unwrap_or("")));
        }
    }

    pub fn batch(&self) -> BatchGuard<'_> {
        BatchGuard {
            _guard: unsafe { qobject::prism_store_batch(self.raw()) },
            _store: PhantomData,
        }
    }

    pub fn watch<F>(&self, key: &str, callback: F) -> WatchGuard<'_>
    where
        F: Fn(StoreValue, StoreValue) + 'static,
    {
        let callback = Box::new(WatchCallback::new(callback));
        let token = unsafe {
            qobject::prism_store_watch(self.raw(), &QString::from(key), callback)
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
        let token = unsafe { qobject::prism_store_watch_all(self.raw(), callback) };
        WatchGuard {
            token,
            _store: PhantomData,
        }
    }
}

/// RAII batch guard; dropping it ends the C++ `prism::BatchGuard`.
/// RAII 批量守卫；drop 时结束 C++ `prism::BatchGuard`。
pub struct BatchGuard<'a> {
    _guard: UniquePtr<qobject::BatchGuard>,
    _store: PhantomData<&'a Store>,
}

/// RAII unwatch guard; dropping it cancels the C++ watcher.
/// RAII 取消监听守卫；drop 时取消 C++ watcher。
pub struct WatchGuard<'a> {
    token: u64,
    _store: PhantomData<&'a Store>,
}

impl Drop for WatchGuard<'_> {
    fn drop(&mut self) {
        qobject::prism_store_unwatch(self.token);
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
        new_real: f64,
        new_string: &QString,
        old_kind: i32,
        old_bool: bool,
        old_int: i32,
        old_real: f64,
        old_string: &QString,
    ) {
        let new_value =
            StoreValue::from_parts(new_kind, new_bool, new_int, new_real, new_string);
        let old_value =
            StoreValue::from_parts(old_kind, old_bool, old_int, old_real, old_string);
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
        new_real: f64,
        new_string: &QString,
        old_kind: i32,
        old_bool: bool,
        old_int: i32,
        old_real: f64,
        old_string: &QString,
    ) {
        let key = key.to_string();
        let new_value =
            StoreValue::from_parts(new_kind, new_bool, new_int, new_real, new_string);
        let old_value =
            StoreValue::from_parts(old_kind, old_bool, old_int, old_real, old_string);
        run_guarded("store.watchAll", || (self.0)(&key, new_value, old_value));
    }
}
