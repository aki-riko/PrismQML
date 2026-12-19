// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
#include "QmlIncubationController.h"

#include <QQmlEngine>
#include <QTimer>
#include <QtGlobal>

namespace prism {

bool asynchronousPageLoaderEnabled() {
#if defined(Q_OS_WIN) && QT_VERSION == QT_VERSION_CHECK(6, 11, 1)
    // Mirrors prismqml/python/core/incubation.py: Qt 6.11.1 on Windows can return
    // a null VME method while finalizing a function-style Connections handler
    // from incubateFor(). Keep synchronous creation there until the Qt bug is fixed.
    // 与 Python 侧一致: Windows Qt 6.11.1 在 incubateFor() 收尾 function 风格
    // Connections 处理器时会空 VME 崩溃, 该版本保持同步创建。
    return false;
#else
    return true;
#endif
}

PrismIncubationController::PrismIncubationController(int budgetMs,
                                                     int activeIntervalMs)
    : m_budgetMs(qMax(1, budgetMs)),
      m_activeIntervalMs(qMax(1, activeIntervalMs)) {
    m_timer = new QTimer();
    m_timer->setSingleShot(false);
    m_timer->setTimerType(Qt::PreciseTimer);
    QObject::connect(m_timer, &QTimer::timeout, m_timer, [this]() { tick(); });
}

PrismIncubationController::~PrismIncubationController() {
    detachFromEngine();
    delete m_timer;
    m_timer = nullptr;
}

void PrismIncubationController::installOn(QQmlEngine *engine) {
    if (!engine || !m_timer)
        return;
    engine->setIncubationController(this);
}

void PrismIncubationController::detachFromEngine() {
    if (!m_timer)
        return;
    m_timer->stop();
    // QQmlEngine does not own the controller; clear its pointer before this
    // controller goes away so no incubator reports into freed memory.
    // 引擎不接管控制器所有权; 控制器释放前先摘除引擎上的指针。
    if (QQmlEngine *engine = this->engine()) {
        if (engine->incubationController() == this)
            engine->setIncubationController(nullptr);
    }
}

void PrismIncubationController::incubatingObjectCountChanged(
    int incubatingObjectCount) {
    if (!m_timer)
        return;
    if (incubatingObjectCount > 0) {
        if (!m_timer->isActive())
            m_timer->start(m_activeIntervalMs);
    } else {
        m_timer->stop();
    }
}

void PrismIncubationController::tick() {
    if (incubatingObjectCount() <= 0) {
        if (m_timer)
            m_timer->stop();
        return;
    }
    incubateFor(m_budgetMs);
    if (incubatingObjectCount() <= 0 && m_timer)
        m_timer->stop();
}

}  // namespace prism
