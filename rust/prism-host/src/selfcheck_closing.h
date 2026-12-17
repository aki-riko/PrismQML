// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
//
// 关闭序列检查：从 selfcheck.cpp 拆出以守住行数硬上限；行为不变。
// Close-sequence checks: split out of selfcheck.cpp to stay within the hard
// line limit; behaviour unchanged.

#pragma once

#include <QElapsedTimer>
#include <QPointer>
#include <QString>

class QQuickWindow;
namespace prism { class Window; }

// 累计失败计数由 selfcheck.cpp 的 check() 维护。Aggregated failure counting
// lives in check() in selfcheck.cpp.
struct ProbeState {
    int failures = 0;
};

void check(ProbeState &state, const char *name, bool ok, const QString &detail);

// 三次关闭请求（panic / ignore / allow）与放行后的可见性采样。
// The three close requests (panic / ignore / allow) and the post-allow
// visibility sample.
void checkClosing(ProbeState &state, prism::Window &window,
                  const QPointer<QQuickWindow> &guarded);
void checkClosingAfterAllow(ProbeState &state,
                            const QPointer<QQuickWindow> &guarded,
                            const QElapsedTimer &allowClock);