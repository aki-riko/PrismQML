// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Icon helpers over `prism::IconCore` / `prism::IconProvider`.
//! `prism::IconCore` / `prism::IconProvider` 之上的图标助手。
//!
//! Names are plain strings (the 2592-icon constant list lives in QML and is
//! intentionally not duplicated in C++). Paths resolve against the current icon
//! resource root; [`Icon::set_resource_root`] overrides it, and an empty root
//! restores resolution from the QML import path.
//! 名称是普通字符串（2592 个图标常量表在 QML 中，C++ 有意不重复）。路径相对当前
//! 图标资源根解析；[`Icon::set_resource_root`] 可覆盖它，传空串恢复从 QML 导入
//! 路径解析。

use cxx_qt_lib::QString;

use crate::theme::Theme;

/// Icon helper namespace, mirroring `prism::Icon` free functions.
/// 图标助手命名空间，对应 `prism::Icon` 的自由函数。
pub struct Icon;

impl Icon {
    /// Resolve `name` to its SVG path under the current resource root.
    /// 把 `name` 解析为当前资源根下的 SVG 路径。
    pub fn path(name: &str, theme: Theme) -> String {
        crate::bridge_services::ffi_services::prism_icon_path(&QString::from(name), theme as i32).to_string()
    }

    /// Same resolution through `IconProvider::getPath` (the QML `Icon` API).
    /// 通过 `IconProvider::getPath`（QML 的 `Icon` API）解析同一路径。
    pub fn get_path(name: &str) -> String {
        crate::bridge_services::ffi_services::prism_icon_provider_path(&QString::from(name)).to_string()
    }

    /// Whether the icon resource exists on disk or in qrc.
    /// 图标资源是否存在于磁盘或 qrc 中。
    pub fn is_valid(name: &str) -> bool {
        crate::bridge_services::ffi_services::prism_icon_is_valid(&QString::from(name))
    }

    /// Theme default icon color, mirroring `resolveIconColor`.
    /// 主题默认图标色，对应 `resolveIconColor`。
    pub fn resolve_color(theme: Theme, reverse: bool) -> String {
        crate::bridge_services::ffi_services::prism_icon_resolve_color(theme as i32, reverse).to_string()
    }

    /// Override the icon resource root; an empty root restores the import-path
    /// resolution.
    /// 覆盖图标资源根；空串恢复按导入路径解析。
    pub fn set_resource_root(root: &str) {
        crate::bridge_services::ffi_services::prism_icon_set_resource_root(&QString::from(root));
    }
}
