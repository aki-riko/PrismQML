// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."
import "../SkinResolver.js" as SkinResolver
import "../effects"

// ContentFrame - Reusable content area with rounded corner and border 可复用的圆角边框内容区域
// Used by Window and compact-nav window 用于 Window 和 compact-nav window
Item {
    id: root
    
    // ==================== Required Props 必需属性 ====================
    required property color backgroundColor
    required property int cornerRadius
    
    // ==================== Public Props 公开属性 ====================
    property bool ticketPaperEnabled: true
    property real paperOriginX: 0
    property real paperOriginY: 0
    // Leading width where the frame surface steps aside so the window backdrop
    // shows through; the content area still spans the full width.
    // 内容框表面在左侧让出的宽度，让窗口背板透出；内容区仍铺满整宽。
    property real leadingInset: 0
    // Explicit context is used by a window surface that has been reparented.
    // 普通内容自动继承最近范围；窗口表面重挂后可显式传入上下文。
    property var skinContext: null
    default property alias content: contentItem.data

    // ==================== Readonly State 只读状态 ====================
    readonly property var effectiveSkinContext:
        skinContext || _nearestSkinContext || Enums
    readonly property var _skin: effectiveSkinContext
    // Automatic scope lookup stays local to descendants; only an explicit
    // bridge must short-circuit their own ancestor walk.
    // 后代的自动范围查找保持独立；只有显式桥接才需要截断其自身祖先查找。
    readonly property var _prismSkinScopeContext: skinContext || null
    readonly property int _effectiveRadius: _skin.surfaceRadius(cornerRadius)
    readonly property real _effectiveBorderWidth: _skin.surfaceBorderWidth(_skin.border.thin)
    // Outlined skins use their ink border; Fluent keeps the content border.
    // 描边皮肤使用自身油墨边框；Fluent 保持内容边框。
    readonly property color _borderColor: _skin.hasOutlinedSurfaces
        ? _skin.borderColor : _skin.stateColor.contentBorder
    // Invalid or negative input yields nothing; the inset never exceeds the frame.
    // 非法或负值不让位；让位宽度不超过内容框本身。
    readonly property real _leadingInset: isFinite(leadingInset) && leadingInset > 0
        ? Math.min(leadingInset, width) : 0

    // ==================== Internal Props 内部属性 ====================
    readonly property var _nearestSkinContext: skinContext
        ? null : SkinResolver.nearestContext(parent)

    onEffectiveSkinContextChanged: borderCanvas.requestPaint()

    // ==================== Content 内容 ====================
    // Background. 背景。
    Rectangle {
        id: background
        objectName: "contentFrameBackground"
        anchors.fill: parent
        anchors.leftMargin: root._leadingInset
        color: root.backgroundColor
        radius: root._effectiveRadius

        TicketPaper {
            anchors.fill: parent
            skinContext: root.effectiveSkinContext
            patternOriginX: root.paperOriginX + root._leadingInset
            patternOriginY: root.paperOriginY
            visible: root.ticketPaperEnabled && root._skin.isVintageTicket
        }
        
        // Bottom-left corner fill. 左下角填充。
        Rectangle {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            width: root._effectiveRadius
            height: root._effectiveRadius
            color: parent.color
        }
        
        // Top-right corner fill. 右上角填充。
        Rectangle {
            anchors.right: parent.right
            anchors.top: parent.top
            width: root._effectiveRadius
            height: root._effectiveRadius
            color: parent.color
        }

        // Leading corner fill. A surface that steps aside is cut by an interior
        // seam, not by a window corner, so its leading top corner must square off
        // the way the bottom-left corner already does; a rounded corner there
        // would leave a notch between the seam and the border.
        // 让位侧角填充。让位的表面由内部接缝切断、而非窗口圆角，因此其顶角须像已方掉的
        // 左下角一样方掉；留着圆角会在接缝与描边之间豁出一个缺口。
        Rectangle {
            objectName: "contentFrameLeadingCornerFill"
            visible: root._leadingInset > 0
            // Anchors rather than x, so RTL mirroring keeps it beside the seam.
            // 用锚点而非 x, 使 RTL 镜像时它仍贴着接缝。
            anchors.left: parent.left
            anchors.top: parent.top
            width: root._effectiveRadius
            height: root._effectiveRadius
            color: parent.color
        }
    }

    // Leading divider. While the surface steps aside, the line between the
    // window navigation and the in-page rail stays where the frame's left
    // edge used to be; it stays hidden when nothing steps aside.
    // 左侧分隔线。表面让位期间，窗口导航与页内窄栏之间的分隔线留在内容框原左边缘；
    // 不让位时隐藏。
    Rectangle {
        objectName: "contentFrameLeadingDivider"
        visible: root._leadingInset > 0
        // An anchor rather than x: 0, so RTL mirroring moves it beside the navigation.
        // 用锚点而非 x: 0, 使 RTL 镜像时它随导航移到另一侧。
        anchors.left: parent.left
        y: 0
        width: root._effectiveBorderWidth
        height: parent.height
        color: root._borderColor
    }

    // Leading cap. While the surface steps aside, the top edge has to keep
    // starting at the frame's own left edge: the canvas below only covers the
    // remaining surface, so its top edge begins after the radius and leaves the
    // strip's top open. This walks the edge straight from the left corner to
    // where the squared outline takes over, so the strip's top stays closed.
    // 让位段首。表面让位期间顶边仍须从内容框自身左边缘起画：下方画布只覆盖剩余的
    // 表面，其顶边从圆角之后才开始，会让条带顶部豁开。这里把顶边从左角直线拉到方角
    // 轮廓接管处，使条带顶部保持闭合。
    Rectangle {
        objectName: "contentFrameLeadingCap"
        visible: root._leadingInset > 0
        // An anchor rather than x: 0, so RTL mirroring keeps it by the navigation.
        // 用锚点而非 x: 0, 使 RTL 镜像时它仍贴着导航一侧。
        anchors.left: parent.left
        y: 0
        width: Math.min(root._leadingInset + root._effectiveRadius, root.width)
        height: root._effectiveBorderWidth
        color: root._borderColor
    }

    // Border canvas. 边框画布。
    Canvas {
        id: borderCanvas
        objectName: "contentFrameBorder"
        anchors.fill: parent
        anchors.leftMargin: root._leadingInset

        onPaint: {
            var ctx = getContext("2d")
            var w = width, h = height, r = root._effectiveRadius
            ctx.clearRect(0, 0, w, h)
            ctx.strokeStyle = root._borderColor.toString()
            ctx.lineWidth = root._effectiveBorderWidth
            var off = ctx.lineWidth / 2  // Center the stroke on pixels. 将描边中心与像素对齐。
            if (r <= off) {
                // Join square top and left strokes at one physical-pixel center.
                // 方角顶边与左边在同一个物理像素中心连续转折。
                ctx.beginPath()
                ctx.moveTo(w, off)
                ctx.lineTo(off, off)
                ctx.lineTo(off, h)
                ctx.stroke()
            } else if (root._leadingInset > 0) {
                // A surface cut by the leading seam has no window corner there: its
                // top-left corner is an interior junction, so the outline squares off
                // and the cap outside carries the top edge across the strip. Keeping
                // the arc would draw it on top of that cap as a doubled curl.
                // 被让位接缝切断的表面在那里不是窗口角：其左上角是内部交界，因此轮廓
                // 走直角，由外层段首把顶边横过条带。保留圆弧会与段首叠成双线卷边。
                ctx.beginPath()
                ctx.moveTo(w, off)
                ctx.lineTo(off, off)
                ctx.lineTo(off, h)
                ctx.stroke()
            } else {
                // Top border. 顶部边框。
                ctx.beginPath()
                ctx.moveTo(r, off)
                ctx.lineTo(w, off)
                ctx.stroke()
                // Left border. 左侧边框。
                ctx.beginPath()
                ctx.moveTo(off, r)
                ctx.lineTo(off, h)
                ctx.stroke()
                // Top-left arc. 左上角圆弧。
                ctx.beginPath()
                ctx.arc(r, r, r - off, Math.PI, Math.PI * 1.5)
                ctx.stroke()
            }
        }
        
        Component.onCompleted: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        // Stepping aside reshapes the outline, not only its width. 让位改变的是轮廓
        // 形状, 不只是宽度。
        Connections {
            function onLeadingInsetChanged() { borderCanvas.requestPaint() }
            target: root
        }
    }
    
    // Theme repaint connection. 主题重绘连接。
    Connections {
        function onIsDarkChanged() { borderCanvas.requestPaint() }
        function onSkinChanged() { borderCanvas.requestPaint() }
        target: root.effectiveSkinContext
    }
    
    // Content container. 内容容器。
    Item {
        id: contentItem
        anchors.fill: parent
        anchors.topMargin: root._effectiveBorderWidth
        anchors.leftMargin: root._effectiveBorderWidth
        clip: true

        // Clear input focus from blank space; keep this below page content. 点击空白处清除输入焦点，并保持在页面内容下方。
        MouseArea {
            anchors.fill: parent
            z: root._skin.zIndex.background
            onClicked: contentItem.forceActiveFocus()
        }
    }

}
