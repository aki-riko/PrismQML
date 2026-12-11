// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Window-outside notification check: proves the native attachment path is
// reachable from the Rust host and that the overlay sits on the right host
// edge without any QML TypeError warning.
// 窗口外通知检查: 证明 Rust 宿主能走原生附着路径, 且覆盖窗贴在宿主正确
// 一侧, 全程不产生 QML TypeError 告警。

#include "selfcheck_attachment.h"
#include "selfcheck_state.h"

#include "prism/WindowHelper.h"

#include <QCoreApplication>
#include <QEventLoop>
#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <QVariant>
#include <QtGlobal>

#include <cstdio>

#ifdef Q_OS_WIN
#  include <windows.h>
#endif

namespace {

void pump(int milliseconds) {
    QEventLoop loop;
    QTimer::singleShot(milliseconds, &loop, &QEventLoop::quit);
    loop.exec();
}

int report(bool ok, const char *name, const QString &detail) {
    std::printf("CHECK %-40s %s %s\n", name, ok ? "PASS" : "FAIL",
                detail.toUtf8().constData());
    std::fflush(stdout);
    return ok ? 0 : 1;
}

QQuickWindow *findOutsideOverlay() {
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *window : windows) {
        if (window->objectName() == QStringLiteral("windowOutsideNotificationOverlay"))
            return qobject_cast<QQuickWindow *>(window);
    }
    return nullptr;
}

}  // namespace

int run_window_outside_notification_checks(QQuickWindow *host,
                                           const QString &artifactDir) {
    Q_UNUSED(artifactDir);
    int failures = 0;
    QQmlEngine *engine = qmlEngine(host);
    if (!engine) {
        std::printf("CHECK window outside notification   FAIL no_engine\n");
        return 1;
    }

    QQmlComponent component(engine);
    component.setData(R"qml(
import QtQuick
import PrismQML

QtObject {
    function probe(parent) {
        return NotificationManager.toast.success(
            parent, "selfcheck", "outside probe", 4000,
            Enums.notification.posTopRight,
            Enums.notification.mode_window_outside)
    }
}
)qml", QUrl(QStringLiteral("inline-selfcheck-window-outside")));
    if (component.isError()) {
        for (const QQmlError &error : component.errors())
            std::printf("  component error: %s\n",
                        error.toString().toUtf8().constData());
        std::printf("CHECK window outside notification   FAIL component\n");
        return 1;
    }
    QObject *driver = component.create();
    if (!driver) {
        std::printf("CHECK window outside notification   FAIL no_driver\n");
        return 1;
    }

    const int warningsBefore = g_warningCount.load();
    QVariant returned;
    const bool invoked = QMetaObject::invokeMethod(
        driver, "probe", Q_RETURN_ARG(QVariant, returned),
        Q_ARG(QVariant, QVariant::fromValue(host->contentItem())));
    pump(400);
    QQuickWindow *overlay = findOutsideOverlay();
    failures += report(invoked && overlay != nullptr,
                       "window outside notification created",
                       QStringLiteral("invoked=%1 overlay=%2")
                           .arg(invoked).arg(overlay != nullptr));
    if (!overlay) {
        driver->deleteLater();
        return failures;
    }
    failures += report(overlay->isVisible(), "window outside notification visible",
                       QStringLiteral("visible=%1").arg(overlay->isVisible()));
    failures += report(g_warningCount.load() == warningsBefore,
                       "window outside notification no warnings",
                       QStringLiteral("warnings=%1 before=%2")
                           .arg(g_warningCount.load()).arg(warningsBefore));

#ifdef Q_OS_WIN
    // The overlay is registered for the top-right anchor; its native rect must
    // sit to the right of the host, vertically centred.
    // 覆盖窗按右上锚点注册; 其原生矩形必须位于宿主右侧并垂直居中。
    RECT hostRect{};
    RECT overlayRect{};
    const bool rectsRead =
        GetWindowRect(reinterpret_cast<HWND>(host->winId()), &hostRect) != FALSE
        && GetWindowRect(reinterpret_cast<HWND>(overlay->winId()), &overlayRect) != FALSE;
    qreal scale = host->devicePixelRatio();
    if (scale <= 0)
        scale = 1.0;
    // Enums.notification.layout.windowOutsideGap is 8 logical pixels.
    // Enums.notification.layout.windowOutsideGap 为 8 逻辑像素。
    const int gap = qRound(8 * scale);
    const int stack = qRound(overlay->property("stackOffset").toReal() * scale);
    const int expectedLeft = hostRect.right + gap;
    // posTopRight anchors the overlay to the host's top edge plus its stack
    // offset; only the middle-left/right anchors centre vertically.
    // 右上锚点贴住宿主顶边并叠加栈偏移; 只有左右中部锚点才垂直居中。
    const int expectedTop = hostRect.top + stack;
    failures += report(
        rectsRead && overlayRect.left == expectedLeft && overlayRect.top == expectedTop,
        "window outside notification on right edge",
        QStringLiteral("overlay=(%1,%2 %3x%4) host=(%5,%6 %7x%8) stack=%9 expected=(%10,%11)")
            .arg(overlayRect.left).arg(overlayRect.top)
            .arg(overlayRect.right - overlayRect.left)
            .arg(overlayRect.bottom - overlayRect.top)
            .arg(hostRect.left).arg(hostRect.top)
            .arg(hostRect.right - hostRect.left)
            .arg(hostRect.bottom - hostRect.top)
            .arg(stack)
            .arg(expectedLeft).arg(expectedTop));
#else
    Q_UNUSED(host);
#endif

    overlay->close();
    pump(400);
    failures += report(!overlay->isVisible(),
                       "window outside notification closed",
                       QStringLiteral("visible=%1").arg(overlay->isVisible()));
    driver->deleteLater();
    return failures;
}
