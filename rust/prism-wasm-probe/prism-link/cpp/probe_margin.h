// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Diagnostics for the wasm native-popup margin press: a canary item proves
// whether the delivery agent reached the item layer, and the detail fields pin
// the state that Quick checks before it delivers to an item.
// wasm 原生弹层边距按下的取证: canary item 证明投递代理是否到达 item 层,
// detail 字段钉住 Quick 在投递给 item 之前检查的那几项状态。
// Evidence only: nothing in this file changes product behaviour.
// 仅取证: 本文件不改变任何产品行为。
#ifndef PRISM_WASM_PROBE_MARGIN_H
#define PRISM_WASM_PROBE_MARGIN_H

#include <QString>

#include <functional>

class QEvent;
class QObject;

// Attaches the canary to the popup window found by the tray probe.
// 把 canary 挂到托盘探针发现的弹层窗口上。
void probeMarginAttach(QObject *popupObject,
                       std::function<void(const QString &)> pushLine);

// Extra detail fields appended to a press/release line.
// 追加到按下/抬起行尾部的诊断字段。
QString probeMarginDetail(QObject *watched, QEvent *event);

#endif // PRISM_WASM_PROBE_MARGIN_H
