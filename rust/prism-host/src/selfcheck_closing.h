// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
//
// 关闭序列检查：从 selfcheck.cpp 拆出以守住行数硬上限；行为不变。与
// selfcheck_attachment.h 同一约定 —— 头文件只暴露返回失败计数的入口函数。
// Close-sequence checks: split out of selfcheck.cpp to stay within the hard
// line limit; behaviour unchanged. Same convention as selfcheck_attachment.h —
// the header only exposes entry points returning a failure count.

#pragma once

#include <QElapsedTimer>
#include <QPointer>

class QQuickWindow;
namespace prism { class Window; }

// 三次关闭请求（panic / ignore / allow）。
// The three close requests (panic / ignore / allow).
int run_closing_checks(prism::Window &window,
                       const QPointer<QQuickWindow> &guarded);

// 放行后等到可见性变化再采样。
// Samples visibility after waiting for the allowed close to take effect.
int run_closing_after_allow_check(const QPointer<QQuickWindow> &guarded,
                                  const QElapsedTimer &allowClock);