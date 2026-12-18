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

use cxx_qt_lib::{QString, QStringList, QVariant};

use crate::app::App;
use crate::callbacks::run_guarded;
use crate::bridge_services::ffi_services as ffi;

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

/// One data-backed submenu child for [`SystemTray::add_menu`], mirroring one
/// entry of Python's `addMenu(..., actions=[...])` list. The `action_id` is
/// what the QML menu dispatches back through `onQmlActionTriggered`; give
/// every child a distinct non-empty id when it should carry a callback
/// registered via [`SystemTray::add_action`].
/// [`SystemTray::add_menu`] 的一个数据驱动子菜单项，镜像 Python
/// `addMenu(..., actions=[...])` 列表中的一项。`action_id` 是 QML 菜单经
/// `onQmlActionTriggered` 分发回来的标识；需要携带回调的每个子项应给一个互不
/// 相同的非空 id，并用 [`SystemTray::add_action`] 注册。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TraySubmenuItem<'a> {
    pub action_id: &'a str,
    pub text: &'a str,
    pub icon: &'a str,
}

/// One property update for [`SystemTray::update_action`]. The C++ side wraps
/// it into the single-entry QVariantMap MenuCore's `updateAction` expects.
/// [`SystemTray::update_action`] 的一次属性更新。C++ 侧把它包装成 MenuCore
/// `updateAction` 期望的单条目 QVariantMap。
pub enum StorePropValue<'a> {
    Bool(bool),
    I32(i32),
    F64(f64),
    String(&'a str),
}

impl StorePropValue<'_> {
    fn to_variant(&self) -> QVariant {
        match self {
            Self::Bool(value) => QVariant::from(&(*value)),
            Self::I32(value) => QVariant::from(&(*value)),
            Self::F64(value) => QVariant::from(&(*value)),
            Self::String(value) => QVariant::from(&QString::from(*value)),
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
/// assert_send::<prismqml::SystemTray<'static>>();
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
        crate::bridge_services::ffi_services::prism_tray_set_icon(self.pin(), &QString::from(icon));
    }

    /// Set the tray tooltip.
    /// 设置托盘提示文本。
    pub fn set_tool_tip(&mut self, tooltip: &str) {
        crate::bridge_services::ffi_services::prism_tray_set_tool_tip(self.pin(), &QString::from(tooltip));
    }

    /// Read back the tray tooltip; empty when unset or the tray is gone.
    /// Mirrors Python's `SystemTray.toolTip()`.
    /// 回读托盘提示文本；未设置或托盘已消失时为空串。镜像 Python 的
    /// `SystemTray.toolTip()`。
    pub fn tool_tip(&self) -> String {
        crate::bridge_services::ffi_services::prism_tray_tool_tip(self.raw()).to_string()
    }

    /// Whether the tray icon is currently visible; false when the tray is
    /// gone. Mirrors Python's `SystemTray.isVisible()`.
    /// 托盘图标当前是否可见；托盘已消失时为 false。镜像 Python 的
    /// `SystemTray.isVisible()`。
    pub fn is_visible(&self) -> bool {
        crate::bridge_services::ffi_services::prism_tray_is_visible(self.raw())
    }

    /// Show or hide the tray icon. Mirrors Python's `SystemTray.setVisible`.
    /// 显示或隐藏托盘图标。镜像 Python 的 `SystemTray.setVisible`。
    pub fn set_visible(&mut self, visible: bool) {
        crate::bridge_services::ffi_services::prism_tray_set_visible(self.pin(), visible);
    }

    /// Whether the platform tray supports balloon messages. Mirrors Python's
    /// static `SystemTray.supportsMessages()` (`QSystemTrayIcon`).
    /// 平台托盘是否支持气泡消息。镜像 Python 的静态方法
    /// `SystemTray.supportsMessages()`（`QSystemTrayIcon`）。
    pub fn supports_messages() -> bool {
        crate::bridge_services::ffi_services::prism_tray_supports_messages()
    }

    /// Add a menu action with a `'static` callback.
    /// 添加带 `'static` 回调的菜单项。
    pub fn add_action<F>(&mut self, text: &str, options: TrayActionOptions, callback: F)
    where
        F: Fn() + 'static,
    {
        crate::bridge_services::ffi_services::prism_tray_add_action(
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
        crate::bridge_services::ffi_services::prism_tray_set_action_checked(self.pin(), &QString::from(action_id), checked)
    }

    /// Set the enabled state of an action; false when the id is unknown.
    /// 设置菜单项启用状态；id 不存在时返回 false。
    pub fn set_action_enabled(&mut self, action_id: &str, enabled: bool) -> bool {
        crate::bridge_services::ffi_services::prism_tray_set_action_enabled(self.pin(), &QString::from(action_id), enabled)
    }

    /// Add a separator to the tray menu.
    /// 在托盘菜单中添加分隔线。
    pub fn add_separator(&mut self) {
        crate::bridge_services::ffi_services::prism_tray_add_separator(self.pin());
    }

    /// Change one action's text by id (Python's `setActionText` =
    /// `updateAction(text=…)`). Implemented by prism::SystemTrayIcon itself,
    /// keeping the native menu bookkeeping and the PrismQML menu in sync.
    /// 按 id 修改菜单项文本（Python 的 `setActionText` = `updateAction(text=…)`）。
    /// 由 prism::SystemTrayIcon 本体实现，同时维护原生菜单记账与 PrismQML 菜单。
    pub fn set_action_text(&mut self, action_id: &str, text: &str) {
        crate::bridge_services::ffi_services::prism_tray_set_action_text(
            self.pin(),
            &QString::from(action_id),
            &QString::from(text),
        );
    }

    /// Update one property of an action by id: "text" or "toolTip" (for
    /// "checked"/"enabled" see [`SystemTray::set_action_checked`] /
    /// [`SystemTray::set_action_enabled`]). Mirrors Python's
    /// `updateAction(actionId, **props)`. Returns false when the id is unknown
    /// to the C++ action bookkeeping.
    /// 按 id 更新菜单项的一个属性："text" 或 "toolTip"（"checked"/"enabled" 见
    /// [`SystemTray::set_action_checked`] / [`SystemTray::set_action_enabled`]）。
    /// 镜像 Python 的 `updateAction(actionId, **props)`。id 不在 C++ 动作记账中
    /// 时返回 false。
    pub fn update_action(&mut self, action_id: &str, prop: &str, value: StorePropValue<'_>) -> bool {
        crate::bridge_services::ffi_services::prism_tray_update_action_property(
            self.pin(),
            &QString::from(action_id),
            &QString::from(prop),
            &value.to_variant(),
        )
    }

    /// Remove one action by id from both the native menu bookkeeping and the
    /// PrismQML menu. Mirrors Python's `removeAction`. Returns false when the
    /// id was unknown.
    /// 按 id 从原生菜单记账与 PrismQML 菜单中删除菜单项。镜像 Python 的
    /// `removeAction`。id 未知时返回 false。
    pub fn remove_action(&mut self, action_id: &str) -> bool {
        crate::bridge_services::ffi_services::prism_tray_remove_action(self.pin(), &QString::from(action_id))
    }

    /// Remove every menu action and callback. Mirrors Python's
    /// `clearActions` (which invokes MenuCore's `clear`).
    /// 移除全部菜单项与回调。镜像 Python 的 `clearActions`（其调用 MenuCore
    /// 的 `clear`）。
    pub fn clear_actions(&mut self) {
        crate::bridge_services::ffi_services::prism_tray_clear_actions(self.pin());
    }

    /// Add a data-backed submenu with one level of child actions, mirroring
    /// Python's `addMenu(text, icon, actions)`. Child callbacks are registered
    /// through [`SystemTray::add_action_with_id`] semantics on the Rust side:
    /// each child needs an explicit id here because the QML menu dispatches
    /// `actionTriggered(actionId)` back to C++, which only knows ids added
    /// via [`SystemTray::add_action`].
    /// 添加数据驱动的子菜单与一层子项，镜像 Python 的
    /// `addMenu(text, icon, actions)`。子项回调经 Rust 侧以
    /// [`SystemTray::add_action_with_id`] 的语义注册：每个子项在这里需要显式
    /// id，因为 QML 菜单把 `actionTriggered(actionId)` 分发回 C++，而 C++ 只
    /// 认识经 [`SystemTray::add_action`] 添加的 id。
    pub fn add_menu(
        &mut self,
        text: &str,
        icon: &str,
        children: &[TraySubmenuItem<'_>],
    ) {
        let collect = |items: &[TraySubmenuItem]| -> (QStringList, QStringList, QStringList) {
            let ids: QStringList = items.iter().map(|c| QString::from(c.action_id)).collect();
            let texts: QStringList = items.iter().map(|c| QString::from(c.text)).collect();
            let icons: QStringList = items.iter().map(|c| QString::from(c.icon)).collect();
            (ids, texts, icons)
        };
        let (child_ids, child_texts, child_icons) = collect(children);
        crate::bridge_services::ffi_services::prism_tray_add_submenu(
            self.pin(),
            &QString::from(text),
            &QString::from(icon),
            &child_ids,
            &child_texts,
            &child_icons,
        );
    }

    /// Show a notification. The probe only calls it; balloon display is not
    /// asserted.
    /// 显示通知。探针只验证调用不崩溃/不告警，不断言气泡实际显示。
    pub fn show_message(&mut self, title: &str, message: &str, icon: MessageIcon, msecs: i32) {
        crate::bridge_services::ffi_services::prism_tray_show_message(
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
        crate::bridge_services::ffi_services::prism_tray_show(self.pin());
    }

    /// Hide the tray icon.
    /// 隐藏托盘图标。
    pub fn hide(&mut self) {
        crate::bridge_services::ffi_services::prism_tray_hide(self.pin());
    }

    /// Whether a system tray is available on this desktop.
    /// 当前桌面是否有可用的系统托盘。
    pub fn is_available() -> bool {
        crate::bridge_services::ffi_services::prism_tray_is_available()
    }

    /// Whether the tray menu is the PrismQML QML menu (vs native QMenu).
    /// 托盘菜单是否为 PrismQML 的 QML 菜单（而非原生 QMenu）。
    pub fn uses_prism_menu(&self) -> bool {
        crate::bridge_services::ffi_services::prism_tray_uses_prism_menu(self.raw())
    }

    /// Register an `activated(reason)` listener.
    /// 注册 `activated(reason)` 监听器。
    pub fn on_activated<F>(&self, callback: F) -> bool
    where
        F: Fn(i32) + 'static,
    {
        crate::bridge_services::ffi_services::prism_tray_set_activated_callback(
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
        crate::bridge_services::ffi_services::prism_tray_set_message_clicked_callback(
            self.raw(),
            Box::new(MessageClickedCallback::new(callback)),
        )
    }

    /// Register an `aboutToShow` listener: fired right before the tray menu
    /// is shown (both the QML and the native fallback path), mirroring
    /// Python's `aboutToShow = Signal()`.
    /// 注册 `aboutToShow` 监听器：托盘菜单显示前触发（QML 与原生回退路径都
    /// 会发），镜像 Python 的 `aboutToShow = Signal()`。
    pub fn on_about_to_show<F>(&self, callback: F) -> bool
    where
        F: Fn() + 'static,
    {
        crate::bridge_services::ffi_services::prism_tray_set_about_to_show_callback(
            self.raw(),
            Box::new(AboutToShowCallback::new(callback)),
        )
    }

    /// Run the real-tray self-check (selfcheck feature only). It shows the
    /// icon, triggers the callbacks, reads action state back, hides the icon
    /// and returns the failure count.
    /// 运行真实托盘自检（仅 selfcheck feature）：显示图标、触发回调、读回菜单
    /// 状态、隐藏图标并返回失败数。
    #[cfg(feature = "selfcheck")]
    pub fn run_tray_checks(&mut self) -> i32 {
        crate::bridge_services::ffi_services::prism_host_run_tray_checks(self.pin())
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

#[doc(hidden)]
pub struct AboutToShowCallback(Box<dyn Fn() + 'static>);

impl AboutToShowCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("systemTray.aboutToShow", || (self.0)());
    }
}
