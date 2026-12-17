// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "selfcheck_closing.h"

#include "selfcheck_state.h"

#include "prism/Window.h"

#include <QCoreApplication>
#include <QEventLoop>
#include <QMetaObject>
#include <QObject>
#include <QPointer>
#include <QQuickWindow>
#include <QString>

#include <cstdio>

// 采样前等待可见性变化的预算。macOS runner 曾在放行后 1.609s 仍读到 visible=1
// （run 50019935952），成功样本约 0.8s；4s 仍能把真卡死的关闭判为失败。
// Budget the post-allow wait may spend on the visibility change. The macOS
// runner read visible=1 1.609s after the allowed close (run 50019935952) while
// successful samples took about 0.8s; 4s still fails a genuinely stuck close.
constexpr int kCloseWaitBudgetMs = 4000;

int g_closingFailures = 0;

void report(const char *name, bool ok, const QString &detail) {
    if (!ok)
        ++g_closingFailures;
    std::printf("CHECK %-28s %s  %s\n", name, ok ? "PASS" : "FAIL",
                detail.toLocal8Bit().constData());
    std::fflush(stdout);
}

namespace {

// 与自检其余部分相同的 50ms 上限事件泵。Event pump with the same 50ms cap the
// rest of the self-check uses.
void settleEvents() {
    QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
}

// 泵事件循环直到窗口不可见或预算用尽。已接受的关闭要等 QML 收紧过渡、帧等待器
// 布防与解除、以及 completeAcceptedClose() 调 host.close() 之后才走到
// QWindowPrivate::setVisible()，其长度取决于真实渲染帧数，固定间隔不能当条件。
// QPointer 防止关闭删除窗口后继续解引用。
// Pump the event loop until the window reports invisible or the budget runs
// out. An accepted close only reaches QWindowPrivate::setVisible() after the
// QML collapse transition, the frame waiter arming and disarming and
// completeAcceptedClose() calling host.close(); its length depends on rendered
// frames, so no fixed interval can be the condition. QPointer keeps the deleted
// window from being dereferenced.
void waitForWindowHidden(const QPointer<QQuickWindow> &guarded, int budgetMs) {
    QElapsedTimer clock;
    clock.start();
    while (guarded && guarded->isVisible() && clock.elapsed() < budgetMs)
        QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
}

}  // namespace

// 第一次关闭请求 panic 必须 fail-closed；第二次被取消；第三次放行。
// First close request panics and must fail closed; the second is ignored;
// the third is allowed.
int run_closing_checks(prism::Window &window,
                       const QPointer<QQuickWindow> &guarded) {
    g_closingFailures = 0;
    QObject *root = window.rootObject();
    report("closing root object", root != nullptr,
          root ? QString::fromLatin1(root->metaObject()->className())
               : QStringLiteral("missing"));
    if (!root)
        return g_closingFailures;

    // requestClose() only starts an accepted close when closeRequestAccepted
    // stays true, so the property is the decision itself; visibility alone
    // would still read true while the close animation runs.
    // requestClose() 仅在 closeRequestAccepted 保持 true 时开始已接受的关闭，
    // 该属性就是关闭决定本身；只看可见性在收尾动画期间仍会读到 true。
    QMetaObject::invokeMethod(root, "requestClose");
    settleEvents();
    const bool panicRefused = !root->property("closeRequestAccepted").toBool();
    report("closing panic fails closed",
          g_closingIgnoreHits == 1 && panicRefused && guarded && guarded->isVisible(),
          guarded ? QStringLiteral("hits=%1 accepted=%2 visible=%3")
                        .arg(g_closingIgnoreHits)
                        .arg(!panicRefused)
                        .arg(guarded->isVisible())
                  : QStringLiteral("window deleted"));

    QMetaObject::invokeMethod(root, "requestClose");
    settleEvents();
    report("closing ignore invoked", g_closingIgnoreHits == 2,
          QStringLiteral("hits=%1").arg(g_closingIgnoreHits));
    report("window visible after ignore", guarded && guarded->isVisible(),
          guarded ? QStringLiteral("visible=%1").arg(guarded->isVisible())
                  : QStringLiteral("window deleted"));

    QMetaObject::invokeMethod(root, "requestClose");
    settleEvents();
    report("closing allow invoked", g_closingAllowHits == 1,
          QStringLiteral("hits=%1").arg(g_closingAllowHits));
    return g_closingFailures;
}

// 报告放行关闭到采样可见性之间的真实耗时，让 macOS 上的慢关闭留在日志里而不是
// 只表现为失败。计时从放行那一刻启动，不是在这里。
// Reports how long the allowed close actually took before sampling visibility,
// so a slow macOS close stays visible in the log instead of only as a failure.
// The clock starts when the allowed close is issued, not here.
int run_closing_after_allow_check(const QPointer<QQuickWindow> &guarded,
                                  const QElapsedTimer &allowClock) {
    g_closingFailures = 0;
    waitForWindowHidden(guarded, kCloseWaitBudgetMs);
    const qint64 elapsedMs = allowClock.isValid() ? allowClock.elapsed() : -1;
    const bool closed = !guarded || !guarded->isVisible();
    report("window closed after allow", closed,
          guarded ? QStringLiteral("visible=%1 waited=%2ms")
                         .arg(guarded->isVisible()).arg(elapsedMs)
                  : QStringLiteral("window deleted waited=%1ms").arg(elapsedMs));
    return g_closingFailures;
}