// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../../../"
import "../../../containers/Separator"
import "../../../data"
import "../../../icons"
import QtQuick

// TableHeader - Header renderer for TableWidget 表格头部渲染器
Row {
    id: root

    // ==================== Required Props 必需属性 ====================
    required property var table

    anchors.fill: parent

    Repeater {
        model: root.table._safeColumns

        Item {
            id: headerItem

            readonly property var columnData: modelData || ({})
            // 本列是否为正在被拖拽的源列（拖拽期间做半透明，表示"它正在移动"）
            readonly property bool dragging: root.table._columnDragSourceIndex === index
            // 本列是否为当前落点（落点列左侧绘制强调色插入线）
            readonly property bool dropTarget: root.table._columnDragging
                && root.table._columnDragTargetIndex === index
            // 落点在源列右侧时插入线画在目标列右缘，左侧时画在左缘 —— 让插入位置符合直觉
            readonly property bool dropAfter: root.table._columnDragTargetIndex > index

            // ==================== Readonly State 只读状态 ====================
            readonly property bool hovered: headerHoverArea.containsMouse
            // Touch has no hover preview: on touch the hover treatment follows the press
            // 触摸没有 hover 预览: 触摸端 hover 视觉只在按压时生效, 避免松手后残留
            readonly property bool _touchActive: Touch.feedback(
                hovered, sortArea.pressed || resizeHandle.pressed
            )
            readonly property bool sortable: root.table.sortingEnabled && !!columnData.role
            readonly property bool sorted: root.table.sortColumn === index

            width: root.table._columnPixelWidths[index] || 60
            height: parent.height
            // 拖拽源列浮到上层，避免被相邻列分隔线压住
            z: dragging ? Enums.zIndex.controlsAbove : Enums.zIndex.base
            opacity: dragging ? 0.6 : 1.0

            Behavior on opacity {
                NumberAnimation { duration: Enums.duration.fast }
            }

            MouseArea {
                id: headerHoverArea
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.NoButton
            }

            Row {
                anchors.centerIn: parent
                spacing: Enums.spacing.xs

                Label {
                    type: Enums.label.type_caption
                    text: headerItem.columnData.text || ""
                    font.bold: true
                    color: root.table.secondaryColor
                }

                Icon {
                    visible: headerItem.sortable && headerItem.sorted
                    icon: headerItem.sorted
                        ? (root.table.sortOrder === 0 ? "ArrowSortUp" : "ArrowSortDown")
                        : "ArrowSort"
                    iconSize: Enums.typography.caption
                    color: root.table.secondaryColor
                }
            }

            MouseArea {
                id: sortArea

                anchors.fill: parent
                enabled: headerItem.sortable
                hoverEnabled: true
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: root.table.toggleSort(index)
            }

            // Column drag reorder 列拖拽重排
            // 🔴 必须是**直接子项**，不能包进 Loader：实测（2026-11-29，真实鼠标事件）
            //    直接子项的 DragHandler 正常收到 active，经 Loader 孵化的则**一次都收不到**
            //    （Qt 的手势识别器要求处理者直接挂在可视项的 handler 链上）。
            //    因此这里用 `enabled` 门控而不是按需孵化。
            // DragHandler 是「被动」手势识别器：位移不足阈值时不抢占，
            // 点表头排序、拖分隔线改列宽都与原来一致；只有横向拖过阈值才触发重排。
            DragHandler {
                id: columnDragHandler

                enabled: root.table.columnsMovable
                target: null
                // Only the horizontal axis reorders 只有横向位移参与列重排
                xAxis.enabled: true
                yAxis.enabled: false
                dragThreshold: root.table.columnDragThreshold

                onActiveChanged: {
                    if (active) {
                        root.table._beginColumnDrag(index)
                    } else {
                        root.table._finishColumnDrag(true)
                    }
                }

                onActiveTranslationChanged: {
                    if (!active) return
                    root.table._updateColumnDragTarget(index, activeTranslation.x)
                }

                onCanceled: root.table._finishColumnDrag(false)
            }

            // Drop indicator 落点插入线
            Rectangle {
                readonly property int thickness: Enums.border.medium

                objectName: "tableHeaderDropIndicator"
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                // 目标列在源列右侧就贴右缘，否则贴左缘
                anchors.horizontalCenter: headerItem.dropAfter ? parent.right : parent.left
                width: thickness
                visible: headerItem.dropTarget
                color: Enums.accentColor
                radius: Enums.radius.micro
            }

            Item {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: Enums.spacing.s
                height: parent.height
                visible: index < root.table._safeColumns.length - 1

                Separator {
                    anchors.centerIn: parent
                    type: 1
                    lineWidth: Enums.border.medium
                    lineLength: parent.height * 0.5
                    opacity: headerItem._touchActive || resizeHandle.pressed ? 1.0 : 0.4

                    HoverBehavior on opacity {
                        active: headerItem._touchActive && !resizeHandle.pressed
                        enterDuration: Enums.duration.fast
                        easingType: Easing.OutCubic
                    }
                }

                MouseArea {
                    id: resizeHandle

                    property real startX: 0
                    property real startWidth: 0

                    anchors.fill: parent
                    cursorShape: Qt.SplitHCursor

                    onPressed: (mouse) => {
                        startX = mouse.x
                        startWidth = headerItem.width
                    }

                    onPositionChanged: (mouse) => {
                        if (pressed) {
                            var delta = mouse.x - startX
                            var newWidth = Math.max(50, startWidth + delta)
                            var cols = (root.table._safeColumns || []).slice()
                            cols[index] = Object.assign({}, cols[index] || {}, {width: newWidth})
                            root.table.columns = cols
                        }
                    }
                }
            }
        }
    }
}
