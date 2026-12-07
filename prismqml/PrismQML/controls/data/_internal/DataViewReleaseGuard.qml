// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../.."
import QtQuick  // After library import: unprefixed native types stay unshadowed 置于库import后:去前缀后保原生类型不被库覆盖

// DataViewReleaseGuard - Hides rows released after a cancelled exit transition
// 数据视图退场兜底 - 隐藏退场过渡被取消后释放的行
//
// A follow-up model change cancels the exit transition, and Qt then releases the row without
// resetting its opacity, so the row keeps showing at a partial opacity. This guard re-checks
// after the exit transition should have finished and hides every row the view no longer owns.
// 后续模型变化会取消退场过渡，Qt 释放该行时不会重置 opacity，该行会以半透明状态继续显示。
// 本兜底在退场过渡应已结束之后复查，并隐藏视图已不再持有的行。
//
// 🔴 2026-12-07 修订：原来的实现**只**在退场过渡播完之后复查（`releaseTimer`），
// 于是整个过渡期间（约 150ms）那些「已被模型移除、却还没淡完」的行会一直
// 停在原地，与正在位移的真实行**重叠**，视觉上是「一行叠一行」。
// 实测（Kaleidos 左栏树，收起 30ms 后）：
//   y=237 idx=-1 opacity=0.998   ← 已从模型移除
//   y=296 idx=1                  （真实行正在上移）
//
// 现在增加**立即复查**：`count` 一变就同步扫一次，把此刻已不再归属视图的行
// 当场隐藏；原来的延时复查保留，用于兜底「退场过渡被后续变更取消」的情形
// （那种行在 count 变化的瞬间仍归属视图，只有等过渡结束后才会露出来）。
QtObject {
    id: guard

    // ==================== Required Props 必需属性 ====================
    required property var view

    // ==================== Public Props 公开属性 ====================
    // Keep the guard inert while the owning view has its transitions disabled.
    // 拥有者关闭过渡动画时兜底保持惰性。
    property bool active: true

    // ==================== Internal Methods 内部方法 ====================
    /// 隐藏「视图已不再持有」的行。
    ///
    /// `liveItems` 的取法决定判据：`view.itemAtIndex(i)` 返回的是**当前应有**的
    /// 行对象；不在这个集合里的子项，就是已经被释放/正在退场、不该再显示的行。
    function hideReleasedRows() {
        var layer = view.contentItem
        if (!layer) return
        var liveItems = []
        for (var liveIndex = 0; liveIndex < view.count; ++liveIndex) {
            var liveItem = view.itemAtIndex(liveIndex)
            if (liveItem) liveItems.push(liveItem)
        }
        // 🔴🔴 2026-12-07 补：**模型整体重建期间必须跳过**。
        //
        //    `count > 0` 但 `itemAtIndex(i)` **一个都取不到**，说明视图正在
        //    clear + 重填的中间态（`TreeView.onModelChanged → Core.rebuildModel`
        //    会先 `internalModel.clear()` 再逐行 append）。此时若按下面逻辑扫，
        //    每一个子项都会因为「不在 liveItems 里」而被隐藏 —— 表现为
        //    **整个列表空掉一帧**，然后再恢复，肉眼就是「整片闪烁」。
        //
        //    实测（Kaleidos 左栏树，一次整体换 model）：
        //      rows per frame = [0, 6, 6, 6, ...]   ← 第一帧整列消失
        //    跳过这个中间态后，重建那一拍不做隐藏，画面直接从旧内容换到新内容。
        if (view.count > 0 && liveItems.length === 0) return
        var children = layer.children
        for (var childIndex = 0; childIndex < children.length; ++childIndex) {
            var child = children[childIndex]
            if (liveItems.indexOf(child) >= 0) continue
            // 🔴 判据必须精确到「这个行**确定不该显示**」，不能只看「不在 liveItems 里」：
            //    模型刚变化的那一拍，`itemAtIndex` 可能还没覆盖到**新增**的行，
            //    把它们一起隐藏会让展开后的行凭空消失
            //    （实测撞上 `test_tree_pointer_gestures` 的展开断言）。
            //
            //    QML 侧读不到 `metaObject()`（那是 Python API），所以用
            //    `typeof` 探测委托是否声明了 `index`：被释放/正在退场的行，
            //    其 index 会变成 -1；仍归属视图的行是 >= 0。
            //    只有读不到 index（自定义委托没声明）时，才退回 liveItems 判据。
            var hasIndex = (child.index !== undefined && child.index !== null)
            var released = hasIndex ? (Number(child.index) < 0) : true
            if (!released) continue
            if (child.opacity > 0) child.opacity = 0
        }
    }

    // ==================== Content 内容 ====================
    property Timer releaseTimer: Timer {
        interval: Enums.duration.exit + Enums.duration.fast
        onTriggered: guard.hideReleasedRows()
    }

    property Connections countWatcher: Connections {
        target: guard.view

        function onCountChanged() {
            if (!guard.active) return
            // 🔴 立即扫一次：此时已不再归属视图的行必须马上隐藏，
            //    否则它会在整个退场过渡期间（150ms）停留原处与新行重叠。
            guard.hideReleasedRows()
            // 延时复查保留：兜底「退场过渡被后续变更取消」那种行 ——
            // 它在 count 变化的瞬间还归属视图，只有过渡结束后才变成孤儿。
            guard.releaseTimer.restart()
        }
    }
}
