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
use crate::bridge_services::ffi_services as ffi;

/// Single-instance guard. `is_running()` is true when this process is a second
/// instance and the existing process was notified.
/// 单实例守卫。本进程是第二实例且已通知既有进程时，`is_running()` 为 true。
pub struct SingleInstance {
    inner: UniquePtr<ffi::SingleInstance>,
    app_id: String,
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
        let inner = crate::bridge_services::ffi_services::prism_single_instance_new(&QString::from(app_id), callback);
        if inner.is_null() {
            Err("prism::SingleInstance construction failed".to_owned())
        } else {
            Ok(Self {
                inner,
                app_id: app_id.to_owned(),
            })
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner
            .as_ref()
            .map(|single| crate::bridge_services::ffi_services::prism_single_instance_is_running(single))
            .unwrap_or(true)
    }

    /// The application id this guard was constructed with, mirroring Python's
    /// `SingleInstance.app_id` property. Read back through the C++ getter so
    /// the value provably comes from the live prism object.
    /// 构造时传入的应用唯一标识，镜像 Python 的 `SingleInstance.app_id` 属性。
    /// 经 C++ getter 回读，使该值可证地来自活动的 prism 对象。
    pub fn app_id(&self) -> String {
        self.inner
            .as_ref()
            .map(|single| crate::bridge_services::ffi_services::prism_single_instance_app_id(single).to_string())
            .unwrap_or_else(|| self.app_id.clone())
    }

    /// Attempt to take the single-instance lock. Mirrors Python's
    /// `try_lock`: returns true when this process holds the lock (already, or
    /// now), false when another live process does. With the C++ `prism`
    /// backend the lock is decided at construction (`is_running`), so this
    /// reports that decision and never re-runs it — Python's stale-lock
    /// takeover has no C++ counterpart yet.
    /// 尝试获取单实例锁。镜像 Python 的 `try_lock`：本进程持有锁（此前或现在）
    /// 时返回 true，另一存活进程持有时返回 false。C++ `prism` 后端在构造时即
    /// 决定锁归属（`is_running`），因此这里只报告该决定而不重跑——Python 的陈旧
    /// 锁接管尚无 C++ 对应物。
    pub fn try_lock(&self) -> bool {
        !self.is_running()
    }

    /// Release the lock held by this guard, mirroring Python's `unlock`. The
    /// C++ destructor closes the IPC server and detaches the shared memory;
    /// this method consumes the guard to perform exactly that release while
    /// the App is still alive. Idempotent semantics come from consuming
    /// `self`, like Python's flag reset.
    /// 释放本守卫持有的锁，镜像 Python 的 `unlock`。C++ 析构会关闭 IPC server
    /// 并分离共享内存；本方法消费守卫以在 App 仍存活时执行完全相同的释放。
    /// 消费 `self` 带来与 Python 标志复位一致的幂等语义。
    pub fn unlock(self) {
        drop(self.inner);
    }

    /// Register an activate-requested listener: fired in the primary process
    /// when a second instance connects to its IPC server, mirroring Python's
    /// `activateRequested = Signal()`. Note the C++ delivery difference:
    /// `prism::SingleInstance` emits its existing `secondInstanceStarted`
    /// signal without an application-level ack round-trip, so a zombified
    /// primary keeps blocking new primaries here where Python would take over.
    /// 注册激活请求监听器：第二实例连入主实例 IPC server 时在主实例进程内触发，
    /// 镜像 Python 的 `activateRequested = Signal()`。注意 C++ 的投递差异：
    /// `prism::SingleInstance` 发出现有的 `secondInstanceStarted` 信号，没有
    /// 应用层 ack 往返，因此僵尸主实例在此仍会挡住新主实例，而 Python 会接管。
    pub fn on_activate_requested<F>(&self, callback: F) -> bool
    where
        F: Fn() + 'static,
    {
        let Some(single) = self.inner.as_ref() else {
            return false;
        };
        // Safety: same live object as the facade's other methods; the connect
        // lives until this guard is dropped.
        // 安全性：与门面其他方法相同的活动对象；connect 存活到本守卫被 drop。
        crate::bridge_services::ffi_services::prism_single_instance_set_activate_callback(
            single,
            Box::new(ActivateRequestedCallback::new(callback)),
        )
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

#[doc(hidden)]
pub struct ActivateRequestedCallback(Box<dyn Fn() + 'static>);

impl ActivateRequestedCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("singleInstance.activateRequested", || (self.0)());
    }
}
