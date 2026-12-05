// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 访问器别名 + NavigationItem (与 Python __all__ 对称)
// Python 用 getX()/get_x() 风格自由函数取单例; C++ 提供同名别名转发到 instance(),
// 使两边 API 逐字对称。NavigationItem 镜像 Python 数据类(C++ 也可直接用 addPage)。
#pragma once

#include "prism/ThemeManager.h"
#include "prism/ShadowManager.h"
#include "prism/MicaManager.h"
#include "prism/ConfigManager.h"
#include "prism/AcrylicHelper.h"
#include "prism/ClipboardHelper.h"
#include "prism/QRCodeGenerator.h"
#include "prism/ScreenEyedropper.h"
#include "prism/SvgImageProvider.h"
#include "prism/SystemTray.h"
#include "prism/Logger.h"
#include "prism/Platform.h"
#include <QString>
#include <functional>

#if PRISM_HAS_WINDOW_CHROME && defined(Q_OS_WIN)
#  include <QGuiApplication>
#endif

namespace prism {

// ==================== getter 别名 (镜像 Python get*/get_* 自由函数) ====================
inline ThemeManager *getThemeManager() { return ThemeManager::instance(); }
inline ShadowManager *getShadowManager() { return ShadowManager::instance(); }
inline MicaManager *get_mica_manager() { return MicaManager::instance(); }
inline ConfigManager *getConfigManager() { return ConfigManager::instance(); }
inline AcrylicHelper *get_acrylic_helper() { return AcrylicHelper::instance(); }
inline ClipboardHelper *get_clipboard_helper() { return ClipboardHelper::instance(); }
inline QRCodeGenerator *get_qrcode_generator() { return QRCodeGenerator::instance(); }
inline ScreenEyedropperManager *get_screen_eyedropper_manager() {
    return ScreenEyedropperManager::instance();
}
// Image provider getter 每次返回新实例; 调用方须交给 QQmlEngine 或自行 delete。
inline SvgImageProvider *get_svg_provider() { return new SvgImageProvider(); }
inline QRCodeImageProvider *get_qrcode_provider() {
    return new QRCodeImageProvider();
}

// createSystemTrayIcon (镜像 Python 工厂函数)
inline SystemTrayIcon *createSystemTrayIcon(const QString &icon = QString(),
                                            const QString &toolTip = QString()) {
    return new SystemTrayIcon(icon, toolTip);
}

// ==================== 装配/工具 别名 (镜像 Python 模块级函数) ====================
// init_style: 初始化 QML 控件样式为 Basic (Python 在 QGuiApplication 前调)
// C++ 用纯 QML 控件不依赖 QtQuick.Controls Style, 此处保留为对称 no-op。
inline void init_style() { qputenv("QT_QUICK_CONTROLS_STYLE", "Basic"); }

// installDwmSyncFilter: 安装 DWM 同步事件过滤器 (镜像 Python installDwmSyncFilter)。
// 转发到 ShadowManager::installDwmSyncFilter(); 桌面 Windows 真实安装原生事件过滤器,
// 在 WM_SIZING/WM_SIZE/WM_MOVING 时调 DwmFlush 消除无边框窗口 resize 撕裂; 非 Windows no-op。
inline bool installDwmSyncFilter() { return ShadowManager::installDwmSyncFilter(); }

// getLogger / Logger 类见 Logger.h (镜像 Python Logger 单例 + getLogger)。
// 直接用 prism::log::info(...) 或 prism::getLogger().info(...) 皆可。

// ==================== NavigationItem (镜像 Python 数据类) ====================
// 描述一个导航项。C++ 既可用 App/Window 的 addPage(url,icon,text) 直接添加,
// 也可构造 NavigationItem 显式持有配置 (对称 Python API)。
// parent: 父分组项的文本; 空=顶层项。分组只影响呈现层, 页面索引语义不变。
// isGroup: page-less group header (Python is_group); it owns no page index.
// isGroup: 不占页面槽位的分组头(对应 Python is_group), 不持有页面索引。
struct NavigationItem {
    QString text;
    QString icon;
    QString pageQmlUrl;                   // 页面 QML (空=纯功能项)
    std::function<void()> onActivated;    // 功能项回调 (可选)
    bool visible = true;                  // false=保留页面索引但不在导航呈现层显示
    QString parent;                       // 父分组项文本 (空=顶层项)
    bool isGroup = false;                 // 分组头: 只展开/收起, 不持有页面槽位

    NavigationItem() = default;
    NavigationItem(const QString &t, const QString &i, const QString &url = QString(),
                   bool isVisible = true, const QString &parentText = QString(),
                   bool group = false)
        : text(t), icon(i), pageQmlUrl(url), visible(isVisible), parent(parentText),
          isGroup(group) {}
};

}  // namespace prism
