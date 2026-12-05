// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."

// FilterBar - Unified filter component 统一过滤器组件
// Usage 用法:
//   FilterBar { items: ["All", "Apps", "Documents"]; exclusive: true }  // 互斥
//   FilterBar { items: ["All", "Apps", "Documents"]; exclusive: false } // 多选
FilterBarCore {
    id: control

    // All props inherited from FilterBarCore 所有属性继承自基类
    // - items: []
    // - currentIndex: 0 (exclusive mode)
    // - exclusive: true
    // - selectedIndices: [0] (multi-select mode)
    // - enabled: true
    
    // Signals inherited 信号继承
    // - itemClicked(int index)            Request: an item was clicked, currentIndex untouched 请求: 用户点击某项, 不改 currentIndex
    // - selectionRequested(var indices)   Request: multi-select click with the toggled array 请求: 多选点击, 携带切换后的新数组
    // - indexChanged(int index)           Notification: currentIndex changed, any source 变化通知: 单选索引变了(任何来源)
    // - selectionChanged(var indices)     Notification: a new array was assigned to selectedIndices, any source 变化通知: selectedIndices 被赋了新数组(任何来源)
}
