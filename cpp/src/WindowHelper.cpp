// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - WindowHelper 实现 (镜像 Python core/window_helper.py)
#include "prism/WindowHelper.h"
#include "IconPath_p.h"
#include "WindowFollower_p.h"

#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QEasingCurve>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QImage>
#include <QPainter>
#include <QPixmap>
#include <QPoint>
#include <QScreen>
#include <QSvgRenderer>
#include <QUrl>
#include <QWindow>

#ifdef Q_OS_WIN
#  include <windows.h>
#endif

namespace prism {

WindowHelper *WindowHelper::instance() {
    static WindowHelper *s = new WindowHelper();
    return s;
}

// 解析路径为本地文件路径 (镜像 _resolveIconPath)
QString WindowHelper::resolveIconPath(const QString &icon) {
    return detail::resolveIconPath(icon);
}

QString WindowHelper::resolveDroppedFolderPath(const QUrl &folderUrl) const {
    if (!folderUrl.isValid() || !folderUrl.isLocalFile()
        || !folderUrl.host().isEmpty() || folderUrl.hasQuery()
        || folderUrl.hasFragment()) {
        return {};
    }
    const QString localPath = folderUrl.toLocalFile();
    const QString normalizedPath = QDir::fromNativeSeparators(localPath);
    if (localPath.isEmpty() || localPath.contains(QChar::Null)
        || normalizedPath.startsWith(QLatin1String("//"))) {
        return {};
    }
    const QFileInfo fileInfo(localPath);
    if (!fileInfo.isAbsolute() || !fileInfo.exists() || !fileInfo.isDir())
        return {};
    return QDir::cleanPath(fileInfo.absoluteFilePath());
}

void WindowHelper::setAppIcon(const QString &icon) {
    if (icon.isEmpty())
        return;
    const QString path = resolveIconPath(icon);
    if (path.isEmpty()) {
        qWarning() << "prism::WindowHelper 无法解析图标路径:" << icon;
        return;
    }
    // SVG 渲染成多尺寸位图 (镜像 _renderSvgIcon)
    if (path.toLower().endsWith(QLatin1String(".svg"))) {
        QSvgRenderer renderer(path);
        if (renderer.isValid()) {
            QIcon qicon;
            for (int sz : {16, 24, 32, 48, 64, 128, 256}) {
                QImage img(sz, sz, QImage::Format_ARGB32_Premultiplied);
                img.fill(Qt::transparent);
                QPainter p(&img);
                p.setRenderHint(QPainter::Antialiasing);
                renderer.render(&p);
                p.end();
                qicon.addPixmap(QPixmap::fromImage(img));
            }
            if (!qicon.isNull()) {
                QGuiApplication::setWindowIcon(qicon);
                return;
            }
        }
    }
    QIcon qicon(path);
    if (!qicon.isNull())
        QGuiApplication::setWindowIcon(qicon);
    else
        qWarning() << "prism::WindowHelper 图标加载失败:" << path;
}

static QVariantMap screenGeometryMapAt(int x, int y, bool available) {
    QScreen *screen = QGuiApplication::screenAt(QPoint(x, y));
    if (!screen)
        screen = QGuiApplication::primaryScreen();
    if (!screen)
        return {};

    const QRect geometry = available ? screen->availableGeometry() : screen->geometry();
    return {
        {QStringLiteral("x"), geometry.x()},
        {QStringLiteral("y"), geometry.y()},
        {QStringLiteral("width"), geometry.width()},
        {QStringLiteral("height"), geometry.height()},
    };
}

QVariantMap WindowHelper::availableScreenGeometryAt(int x, int y) const {
    return screenGeometryMapAt(x, y, true);
}

QVariantMap WindowHelper::screenGeometryAt(int x, int y) const {
    return screenGeometryMapAt(x, y, false);
}

qreal WindowHelper::easingValueForProgress(int easingType, qreal progress) const {
    const bool validType = easingType >= QEasingCurve::Linear
        && easingType < QEasingCurve::NCurveTypes;
    const auto type = validType
        ? static_cast<QEasingCurve::Type>(easingType) : QEasingCurve::Linear;
    return QEasingCurve(type).valueForProgress(qBound<qreal>(0, progress, 1));
}

qreal WindowHelper::devicePixelRatioAt(int x, int y) const {
    QScreen *screen = QGuiApplication::screenAt(QPoint(x, y));
    if (!screen)
        screen = QGuiApplication::primaryScreen();
    if (!screen)
        return 1.0;
    const qreal ratio = screen->devicePixelRatio();
    return ratio > 0 ? ratio : 1.0;
}

qulonglong WindowHelper::winIdFromVariant(const QVariant &window) {
    QObject *object = qvariant_cast<QObject *>(window);
    if (!object)
        return 0;
    if (auto *nativeWindow = qobject_cast<QWindow *>(object))
        return static_cast<qulonglong>(nativeWindow->winId());
    const QVariant winId = object->property("winId");
    return winId.isValid() ? winId.toULongLong() : 0;
}

bool WindowHelper::ensureFollowerFilterInstalled() {
#ifdef Q_OS_WIN
    if (m_followerFilterInstalled)
        return true;
    QCoreApplication *app = QCoreApplication::instance();
    if (!app) {
        qWarning() << "prism::WindowHelper: QCoreApplication 未创建, 无法注册窗口跟随";
        return false;
    }
    app->installNativeEventFilter(this);
    m_followerFilterInstalled = true;
    return true;
#else
    return false;
#endif
}

qreal WindowHelper::logicalReservedExtent(qulonglong hostHwnd, int edge) const {
    qreal extent = 0.0;
    for (auto it = m_followerReservations.cbegin();
         it != m_followerReservations.cend(); ++it) {
        const WindowFollowerReservation &reservation = it.value();
        if (reservation.hostHwnd == hostHwnd && reservation.edge == edge
            && reservation.logicalExtent > extent) {
            extent = reservation.logicalExtent;
        }
    }
    return extent;
}

int WindowHelper::nativeReservedExtent(qulonglong hostHwnd, int edge) const {
    int extent = 0;
    for (auto it = m_followers.cbegin(); it != m_followers.cend(); ++it) {
        const WindowFollowerBinding &binding = it.value();
        if (binding.hostHwnd == hostHwnd && binding.edge == edge
            && binding.outwardExtent > extent) {
            extent = binding.outwardExtent;
        }
    }
    return extent;
}

bool WindowHelper::logicalAttachmentRect(
    const QVariant &hostWindow, int position, qreal width, qreal height,
    qreal gap, qreal stackOffset, QRect &rect) const {
    auto *nativeHost = qobject_cast<QWindow *>(qvariant_cast<QObject *>(hostWindow));
    if (!nativeHost || !detail::isWindowAttachmentPosition(position)
        || width <= 0 || height <= 0 || gap < 0 || stackOffset < 0) {
        return false;
    }
    const QRect hostGeometry = nativeHost->frameGeometry();
    const detail::WindowFollowerRect hostRect{
        hostGeometry.left(), hostGeometry.top(),
        hostGeometry.right() + 1, hostGeometry.bottom() + 1};
    const int edge = detail::attachmentEdge(position);
    const int reserved = qMax(
        0, qRound(logicalReservedExtent(
               static_cast<qulonglong>(nativeHost->winId()), edge)));
    const detail::WindowFollowerRect attached = detail::attachedWindowRect(
        hostRect, qMax(1, qRound(width)), qMax(1, qRound(height)), position,
        reserved, qMax(0, qRound(gap)), qMax(0, qRound(stackOffset)));
    rect = QRect(attached.left, attached.top,
                 attached.right - attached.left, attached.bottom - attached.top);
    return true;
}

QVariantMap WindowHelper::windowAttachmentGeometry(
    const QVariant &hostWindow, int position, qreal width, qreal height,
    qreal gap, qreal stackOffset) {
    if (!winIdFromVariant(hostWindow))
        return {};
    QRect rect;
    if (!logicalAttachmentRect(
            hostWindow, position, width, height, gap, stackOffset, rect)) {
        return {};
    }
    return {
        {QStringLiteral("x"), rect.x()},
        {QStringLiteral("y"), rect.y()},
        {QStringLiteral("width"), rect.width()},
        {QStringLiteral("height"), rect.height()},
    };
}

bool WindowHelper::registerNativeAttachment(
    const QVariant &hostWindow, const QVariant &attachedWindow, int position,
    qreal width, qreal height, qreal gap, qreal stackOffset) {
#ifdef Q_OS_WIN
    auto *nativeHost = qobject_cast<QWindow *>(qvariant_cast<QObject *>(hostWindow));
    if (!nativeHost || !ensureFollowerFilterInstalled())
        return false;
    const qulonglong hostHwnd = static_cast<qulonglong>(nativeHost->winId());
    const qulonglong attachedHwnd = winIdFromVariant(attachedWindow);
    if (!hostHwnd || !attachedHwnd)
        return false;
    RECT hostNativeRect{};
    if (!GetWindowRect(reinterpret_cast<HWND>(hostHwnd), &hostNativeRect))
        return false;
    qreal scale = nativeHost->devicePixelRatio();
    if (scale <= 0)
        scale = 1.0;
    const int physicalWidth = qMax(1, qRound(width * scale));
    const int physicalHeight = qMax(1, qRound(height * scale));
    const int physicalGap = qMax(0, qRound(gap * scale));
    const int physicalStackOffset = qMax(0, qRound(stackOffset * scale));
    const detail::WindowFollowerRect hostRect{
        hostNativeRect.left, hostNativeRect.top,
        hostNativeRect.right, hostNativeRect.bottom};
    const detail::WindowFollowerRect attached = detail::attachedWindowRect(
        hostRect, physicalWidth, physicalHeight, position,
        nativeReservedExtent(hostHwnd, detail::attachmentEdge(position)),
        physicalGap, physicalStackOffset);
    if (!SetWindowPos(
            reinterpret_cast<HWND>(attachedHwnd),
            reinterpret_cast<HWND>(hostHwnd),
            attached.left, attached.top,
            attached.right - attached.left,
            attached.bottom - attached.top,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER))
        return false;
    m_attachments.insert(attachedHwnd,
                         {hostHwnd, attachedHwnd, position, physicalWidth,
                          physicalHeight, physicalGap, physicalStackOffset});
    return true;
#else
    Q_UNUSED(hostWindow); Q_UNUSED(attachedWindow); Q_UNUSED(position);
    Q_UNUSED(width); Q_UNUSED(height); Q_UNUSED(gap); Q_UNUSED(stackOffset);
    return false;
#endif
}

bool WindowHelper::registerWindowAttachment(
    const QVariant &hostWindow, const QVariant &attachedWindow, int position,
    qreal width, qreal height, qreal gap, qreal stackOffset) {
    if (!winIdFromVariant(hostWindow) || !winIdFromVariant(attachedWindow)
        || !detail::isWindowAttachmentPosition(position)
        || width <= 0 || height <= 0 || gap < 0 || stackOffset < 0)
        return false;
    if (registerNativeAttachment(
            hostWindow, attachedWindow, position, width, height, gap,
            stackOffset))
        return true;
    QRect rect;
    if (!logicalAttachmentRect(
            hostWindow, position, width, height, gap, stackOffset, rect))
        return false;
    auto *attached = qobject_cast<QWindow *>(qvariant_cast<QObject *>(attachedWindow));
    if (!attached)
        return false;
    attached->setGeometry(rect);
    return true;
}

bool WindowHelper::unregisterWindowAttachment(const QVariant &attachedWindow) {
    const qulonglong attachedHwnd = winIdFromVariant(attachedWindow);
    if (!attachedHwnd || !m_followerFilterInstalled)
        return false;
    return m_attachments.remove(attachedHwnd);
}

void WindowHelper::syncAttachments(
    qulonglong hostHwnd, const detail::WindowFollowerRect &hostRect) {
#ifdef Q_OS_WIN
    for (auto it = m_attachments.cbegin(); it != m_attachments.cend(); ++it) {
        const WindowAttachmentBinding &binding = it.value();
        if (binding.hostHwnd != hostHwnd)
            continue;
        const detail::WindowFollowerRect attached = detail::attachedWindowRect(
            hostRect, binding.width, binding.height, binding.position,
            nativeReservedExtent(hostHwnd,
                                 detail::attachmentEdge(binding.position)),
            binding.gap, binding.stackOffset);
        SetWindowPos(
            reinterpret_cast<HWND>(binding.followerHwnd),
            reinterpret_cast<HWND>(binding.hostHwnd),
            attached.left, attached.top,
            attached.right - attached.left,
            attached.bottom - attached.top,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
#else
    Q_UNUSED(hostHwnd); Q_UNUSED(hostRect);
#endif
}

bool WindowHelper::registerWindowFollower(
    const QVariant &hostWindow, const QVariant &followerWindow,
    int edge, qreal logicalExtent) {
#ifdef Q_OS_WIN
    QObject *hostObject = qvariant_cast<QObject *>(hostWindow);
    QObject *followerObject = qvariant_cast<QObject *>(followerWindow);
    auto *nativeHostWindow = qobject_cast<QWindow *>(hostObject);
    auto *nativeFollowerWindow = qobject_cast<QWindow *>(followerObject);
    if (!nativeHostWindow || !nativeFollowerWindow
        || !detail::isWindowFollowerEdge(edge)
        || logicalExtent <= 0
        || !ensureFollowerFilterInstalled())
        return false;

    const qulonglong hostHwnd = static_cast<qulonglong>(nativeHostWindow->winId());
    const qulonglong followerHwnd = static_cast<qulonglong>(nativeFollowerWindow->winId());
    if (!hostHwnd || !followerHwnd
        || GetWindow(reinterpret_cast<HWND>(followerHwnd), GW_OWNER) != nullptr)
        return false;

    RECT hostNativeRect{};
    if (!GetWindowRect(reinterpret_cast<HWND>(hostHwnd), &hostNativeRect))
        return false;
    const qreal scale = nativeHostWindow->devicePixelRatio();
    const int physicalExtent = qMax(1, qRound(logicalExtent * scale));
    const detail::WindowFollowerRect hostRect{
        hostNativeRect.left, hostNativeRect.top,
        hostNativeRect.right, hostNativeRect.bottom};
    const detail::WindowFollowerRect followerRect =
        detail::followerRectForExtent(hostRect, physicalExtent, edge);
    if (!SetWindowPos(
            reinterpret_cast<HWND>(followerHwnd), reinterpret_cast<HWND>(hostHwnd),
            followerRect.left, followerRect.top,
            followerRect.right - followerRect.left,
            followerRect.bottom - followerRect.top,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER))
        return false;
    m_followers.insert(
        followerHwnd,
        {hostHwnd, followerHwnd, edge, physicalExtent});
    // Emit only when the reservation actually changes, like Python.
    // 与 Python 一致, 仅在占位真实变化时发出信号。
    const auto previous = m_followerReservations.constFind(followerHwnd);
    const bool reservationChanged =
        previous == m_followerReservations.cend()
        || previous->hostHwnd != hostHwnd || previous->edge != edge
        || previous->logicalExtent != logicalExtent;
    m_followerReservations.insert(
        followerHwnd, {hostHwnd, edge, logicalExtent});
    if (reservationChanged)
        emit windowFollowerReservationsChanged();
    return true;
#else
    Q_UNUSED(hostWindow); Q_UNUSED(followerWindow); Q_UNUSED(edge);
    Q_UNUSED(logicalExtent);
    return false;
#endif
}

bool WindowHelper::updateWindowFollowerGeometry(
    const QVariant &hostWindow, const QVariant &followerWindow,
    int edge, qreal logicalExtent) {
    if (!detail::isWindowFollowerEdge(edge) || logicalExtent <= 0)
        return false;
    QObject *hostObject = qvariant_cast<QObject *>(hostWindow);
    QObject *followerObject = qvariant_cast<QObject *>(followerWindow);
    auto *nativeHostWindow = qobject_cast<QWindow *>(hostObject);
    auto *nativeFollowerWindow = qobject_cast<QWindow *>(followerObject);
    if (!nativeHostWindow || !nativeFollowerWindow)
        return false;

#ifdef Q_OS_WIN
    const qulonglong hostHwnd = static_cast<qulonglong>(nativeHostWindow->winId());
    const qulonglong followerHwnd = static_cast<qulonglong>(nativeFollowerWindow->winId());
    RECT hostNativeRect{};
    if (hostHwnd && followerHwnd
        && GetWindow(reinterpret_cast<HWND>(followerHwnd), GW_OWNER) == nullptr
        && GetWindowRect(reinterpret_cast<HWND>(hostHwnd), &hostNativeRect)) {
        const qreal scale = nativeHostWindow->devicePixelRatio();
        const int physicalExtent = qMax(1, qRound(logicalExtent * scale));
        const detail::WindowFollowerRect hostRect{
            hostNativeRect.left, hostNativeRect.top,
            hostNativeRect.right, hostNativeRect.bottom};
        const detail::WindowFollowerRect followerRect =
            detail::followerRectForExtent(hostRect, physicalExtent, edge);
        if (SetWindowPos(
                reinterpret_cast<HWND>(followerHwnd), reinterpret_cast<HWND>(hostHwnd),
                followerRect.left, followerRect.top,
                followerRect.right - followerRect.left,
                followerRect.bottom - followerRect.top,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER))
            return true;
    }
#endif

    const QRect hostGeometry = nativeHostWindow->frameGeometry();
    const detail::WindowFollowerRect hostRect{
        hostGeometry.left(), hostGeometry.top(),
        hostGeometry.right() + 1, hostGeometry.bottom() + 1};
    const detail::WindowFollowerRect followerRect =
        detail::followerRectForExtent(
            hostRect, qMax(1, qRound(logicalExtent)), edge);
    nativeFollowerWindow->setGeometry(QRect(
        followerRect.left, followerRect.top,
        followerRect.right - followerRect.left,
        followerRect.bottom - followerRect.top));
    return true;
}

bool WindowHelper::unregisterWindowFollower(const QVariant &followerWindow) {
#ifdef Q_OS_WIN
    const qulonglong followerHwnd = winIdFromVariant(followerWindow);
    if (!followerHwnd)
        return false;
    const bool followerRemoved = m_followers.remove(followerHwnd);
    const bool reservationRemoved = m_followerReservations.remove(followerHwnd);
    if (reservationRemoved)
        emit windowFollowerReservationsChanged();
    return followerRemoved || reservationRemoved;
#else
    Q_UNUSED(followerWindow);
    return false;
#endif
}

bool WindowHelper::activateWindowGroup(qulonglong windowHwnd) {
#ifdef Q_OS_WIN
    qulonglong hostHwnd = windowHwnd;
    const auto clickedFollower = m_followers.constFind(windowHwnd);
    if (clickedFollower != m_followers.cend()) {
        hostHwnd = clickedFollower->hostHwnd;
    } else {
        const auto clickedAttachment = m_attachments.constFind(windowHwnd);
        if (clickedAttachment != m_attachments.cend())
            hostHwnd = clickedAttachment->hostHwnd;
    }
    QList<qulonglong> followerHwnds;
    for (auto it = m_followers.cbegin(); it != m_followers.cend(); ++it) {
        if (it->hostHwnd == hostHwnd)
            followerHwnds.append(it->followerHwnd);
    }
    for (auto it = m_attachments.cbegin(); it != m_attachments.cend(); ++it) {
        if (it->hostHwnd == hostHwnd)
            followerHwnds.append(it->followerHwnd);
    }
    if (followerHwnds.isEmpty())
        return false;
    const UINT flags =
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    // Let the host consume activation while preserving the original mouse click.
    // 由宿主接管激活,同时保留原窗口的鼠标点击。
    const detail::WindowFollowerActivationResult result =
        detail::activateWindowFollowerGroup(
            hostHwnd, followerHwnds,
            [](qulonglong window) {
                return SetForegroundWindow(reinterpret_cast<HWND>(window)) != FALSE;
            },
            [flags](qulonglong window, qulonglong insertAfter) {
                return SetWindowPos(
                    reinterpret_cast<HWND>(window),
                    reinterpret_cast<HWND>(insertAfter),
                    0, 0, 0, 0, flags) != FALSE;
            });
    if (!result.hostActivated) {
        qWarning() << "prism::WindowHelper: 宿主窗口原生激活失败";
        return false;
    }
    if (!result.hostPromoted)
        qWarning() << "prism::WindowHelper: 宿主窗口原生抬升失败";
    if (!result.followersPlaced)
        qWarning() << "prism::WindowHelper: 一个或多个附属窗口原生抬升失败";
    return true;
#else
    Q_UNUSED(windowHwnd);
    return false;
#endif
}

bool WindowHelper::nativeEventFilter(
    const QByteArray &eventType, void *message, qintptr *result) {
#ifdef Q_OS_WIN
    if (eventType != "windows_generic_MSG" || !message)
        return false;
    MSG *msg = static_cast<MSG *>(message);
    if (msg->message == WM_MOUSEACTIVATE && result
        && activateWindowGroup(reinterpret_cast<qulonglong>(msg->hwnd))) {
        *result = MA_NOACTIVATE;
        return true;
    }
    if (msg->message == WM_WINDOWPOSCHANGING && msg->lParam) {
        const qulonglong windowHwnd = reinterpret_cast<qulonglong>(msg->hwnd);
        qulonglong followerHostHwnd = 0;
        const auto follower = m_followers.constFind(windowHwnd);
        if (follower != m_followers.cend()) {
            followerHostHwnd = follower->hostHwnd;
        } else {
            const auto attachment = m_attachments.constFind(windowHwnd);
            if (attachment != m_attachments.cend())
                followerHostHwnd = attachment->hostHwnd;
        }
        if (followerHostHwnd) {
            WINDOWPOS *windowPos = reinterpret_cast<WINDOWPOS *>(msg->lParam);
            const HWND hostHwnd = reinterpret_cast<HWND>(followerHostHwnd);
            // Mirror external follower Z-order requests without activating the host.
            // 同步外部附属窗口的 Z 序请求,但不激活宿主窗口。
            if (!(windowPos->flags & SWP_NOZORDER)
                && windowPos->hwndInsertAfter != hostHwnd
                && !SetWindowPos(
                    hostHwnd, windowPos->hwndInsertAfter,
                    0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER)) {
                qWarning() << "prism::WindowHelper: 宿主窗口原生抬升失败";
            }
            windowPos->hwndInsertAfter = hostHwnd;
            windowPos->flags &= ~SWP_NOZORDER;
            windowPos->flags |= SWP_NOOWNERZORDER;
        } else {
            // WM_WINDOWPOSCHANGING carries the proposed host RECT one message
            // earlier than WM_MOVING; mirror it immediately for zero-lag drag.
            // WM_WINDOWPOSCHANGING 比 WM_MOVING 更早携带宿主候选 RECT，立即同步以消除拖动滞后。
            const WINDOWPOS *windowPos = reinterpret_cast<WINDOWPOS *>(msg->lParam);
            if (!(windowPos->flags & SWP_NOMOVE)) {
                int hostWidth = windowPos->cx;
                int hostHeight = windowPos->cy;
                if (windowPos->flags & SWP_NOSIZE) {
                    RECT currentHostRect{};
                    if (GetWindowRect(msg->hwnd, &currentHostRect)) {
                        hostWidth = currentHostRect.right - currentHostRect.left;
                        hostHeight = currentHostRect.bottom - currentHostRect.top;
                    }
                }
                if (hostWidth <= 0 || hostHeight <= 0)
                    return false;
                const detail::WindowFollowerRect hostRect{
                    windowPos->x, windowPos->y,
                    windowPos->x + hostWidth,
                    windowPos->y + hostHeight};
                for (auto it = m_followers.cbegin(); it != m_followers.cend(); ++it) {
                    const WindowFollowerBinding &binding = it.value();
                    if (binding.hostHwnd != reinterpret_cast<qulonglong>(msg->hwnd))
                        continue;
                    const detail::WindowFollowerRect followerRect =
                        detail::followerRectForExtent(
                            hostRect, binding.outwardExtent, binding.edge);
                    SetWindowPos(
                        reinterpret_cast<HWND>(binding.followerHwnd),
                        reinterpret_cast<HWND>(binding.hostHwnd),
                        followerRect.left, followerRect.top,
                        followerRect.right - followerRect.left,
                        followerRect.bottom - followerRect.top,
                        SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
                syncAttachments(reinterpret_cast<qulonglong>(msg->hwnd), hostRect);
            }
        }
        return false;
    }
    if ((msg->message != WM_MOVING && msg->message != WM_SIZING) || !msg->lParam)
        return false;

    RECT *rect = reinterpret_cast<RECT *>(msg->lParam);
    const detail::WindowFollowerRect hostRect{
        rect->left, rect->top, rect->right, rect->bottom};
    for (auto it = m_followers.cbegin(); it != m_followers.cend(); ++it) {
        const WindowFollowerBinding &binding = it.value();
        if (binding.hostHwnd != reinterpret_cast<qulonglong>(msg->hwnd))
            continue;
        const detail::WindowFollowerRect follower =
            detail::followerRectForExtent(
                hostRect, binding.outwardExtent, binding.edge);
        SetWindowPos(
            reinterpret_cast<HWND>(binding.followerHwnd),
            reinterpret_cast<HWND>(binding.hostHwnd),
            follower.left, follower.top,
            follower.right - follower.left, follower.bottom - follower.top,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
    syncAttachments(reinterpret_cast<qulonglong>(msg->hwnd), hostRect);
#else
    Q_UNUSED(eventType); Q_UNUSED(message); Q_UNUSED(result);
#endif
    return false;
}

}  // namespace prism
