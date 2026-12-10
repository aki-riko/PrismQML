// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <QString>

class QQuickWindow;

// R2-C UI checks: native popup behavior and a Mica/shadow screen capture.
// R2-C UI 检查：原生弹层行为与 Mica/阴影屏幕抓图。
int run_ui_checks(QQuickWindow *window, const QString &artifactDir);
