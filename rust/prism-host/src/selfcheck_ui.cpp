// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
//
// R2-C UI checks: the dropdown popup must be an independent native QWindow,
// its first item click must take effect, Escape must close it, and a stable
// screen capture with a margin is saved for the Mica/DWM comparison.
// R2-C UI 检查：下拉弹层必须是独立原生 QWindow，首个菜单项点击生效，Escape 能
// 关闭；同时保存带外边距的稳定屏幕抓图，供 Mica/DWM 比较。

#include "selfcheck_ui.h"

#include <QCoreApplication>
#include <QDir>
#include <QEventLoop>
#include <QGuiApplication>
#include <QImage>
#include <QKeyEvent>
#include <QMetaObject>
#include <QMouseEvent>
#include <QPixmap>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QThread>
#include <QWindow>

#include <cstdio>

#if defined(Q_OS_WIN)
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#  include <dwmapi.h>
#endif

namespace {

int g_uiFailures = 0;

void uiCheck(const char *name, bool ok, const QString &detail) {
    if (!ok)
        ++g_uiFailures;
    std::printf("CHECK %-28s %s  %s\n", name, ok ? "PASS" : "FAIL",
                detail.toLocal8Bit().constData());
    std::fflush(stdout);
}

void settle() { QCoreApplication::processEvents(QEventLoop::AllEvents, 50); }

QQuickItem *findItem(QQuickItem *root, const QString &name) {
    if (!root)
        return nullptr;
    if (root->objectName() == name)
        return root;
    const auto children = root->childItems();
    for (QQuickItem *child : children) {
        if (QQuickItem *hit = findItem(child, name))
            return hit;
    }
    return nullptr;
}

QQuickItem *findFirstMenuDelegate(QQuickItem *root) {
    if (!root)
        return nullptr;
    if (QString::fromLatin1(root->metaObject()->className())
            .contains(QLatin1String("MenuDelegate"))) {
        return root;
    }
    const auto children = root->childItems();
    for (QQuickItem *child : children) {
        if (QQuickItem *hit = findFirstMenuDelegate(child))
            return hit;
    }
    return nullptr;
}

void clickItem(QQuickWindow *window, QQuickItem *item) {
    if (!window || !item)
        return;
    const QPointF local =
        item->mapToScene(QPointF(item->width() / 2.0, item->height() / 2.0));
    const QPointF global = window->mapToGlobal(local.toPoint());
    QMouseEvent press(QEvent::MouseButtonPress, local, global, Qt::LeftButton,
                      Qt::LeftButton, Qt::NoModifier);
    QCoreApplication::sendEvent(window, &press);
    QMouseEvent release(QEvent::MouseButtonRelease, local, global,
                        Qt::LeftButton, Qt::NoButton, Qt::NoModifier);
    QCoreApplication::sendEvent(window, &release);
}

// The popup is either a Qt::ToolTip native surface (PopupNativeWindow) or a
// Qt::Popup Qt Controls window; both are independent top-level QWindows.
// 弹层要么是 Qt::ToolTip 原生表面（PopupNativeWindow），要么是 Qt::Popup 的
// Qt Controls 窗口；两者都是独立顶层 QWindow。
QWindow *findPopupWindow(QQuickWindow *main) {
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *candidate : windows) {
        if (!candidate || candidate == main || !candidate->isVisible())
            continue;
        if (candidate->type() != Qt::ToolTip &&
            candidate->type() != Qt::Popup)
            continue;
        if (!qobject_cast<QQuickWindow *>(candidate))
            continue;
        return candidate;
    }
    return nullptr;
}

QWindow *waitForPopup(QQuickWindow *main) {
    for (int i = 0; i < 40; ++i) {
        settle();
        if (QWindow *popup = findPopupWindow(main))
            return popup;
        QThread::msleep(20);
    }
    return nullptr;
}

void waitUntilHidden(QWindow *window) {
    for (int i = 0; i < 25 && window && window->isVisible(); ++i) {
        settle();
        QThread::msleep(20);
    }
}

void checkPopup(QQuickWindow *window) {
    QQuickItem *page = findItem(window->contentItem(),
                                QStringLiteral("probeHomePage"));
    QQuickItem *button = findItem(window->contentItem(),
                                  QStringLiteral("probeDropdownButton"));
    uiCheck("popup trigger button", page && button,
            page ? QStringLiteral("button found") : QStringLiteral("page missing"));
    if (!page || !button)
        return;

    clickItem(window, button);
    QWindow *popup = waitForPopup(window);
    uiCheck("popup is independent QWindow", popup != nullptr,
            popup ? QStringLiteral("type=%1").arg(int(popup->type()))
                  : QStringLiteral("no top-level popup"));
    if (!popup)
        return;

    auto *popupQuick = qobject_cast<QQuickWindow *>(popup);
    QQuickItem *delegate =
        popupQuick ? findFirstMenuDelegate(popupQuick->contentItem()) : nullptr;
    uiCheck("popup menu item present", delegate != nullptr,
            delegate ? QString::fromLatin1(delegate->metaObject()->className())
                     : QStringLiteral("no MenuDelegate"));
    if (delegate) {
        clickItem(popupQuick, delegate);
        settle();
    }
    uiCheck("first menu item click takes effect",
            page->property("menuClickCount").toInt() == 1,
            QStringLiteral("menuClickCount=%1")
                .arg(page->property("menuClickCount").toInt()));
    waitUntilHidden(popup);
    uiCheck("popup closed after item click", !popup->isVisible(),
            QStringLiteral("visible=%1").arg(popup->isVisible()));

    clickItem(window, button);
    popup = waitForPopup(window);
    uiCheck("popup reopens for Escape", popup != nullptr,
            popup ? QStringLiteral("visible=1") : QStringLiteral("missing"));
    if (!popup)
        return;

    auto *popupQuick2 = qobject_cast<QQuickWindow *>(popup);
    QQuickItem *focus = popupQuick2 ? popupQuick2->activeFocusItem() : nullptr;
    QKeyEvent escape(QEvent::KeyPress, Qt::Key_Escape, Qt::NoModifier);
    if (focus)
        QCoreApplication::sendEvent(focus, &escape);
    else
        QCoreApplication::sendEvent(popup, &escape);
    waitUntilHidden(popup);
    uiCheck("popup closes on Escape", !popup->isVisible(),
            QStringLiteral("visible=%1").arg(popup->isVisible()));
}

// Move the window to a fixed position, keep it topmost, and save a screen grab
// with a margin so the DWM shadow is included.
// 把窗口移到固定位置并置顶，保存带外边距的屏幕抓图，包含 DWM 阴影。
void captureMicaMargin(QQuickWindow *window, const QString &artifactDir) {
    window->setPosition(120, 120);
    for (int i = 0; i < 10; ++i) {
        settle();
        QThread::msleep(20);
    }
#if defined(Q_OS_WIN)
    ::SetWindowPos(reinterpret_cast<HWND>(window->winId()), HWND_TOPMOST, 0, 0,
                   0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
#endif
    for (int i = 0; i < 10; ++i) {
        settle();
        QThread::msleep(20);
    }

#if defined(Q_OS_WIN)
    const HWND hwnd = reinterpret_cast<HWND>(window->winId());
    // DWM attributes are independent of foreground activation; read them first.
    // DWM 属性与前台激活无关，先读取。
    std::printf("MICA_HWND %llu\n",
                static_cast<unsigned long long>(
                    reinterpret_cast<quintptr>(hwnd)));
    auto readAttribute = [hwnd](DWORD attribute) -> long {
        DWORD value = 0;
        const HRESULT result =
            ::DwmGetWindowAttribute(hwnd, attribute, &value, sizeof(value));
        return SUCCEEDED(result) ? static_cast<long>(value) : -1;
    };
    std::printf("MICA_ATTR backdrop %ld\n", readAttribute(38));
    std::printf("MICA_ATTR dark %ld\n", readAttribute(20));
    std::printf("MICA_ATTR corner %ld\n", readAttribute(33));
    std::printf("MICA_ATTR border %ld\n", readAttribute(34));

    const HWND foreground = ::GetForegroundWindow();
    if (foreground != hwnd) {
        std::printf(
            "MICA_PIXEL_SKIPPED foreground_unavailable foreground=%llu "
            "hwnd=%llu\n",
            static_cast<unsigned long long>(reinterpret_cast<quintptr>(foreground)),
            static_cast<unsigned long long>(reinterpret_cast<quintptr>(hwnd)));
        return;
    }
#endif

    QScreen *screen = window->screen();
    const QRect windowRect = window->geometry();
    const QRect screenRect = screen ? screen->geometry() : QRect();
    constexpr int kMargin = 48;
    const QPixmap shot =
        screen ? screen->grabWindow(0, windowRect.x() - kMargin - screenRect.x(),
                                    windowRect.y() - kMargin - screenRect.y(),
                                    windowRect.width() + 2 * kMargin,
                                    windowRect.height() + 2 * kMargin)
               : QPixmap();
    const QString path =
        QDir(artifactDir).filePath(QStringLiteral("mica-margin.png"));
    uiCheck("mica margin capture", !shot.isNull() && shot.save(path), path);
}

}  // namespace

int run_ui_checks(QQuickWindow *window, const QString &artifactDir) {
    g_uiFailures = 0;
    if (!window) {
        uiCheck("ui window", false, QStringLiteral("window is null"));
        return g_uiFailures;
    }
    checkPopup(window);
    captureMicaMargin(window, artifactDir);
    return g_uiFailures;
}
