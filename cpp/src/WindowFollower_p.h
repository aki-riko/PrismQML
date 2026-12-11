// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 原生附属窗口几何私有工具
#pragma once

#include <QList>

namespace prism::detail {

enum WindowFollowerEdge {
    WindowFollowerLeft = 0,
    WindowFollowerRight = 1,
    WindowFollowerTop = 2,
    WindowFollowerBottom = 3,
};

// Outside attachment anchors, values mirror the QML notification positions.
// 外侧附着锚点, 取值与 QML 通知位置一致。
enum WindowAttachmentPosition {
    WindowAttachmentTopLeft = 0,
    WindowAttachmentTop = 1,
    WindowAttachmentTopRight = 2,
    WindowAttachmentLeft = 3,
    WindowAttachmentRight = 5,
    WindowAttachmentBottomLeft = 6,
    WindowAttachmentBottom = 7,
    WindowAttachmentBottomRight = 8,
};

inline bool isWindowAttachmentPosition(int position) {
    switch (position) {
        case WindowAttachmentTopLeft:
        case WindowAttachmentTop:
        case WindowAttachmentTopRight:
        case WindowAttachmentLeft:
        case WindowAttachmentRight:
        case WindowAttachmentBottomLeft:
        case WindowAttachmentBottom:
        case WindowAttachmentBottomRight:
            return true;
        default:
            return false;
    }
}

// Floor division for possibly negative operands (mirrors Python //).
// 可能为负时的向下取整除法 (镜像 Python //)。
inline int floorHalf(int value) {
    return value >= 0 ? value / 2 : -((-value + 1) / 2);
}

struct WindowFollowerRect {
    int left;
    int top;
    int right;
    int bottom;
};

struct WindowFollowerPromotionResult {
    bool hostPromoted;
    bool followersPlaced;
};

struct WindowFollowerActivationResult {
    bool hostActivated;
    bool hostPromoted;
    bool followersPlaced;
};

inline bool isWindowFollowerEdge(int edge) {
    return edge >= WindowFollowerLeft && edge <= WindowFollowerBottom;
}

inline WindowFollowerRect followerRect(
    const WindowFollowerRect &host, int followerWidth, int followerHeight, int edge) {
    switch (edge) {
        case WindowFollowerLeft:
            return {host.left - followerWidth, host.top, host.left, host.bottom};
        case WindowFollowerRight:
            return {host.right, host.top, host.right + followerWidth, host.bottom};
        case WindowFollowerTop:
            return {host.left, host.top - followerHeight, host.right, host.top};
        case WindowFollowerBottom:
            return {host.left, host.bottom, host.right, host.bottom + followerHeight};
        default:
            return host;
    }
}

inline WindowFollowerRect followerRectForExtent(
    const WindowFollowerRect &host, int extent, int edge) {
    const int hostWidth = host.right - host.left;
    const int hostHeight = host.bottom - host.top;
    const int followerWidth = edge == WindowFollowerLeft || edge == WindowFollowerRight
        ? extent : hostWidth;
    const int followerHeight = edge == WindowFollowerTop || edge == WindowFollowerBottom
        ? extent : hostHeight;
    return followerRect(host, followerWidth, followerHeight, edge);
}

inline bool sameWindowFollowerRect(
    const WindowFollowerRect &left, const WindowFollowerRect &right) {
    return left.left == right.left && left.top == right.top
        && left.right == right.right && left.bottom == right.bottom;
}

// Resolve one outside attachment anchor to its host edge (mirrors Python
// _attachment_edge). 解析外侧附着锚点所在宿主边 (镜像 Python _attachment_edge)。
inline int attachmentEdge(int position) {
    switch (position) {
        case WindowAttachmentTopLeft:
        case WindowAttachmentLeft:
        case WindowAttachmentBottomLeft:
            return WindowFollowerLeft;
        case WindowAttachmentTopRight:
        case WindowAttachmentRight:
        case WindowAttachmentBottomRight:
            return WindowFollowerRight;
        case WindowAttachmentTop:
            return WindowFollowerTop;
        case WindowAttachmentBottom:
            return WindowFollowerBottom;
        default:
            return WindowFollowerLeft;
    }
}

// Calculate one exact outside attachment RECT (mirrors Python
// _attached_window_rect). 计算一个精确外侧附着窗口 RECT (镜像 Python
// _attached_window_rect)。
inline WindowFollowerRect attachedWindowRect(
    const WindowFollowerRect &host, int followerWidth, int followerHeight,
    int position, int reservedExtent, int gap, int stackOffset) {
    const int edge = attachmentEdge(position);
    const int hostWidth = host.right - host.left;
    const int hostHeight = host.bottom - host.top;
    const int outwardOffset = reservedExtent + gap;

    int left = 0;
    if (edge == WindowFollowerLeft)
        left = host.left - outwardOffset - followerWidth;
    else if (edge == WindowFollowerRight)
        left = host.right + outwardOffset;
    else
        left = host.left + floorHalf(hostWidth - followerWidth);

    int top = 0;
    if (edge == WindowFollowerTop)
        top = host.top - outwardOffset - followerHeight - stackOffset;
    else if (edge == WindowFollowerBottom)
        top = host.bottom + outwardOffset + stackOffset;
    else if (position == WindowAttachmentTopLeft
             || position == WindowAttachmentTopRight)
        top = host.top + stackOffset;
    else if (position == WindowAttachmentBottomLeft
             || position == WindowAttachmentBottomRight)
        top = host.bottom - followerHeight - stackOffset;
    else
        top = host.top + floorHalf(hostHeight - followerHeight) + stackOffset;

    return {left, top, left + followerWidth, top + followerHeight};
}

template <typename Handle>
inline bool isWindowFollowerGroupValid(
    Handle host, const QList<Handle> &followers) {
    if (!host || followers.isEmpty())
        return false;
    for (const Handle follower : followers) {
        if (!follower)
            return false;
    }
    return true;
}

template <typename Handle, typename SetZOrder>
inline WindowFollowerPromotionResult promoteWindowFollowerGroup(
    Handle host, const QList<Handle> &followers, SetZOrder setZOrder) {
    if (!isWindowFollowerGroupValid(host, followers))
        return {false, false};
    const bool hostPromoted = setZOrder(host, Handle{});
    bool followersPlaced = true;
    Handle insertAfter = host;
    for (const Handle follower : followers) {
        const bool followerPlaced = setZOrder(follower, insertAfter);
        followersPlaced = followerPlaced && followersPlaced;
        insertAfter = follower;
    }
    return {hostPromoted, followersPlaced};
}

template <typename Handle, typename Activate, typename SetZOrder>
inline WindowFollowerActivationResult activateWindowFollowerGroup(
    Handle host, const QList<Handle> &followers,
    Activate activate, SetZOrder setZOrder) {
    if (!isWindowFollowerGroupValid(host, followers) || !activate(host))
        return {false, false, false};
    const WindowFollowerPromotionResult promotion =
        promoteWindowFollowerGroup(host, followers, setZOrder);
    return {true, promotion.hostPromoted, promotion.followersPlaced};
}

}  // namespace prism::detail
