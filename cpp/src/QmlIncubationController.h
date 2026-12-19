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

// Single gate for async QML page loading/incubation, shared by the
// PrismQmlAsynchronousPageLoaderEnabled context property (Registry.cpp) and
// sliced page creation: Windows + Qt 6.11.1 finalizing function-style
// Connections handlers from incubateFor() crashes there (same native failure
// as the Python host, see python/core/incubation.py).
// 异步 QML 页面加载/孵化的唯一门控, PrismQmlAsynchronousPageLoaderEnabled 上下文属性
// (Registry.cpp) 与分片建页共用: Windows + Qt 6.11.1 在 incubateFor() 收尾 function
// 风格 Connections 时会原生崩溃 (与 Python 宿主同一缺陷, 见 python/core/incubation.py)。
bool asynchronousPageLoaderEnabled();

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
