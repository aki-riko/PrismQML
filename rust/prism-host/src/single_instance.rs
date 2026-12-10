// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over `prism::SingleInstance`.
//! `prism::SingleInstance` 的类型化门面。

use cxx::UniquePtr;
use cxx_qt_lib::QString;

use crate::app::App;
use crate::callbacks::run_guarded;
use crate::ffi;

/// Single-instance guard. `is_running()` is true when this process is a second
/// instance and the existing process was notified.
/// 单实例守卫。本进程是第二实例且已通知既有进程时，`is_running()` 为 true。
pub struct SingleInstance {
    inner: UniquePtr<ffi::SingleInstance>,
}

impl SingleInstance {
    /// Create the guard for `app_id`.
    /// 为 `app_id` 创建守卫。
    ///
    /// `app` proves that a `QApplication` already exists: the underlying
    /// `QLocalServer` / `QLocalSocket` path needs a `QCoreApplication` and an
    /// event loop. The first process must run [`App::exec`] for the
    /// second-instance callback to be delivered.
    /// `app` 用于证明 `QApplication` 已存在：底层的 `QLocalServer` /
    /// `QLocalSocket` 路径需要 `QCoreApplication` 与事件循环。首个进程必须运行
    /// [`App::exec`]，第二实例回调才会送达。
    ///
    /// [`App::exec`]: crate::App::exec
    pub fn new<F: Fn() + 'static>(
        _app: &App,
        app_id: &str,
        on_second_instance: F,
    ) -> Result<Self, String> {
        let callback = Box::new(SecondInstanceCallback::new(on_second_instance));
        let inner = ffi::prism_single_instance_new(&QString::from(app_id), callback);
        if inner.is_null() {
            Err("prism::SingleInstance construction failed".to_owned())
        } else {
            Ok(Self { inner })
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner
            .as_ref()
            .map(|single| ffi::prism_single_instance_is_running(single))
            .unwrap_or(true)
    }
}

#[doc(hidden)]
pub struct SecondInstanceCallback(Box<dyn Fn() + 'static>);

impl SecondInstanceCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("singleInstance.secondInstanceStarted", || (self.0)());
    }
}
