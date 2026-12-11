// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over the process-wide `prism::ConfigManager` singleton.
//! 进程级 `prism::ConfigManager` 单例的类型化门面。
//!
//! `ConfigManager` is a process singleton. [`ConfigManager::initialize`] attaches
//! to the path the App was created with and is a no-op when that path and the
//! appearance flag already match; a conflicting second initialization is fatal
//! by prism's own contract, exactly like the C++ API.
//! `ConfigManager` 是进程单例。[`ConfigManager::initialize`] 挂到 App 创建时使用
//! 的路径上；路径与外观开关一致时为空操作，参数冲突的第二次初始化会按 prism
//! 自身契约终止进程，与 C++ API 相同。
//!
//! The handle is neither `Send` nor `Sync`: it talks to Qt state owned by the
//! thread that created the App.
//! 句柄既不是 `Send` 也不是 `Sync`：它访问的是创建 App 的线程所持有的 Qt 状态。

use std::marker::PhantomData;
use std::rc::Rc;

use cxx_qt_lib::QString;

use crate::ffi;

/// Handle to the process-wide config manager.
/// 进程级配置管理器的句柄。
pub struct ConfigManager {
    // Rc is !Send + !Sync, so the handle cannot leave the App thread.
    // Rc 是 !Send + !Sync，保证句柄不能离开 App 所在线程。
    _not_send_sync: PhantomData<Rc<()>>,
}

impl ConfigManager {
    /// Attach to the process config manager at `config_path`.
    /// 在 `config_path` 上挂接进程配置管理器。
    ///
    /// Call this after [`App::new`](crate::App::new) and pass the same path and
    /// `persist_appearance` value the App was created with. A different pair is
    /// a fatal conflict inside prism.
    /// 在 [`App::new`](crate::App::new) 之后调用，并传入与 App 创建时相同的路径和
    /// `persist_appearance`。不同的一组参数会在 prism 内部触发致命冲突。
    pub fn initialize(config_path: &str, persist_appearance: bool) -> Self {
        ffi::prism_config_initialize(&QString::from(config_path), persist_appearance);
        Self {
            _not_send_sync: PhantomData,
        }
    }

    /// Absolute config file path in use.
    /// 当前使用的配置文件绝对路径。
    pub fn config_path(&self) -> String {
        ffi::prism_config_path().to_string()
    }

    /// Whether appearance fields (theme/skin/language/accent) are persisted.
    /// 外观字段（主题/皮肤/语言/强调色）是否参与持久化。
    pub fn appearance_persistence_enabled(&self) -> bool {
        ffi::prism_config_appearance_persistence_enabled()
    }

    /// Whether a write is still queued or running.
    /// 是否仍有写入在排队或执行。
    pub fn persistence_pending(&self) -> bool {
        ffi::prism_config_persistence_pending()
    }

    /// Wait for all queued writes, up to `timeout_ms`. Returns true when the
    /// manager is fully settled.
    /// 等待全部排队写入完成，最长 `timeout_ms`；完全落定后返回 true。
    pub fn wait_for_persistence(&self, timeout_ms: i32) -> bool {
        ffi::prism_config_wait_for_persistence(timeout_ms)
    }

    pub fn theme(&self) -> String {
        ffi::prism_config_theme().to_string()
    }

    pub fn set_theme(&self, value: &str) {
        ffi::prism_config_set_theme(&QString::from(value));
    }

    pub fn lazy_loading(&self) -> bool {
        ffi::prism_config_lazy_loading()
    }

    pub fn set_lazy_loading(&self, value: bool) {
        ffi::prism_config_set_lazy_loading(value);
    }

    pub fn accent_color(&self) -> String {
        ffi::prism_config_accent_color().to_string()
    }

    pub fn set_accent_color(&self, value: &str) {
        ffi::prism_config_set_accent_color(&QString::from(value));
    }
}
