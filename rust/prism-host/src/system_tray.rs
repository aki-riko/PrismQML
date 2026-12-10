// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over `prism::SystemTrayIcon`.
//! `prism::SystemTrayIcon` 的类型化门面。
//!
//! Signal listeners are attached with `QObject::connect` on the C++ side and
//! live until the tray (owned by the App) is destroyed. Registering the same
//! signal again adds another listener, matching Qt signal semantics.
//! 信号监听通过 C++ 侧 `QObject::connect` 挂接，存活到 App 拥有的托盘被销毁；
//! 重复注册同一信号会追加监听器，与 Qt 信号语义一致。

use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt_lib::QString;

use crate::app::App;
use crate::callbacks::run_guarded;
use crate::ffi;

/// Message icon, matching `prism::MessageIcon`.
/// 通知图标，与 `prism::MessageIcon` 对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum MessageIcon {
    NoIcon = 0,
    Information = 1,
    Warning = 2,
    Critical = 3,
}

/// Options for [`SystemTray::add_action`], mirroring `prism::TrayActionOptions`.
/// [`SystemTray::add_action`] 的选项，与 `prism::TrayActionOptions` 对齐。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayActionOptions {
    pub action_id: String,
    pub icon: String,
    pub shortcut: String,
    pub checkable: bool,
    pub checked: bool,
    pub enabled: bool,
    pub tool_tip: String,
}

impl Default for TrayActionOptions {
    fn default() -> Self {
        Self {
            action_id: String::new(),
            icon: String::new(),
            shortcut: String::new(),
            checkable: false,
            checked: false,
            enabled: true,
            tool_tip: String::new(),
        }
    }
}

/// Typed facade over `prism::SystemTrayIcon`. The handle borrows the App, so it
/// cannot outlive it, and it is neither `Send` nor `Sync`.
/// `prism::SystemTrayIcon` 的类型化门面；句柄借用 App，不能比 App 活得久，
/// 且既不是 `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prism_host::SystemTray<'static>>();
/// ```
pub struct SystemTray<'a> {
    _app: &'a mut App,
    ptr: usize,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl<'a> SystemTray<'a> {
    pub(crate) fn new(app: &'a mut App, ptr: usize) -> Self {
        Self {
            _app: app,
            ptr,
            _not_send_sync: PhantomData,
        }
    }

    fn pin(&mut self) -> Pin<&mut ffi::SystemTray> {
        assert!(self.ptr != 0, "prism::SystemTrayIcon pointer is null");
        // Safety: the pointer comes from prism::App::createSystemTrayIcon and
        // the App is borrowed by this handle for its whole lifetime.
        // 安全性：指针来自 prism::App::createSystemTrayIcon，且本句柄在其整个
        // 生命周期内借用着 App。
        unsafe { Pin::new_unchecked(&mut *(self.ptr as *mut ffi::SystemTray)) }
    }

    fn raw(&self) -> &ffi::SystemTray {
        assert!(self.ptr != 0, "prism::SystemTrayIcon pointer is null");
        // Safety: same live object as `pin`, borrowed immutably.
        // 安全性：与 `pin` 相同的活动对象，此处为共享借用。
        unsafe { &*(self.ptr as *const ffi::SystemTray) }
    }
}

impl SystemTray<'_> {
    /// Set the tray icon.
    /// 设置托盘图标。
    pub fn set_icon(&mut self, icon: &str) {
        ffi::prism_tray_set_icon(self.pin(), &QString::from(icon));
    }

    /// Set the tray tooltip.
    /// 设置托盘提示文本。
    pub fn set_tool_tip(&mut self, tooltip: &str) {
        ffi::prism_tray_set_tool_tip(self.pin(), &QString::from(tooltip));
    }

    /// Add a menu action with a `'static` callback.
    /// 添加带 `'static` 回调的菜单项。
    pub fn add_action<F>(&mut self, text: &str, options: TrayActionOptions, callback: F)
    where
        F: Fn() + 'static,
    {
        ffi::prism_tray_add_action(
            self.pin(),
            &QString::from(text),
            Box::new(ActionTriggeredCallback::new(callback)),
            &QString::from(options.action_id),
            &QString::from(options.icon),
            &QString::from(options.shortcut),
            options.checkable,
            options.checked,
            options.enabled,
            &QString::from(options.tool_tip),
        );
    }

    /// Set the checked state of an action; false when the id is unknown.
    /// 设置菜单项选中状态；id 不存在时返回 false。
    pub fn set_action_checked(&mut self, action_id: &str, checked: bool) -> bool {
        ffi::prism_tray_set_action_checked(self.pin(), &QString::from(action_id), checked)
    }

    /// Set the enabled state of an action; false when the id is unknown.
    /// 设置菜单项启用状态；id 不存在时返回 false。
    pub fn set_action_enabled(&mut self, action_id: &str, enabled: bool) -> bool {
        ffi::prism_tray_set_action_enabled(self.pin(), &QString::from(action_id), enabled)
    }

    /// Add a separator to the tray menu.
    /// 在托盘菜单中添加分隔线。
    pub fn add_separator(&mut self) {
        ffi::prism_tray_add_separator(self.pin());
    }

    /// Show a notification. The probe only calls it; balloon display is not
    /// asserted.
    /// 显示通知。探针只验证调用不崩溃/不告警，不断言气泡实际显示。
    pub fn show_message(&mut self, title: &str, message: &str, icon: MessageIcon, msecs: i32) {
        ffi::prism_tray_show_message(
            self.pin(),
            &QString::from(title),
            &QString::from(message),
            icon as i32,
            msecs,
        );
    }

    /// Show the tray icon.
    /// 显示托盘图标。
    pub fn show(&mut self) {
        ffi::prism_tray_show(self.pin());
    }

    /// Hide the tray icon.
    /// 隐藏托盘图标。
    pub fn hide(&mut self) {
        ffi::prism_tray_hide(self.pin());
    }

    /// Whether a system tray is available on this desktop.
    /// 当前桌面是否有可用的系统托盘。
    pub fn is_available() -> bool {
        ffi::prism_tray_is_available()
    }

    /// Whether the tray menu is the PrismQML QML menu (vs native QMenu).
    /// 托盘菜单是否为 PrismQML 的 QML 菜单（而非原生 QMenu）。
    pub fn uses_prism_menu(&self) -> bool {
        ffi::prism_tray_uses_prism_menu(self.raw())
    }

    /// Register an `activated(reason)` listener.
    /// 注册 `activated(reason)` 监听器。
    pub fn on_activated<F>(&self, callback: F) -> bool
    where
        F: Fn(i32) + 'static,
    {
        ffi::prism_tray_set_activated_callback(
            self.raw(),
            Box::new(TrayActivatedCallback::new(callback)),
        )
    }

    /// Register a `messageClicked` listener.
    /// 注册 `messageClicked` 监听器。
    pub fn on_message_clicked<F>(&self, callback: F) -> bool
    where
        F: Fn() + 'static,
    {
        ffi::prism_tray_set_message_clicked_callback(
            self.raw(),
            Box::new(MessageClickedCallback::new(callback)),
        )
    }

    /// Run the real-tray self-check (selfcheck feature only). It shows the
    /// icon, triggers the callbacks, reads action state back, hides the icon
    /// and returns the failure count.
    /// 运行真实托盘自检（仅 selfcheck feature）：显示图标、触发回调、读回菜单
    /// 状态、隐藏图标并返回失败数。
    #[cfg(feature = "selfcheck")]
    pub fn run_tray_checks(&mut self) -> i32 {
        ffi::prism_host_run_tray_checks(self.pin())
    }
}

#[doc(hidden)]
pub struct ActionTriggeredCallback(Box<dyn Fn() + 'static>);

impl ActionTriggeredCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("systemTray.actionTriggered", || (self.0)());
    }
}

#[doc(hidden)]
pub struct TrayActivatedCallback(Box<dyn Fn(i32) + 'static>);

impl TrayActivatedCallback {
    pub(crate) fn new<F: Fn(i32) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, reason: i32) {
        run_guarded("systemTray.activated", || (self.0)(reason));
    }
}

#[doc(hidden)]
pub struct MessageClickedCallback(Box<dyn Fn() + 'static>);

impl MessageClickedCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("systemTray.messageClicked", || (self.0)());
    }
}
