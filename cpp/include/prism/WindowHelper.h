// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - WindowHelper (镜像 Python core/window_helper.py)
#pragma once

#include <QAbstractNativeEventFilter>
#include <QByteArray>
#include <QHash>
#include <QObject>
#include <QRect>
#include <QString>
#include <QUrl>
#include <QVariant>
#include <QVariantMap>

namespace prism {

namespace detail {
struct WindowFollowerRect;
}

// WindowHelper - 任务栏/Alt-Tab 应用图标 (QML: WindowHelper.setAppIcon)
class WindowHelper : public QObject, public QAbstractNativeEventFilter {
    Q_OBJECT
public:
    static WindowHelper *instance();
signals:
    // Emitted when a follower reservation is added, changed or removed so
    // outside notifications re-attach; mirrors Python.
    // 附属窗口占位新增/变化/移除时发出, 外侧通知据此重新贴边; 镜像 Python。
    void windowFollowerReservationsChanged();
public slots:
    void setAppIcon(const QString &icon);
    QString resolveDroppedFolderPath(const QUrl &folderUrl) const;
    QVariantMap availableScreenGeometryAt(int x, int y) const;
    QVariantMap screenGeometryAt(int x, int y) const;
    qreal easingValueForProgress(int easingType, qreal progress) const;
    bool ensurePopupWindowOwner(
        const QVariant &popupWindow, const QVariant &ownerWindow);
    // clearPopupWindowOwner - 解除弹层与宿主窗口的原生 owner 关系
    bool clearPopupWindowOwner(
        const QVariant &popupWindow, const QVariant &ownerWindow);
    bool releasePopupWindowCapture(
        const QVariant &popupWindow, const QVariant &ownerWindow);
    bool registerWindowFollower(
        const QVariant &hostWindow, const QVariant &followerWindow,
        int edge, qreal logicalExtent);
    bool updateWindowFollowerGeometry(
        const QVariant &hostWindow, const QVariant &followerWindow,
        int edge, qreal logicalExtent);
    bool unregisterWindowFollower(const QVariant &followerWindow);
    // windowAttachmentGeometry - 计算外侧通知的逻辑附着矩形; 非法参数返回空映射。
    // Mirrors Python windowAttachmentGeometry: returns x/y/width/height or {}.
    QVariantMap windowAttachmentGeometry(
        const QVariant &hostWindow, int position, qreal width, qreal height,
        qreal gap, qreal stackOffset);
    // registerWindowAttachment - 注册外侧通知窗口的原生附着 (失败时回退 Qt setGeometry)。
    // Mirrors Python registerWindowAttachment, including the Qt fallback.
    bool registerWindowAttachment(
        const QVariant &hostWindow, const QVariant &attachedWindow,
        int position, qreal width, qreal height, qreal gap,
        qreal stackOffset);
    bool unregisterWindowAttachment(const QVariant &attachedWindow);
    // devicePixelRatioAt - 全局坐标所在屏幕的设备缩放, 无屏幕时回退 1.0。
    qreal devicePixelRatioAt(int x, int y) const;

public:
    bool nativeEventFilter(
        const QByteArray &eventType, void *message, qintptr *result) override;

private:
    explicit WindowHelper(QObject *parent = nullptr) : QObject(parent) {}
    static QString resolveIconPath(const QString &icon);
    static qulonglong winIdFromVariant(const QVariant &window);
    bool ensureFollowerFilterInstalled();
    bool activateWindowGroup(qulonglong windowHwnd);

    struct WindowFollowerBinding {
        qulonglong hostHwnd;
        qulonglong followerHwnd;
        int edge;
        int outwardExtent;
    };

    // Logical reservation per follower, mirroring Python _follower_reservations.
    // 每个附属窗口的逻辑占位, 镜像 Python _follower_reservations。
    struct WindowFollowerReservation {
        qulonglong hostHwnd;
        int edge;
        qreal logicalExtent;
    };

    // One exact-size outside attachment in native (physical) pixels.
    // 一条精确外侧附着关系, 使用原生(物理)像素。
    struct WindowAttachmentBinding {
        qulonglong hostHwnd;
        qulonglong followerHwnd;
        int position;
        int width;
        int height;
        int gap;
        int stackOffset;
    };

    QHash<qulonglong, WindowFollowerBinding> m_followers;
    QHash<qulonglong, WindowFollowerReservation> m_followerReservations;
    QHash<qulonglong, WindowAttachmentBinding> m_attachments;
    bool m_followerFilterInstalled = false;

    qreal logicalReservedExtent(qulonglong hostHwnd, int edge) const;
    int nativeReservedExtent(qulonglong hostHwnd, int edge) const;
    // Logical attachment rect; shared by the public slot and the Qt fallback.
    // 逻辑附着矩形; 公开 slot 与 Qt 回退共用。
    bool logicalAttachmentRect(const QVariant &hostWindow, int position,
                               qreal width, qreal height, qreal gap,
                               qreal stackOffset, QRect &rect) const;
    bool registerNativeAttachment(const QVariant &hostWindow,
                                  const QVariant &attachedWindow, int position,
                                  qreal width, qreal height, qreal gap,
                                  qreal stackOffset);
    // Sync every attachment of one host against a proposed native host RECT.
    // 按宿主候选原生 RECT 同步该宿主的全部附着窗口。
    void syncAttachments(qulonglong hostHwnd,
                         const detail::WindowFollowerRect &hostRect);
};

}  // namespace prism
