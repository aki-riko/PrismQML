// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
#pragma once

#include <QtQml/qqmlincubator.h>

class QQmlEngine;
class QTimer;

namespace prism {

// Sliced QML incubation is disabled on Windows + Qt 6.11.1: finalizing
// function-style Connections handlers from incubateFor() crashes there
// (same native failure as the Python host, see python/core/incubation.py).
// Windows + Qt 6.11.1 禁用分片孵化: incubateFor() 收尾 function 风格 Connections
// 会在该平台原生崩溃 (与 Python 宿主同一缺陷, 见 python/core/incubation.py)。
bool slicedIncubationEnabled();

// Bounded-slice QML incubation controller for the prism::App engine.
// 挂在 prism::App 引擎上的有界分片孵化控制器。
class PrismIncubationController : public QQmlIncubationController {
public:
    // 4 ms budget stays under the 8 ms main-thread callback cap
    // (AGENTS.md rule 25); 4 ms spacing leaves room for animation frames.
    // 4ms 预算低于主线程 8ms 回调红线; 4ms 间隔给动画帧留出时间。
    static constexpr int kDefaultBudgetMs = 4;
    static constexpr int kDefaultActiveIntervalMs = 4;

    explicit PrismIncubationController(
        int budgetMs = kDefaultBudgetMs,
        int activeIntervalMs = kDefaultActiveIntervalMs);
    ~PrismIncubationController() override;

    void installOn(QQmlEngine *engine);
    void detachFromEngine();

    int budgetMs() const { return m_budgetMs; }
    int activeIntervalMs() const { return m_activeIntervalMs; }

protected:
    void incubatingObjectCountChanged(int incubatingObjectCount) override;

private:
    void tick();

    int m_budgetMs;
    int m_activeIntervalMs;
    QTimer *m_timer = nullptr;
};

}  // namespace prism
