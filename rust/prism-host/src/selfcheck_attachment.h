// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <QString>

class QQuickWindow;

// Window-outside notification: creates one through NotificationManager and
// verifies native attachment, visibility, geometry and warning-free QML.
// 窗口外通知: 经 NotificationManager 创建一条, 校验原生附着/可见性/几何且 QML 无告警。
int run_window_outside_notification_checks(QQuickWindow *host,
                                           const QString &artifactDir);
