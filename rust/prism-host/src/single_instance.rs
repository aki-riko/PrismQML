// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over `prism::SingleInstance`.
//! `prism::SingleInstance` 的类型化门面。

use cxx::UniquePtr;
use cxx_qt_lib::QString;

use crate::callbacks::run_guarded;
use crate::qobject;

/// Single-instance guard. `is_running()` is true when this process is a second
/// instance and the existing process was notified.
/// 单实例守卫。本进程是第二实例且已通知既有进程时，`is_running()` 为 true。
pub struct SingleInstance {
    inner: UniquePtr<qobject::SingleInstance>,
}

impl SingleInstance {
    pub fn new<F: Fn() + 'static>(
        app_id: &str,
        on_second_instance: F,
    ) -> Result<Self, String> {
        let callback = Box::new(SecondInstanceCallback::new(on_second_instance));
        let inner = qobject::prism_single_instance_new(
            &QString::from(app_id),
            callback,
        );
        if inner.is_null() {
            Err("prism::SingleInstance construction failed".to_owned())
        } else {
            Ok(Self { inner })
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner
            .as_ref()
            .map(|single| qobject::prism_single_instance_is_running(single))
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
