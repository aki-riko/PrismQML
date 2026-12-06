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
    }

    // Leading outline. While the surface steps aside, the frame's own left edge
    // is no longer drawn by the surface layers: they moved right by the inset.
    // This draws it instead -- a vertical seam, plus the top and bottom corners
    // of the frame's own left edge, with the same radius the other corners get.
    // Keeping the corners rounded matters: a bare straight line leaves two hard
    // 90-degree junctions where every other corner of the frame is rounded.
    // 让位轮廓。表面让位后，内容框自身的左边不再由表面层绘制：它们已整体右移。
    // 这里代画这条边——一根竖线，加上内容框左边缘的上下两角，圆角半径与其它角一致。
    // 圆角必须保留：只画直条会留下两个 90 度硬角，而内容框其它角都是圆的。
    Canvas {
        id: leadingOutline
        objectName: "contentFrameLeadingOutline"
        visible: root._leadingInset > 0
        // Anchors rather than x, so RTL mirroring keeps it beside the navigation.
        // 用锚点而非 x, 使 RTL 镜像时它仍贴着导航一侧。
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        // Wide enough for the radius the top and bottom corners bend through.
        // 宽度须容纳上下圆角弯曲的半径。
        width: Math.min(root._effectiveRadius + root._effectiveBorderWidth,
                        root.width)
        clip: false

        onPaint: {
            var ctx = getContext("2d")
            var h = height
            var r = root._effectiveRadius
            var off = root._effectiveBorderWidth / 2
            ctx.clearRect(0, 0, width, h)
            ctx.strokeStyle = root._borderColor.toString()
            ctx.lineWidth = root._effectiveBorderWidth
            if (r <= off) {
                // Square corners everywhere; one continuous seam.
                // 全部直角时，一条连续竖线即可。
                ctx.beginPath()
                ctx.moveTo(off, 0)
                ctx.lineTo(off, h)
                ctx.stroke()
            } else {
                // Vertical seam, stopping short of both rounded corners.
                // 竖线：两端各留出圆角的高度。
                ctx.beginPath()
                ctx.moveTo(off, r)
                ctx.lineTo(off, h - r)
                ctx.stroke()
                // Top-left arc, bending towards the top edge.
                // 左上圆弧，朝顶边弯出。
                ctx.beginPath()
                ctx.arc(r, r, r - off, Math.PI, Math.PI * 1.5)
                ctx.stroke()
                // Bottom-left arc, bending towards the bottom edge.
                // 左下圆弧，朝底边弯出。
                ctx.beginPath()
                ctx.arc(r, h - r, r - off, Math.PI * 0.5, Math.PI)
                ctx.stroke()
            }
        }

        Component.onCompleted: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Connections {
            function onIsDarkChanged() { leadingOutline.requestPaint() }
            function onSkinChanged() { leadingOutline.requestPaint() }
            target: root.effectiveSkinContext
        }
        // Stepping aside toggles this outline and changes the frame's width.
        // 让位会切换这层轮廓并改变内容框宽度。
        Connections {
            function onLeadingInsetChanged() { leadingOutline.requestPaint() }
            target: root
        }
    }

    // Leading cap. The strip's top edge has to reach from the frame's left edge
    // to where the surface's own rounded corner begins; the canvas only covers
    // the surface, so its top border starts one radius in and leaves exactly that
    // band open. The cap stops there, so the surface's corner keeps its arc.
    // 让位段首。条带顶边须从内容框左边缘一直伸到表面圆角开始处；画布只覆盖表面，
    // 其顶边从圆角之后才开始，正好让出这一段。段首止于该处，表面的圆角得以保留。
    Rectangle {
        objectName: "contentFrameLeadingCap"
        visible: root._leadingInset > 0
        // Anchors rather than x, so RTL mirroring keeps it beside the navigation.
        // 用锚点而非 x, 使 RTL 镜像时它仍贴着导航一侧。
        anchors.left: parent.left
        // Starts where the arc finishes bending: the arc already carries the very
        // beginning of the top edge, so a straight rule must not overlay it.
        // 从圆弧弯完处起笔：顶边最开头那段已由圆弧承担，直条不得压上去。
        anchors.leftMargin: root._effectiveRadius
        y: 0
        // Runs to where the surface's own top border takes over.
        // 一直铺到表面自身的顶边接上为止。
        width: Math.max(0, Math.min(root._leadingInset - root._effectiveRadius,
                                    root.width))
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
