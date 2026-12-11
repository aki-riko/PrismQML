// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Icon helpers bridged from prism::Icon / prism::IconProvider. Split from
// prism_host_shim.cpp so each file stays well under the 700-line limit.
// 从 prism::Icon / prism::IconProvider 桥接的图标助手。从 prism_host_shim.cpp
// 拆出，保证单文件远低于 700 行上限。

#include "prism_host_shim.h"

#include "prism/Icon.h"
#include "prism/Theme.h"

QString prism_icon_path(const QString &name, int theme) {
    return prism::IconCore(name).path(static_cast<prism::Theme>(theme));
}

QString prism_icon_provider_path(const QString &name) {
    return prism::IconProvider::instance()->getPath(name);
}

bool prism_icon_is_valid(const QString &name) {
    return prism::IconProvider::instance()->isValid(name);
}

QString prism_icon_resolve_color(int theme, bool reverse) {
    return prism::resolveIconColor(static_cast<prism::Theme>(theme), reverse);
}

void prism_icon_set_resource_root(const QString &root) {
    prism::setIconResourceRoot(root);
}
