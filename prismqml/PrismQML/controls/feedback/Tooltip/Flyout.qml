// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."

// Flyout - Popup layer component (based on TipPopup) 弹出层组件
// Simple popup without arrow, supports multiple animation types 无箭头的简单弹出提示，支持多种动画类型

TipPopup {
    id: control
    tipType: Enums.tip.type_flyout
    
    // Flyout specific properties Flyout特有属性
    // animationType is defined in TipPopup 已在TipPopup中定义
    // Supports Enums.flyout: animation_pull_up / animation_drop_down / animation_slide_left / animation_slide_right / animation_fade_in / animation_none 支持 Enums.flyout 上述动画类型

}
