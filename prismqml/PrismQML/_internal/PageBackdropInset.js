// PageBackdropInset - Leading backdrop inset declared by the current page 当前页声明的左侧背板让位宽度
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

// Page property name. A page declares it to ask the content frame to step
// aside and let the window backdrop show behind its leading area.
// 页面属性名。页面声明它，请求内容框让出左侧区域，露出窗口背板。
var PROPERTY = "prismqmlLeadingBackdropInset"

function sanitize(value) {
    return typeof value === "number" && isFinite(value) && value > 0 ? value : 0
}

// Read the inset from the page widget itself, or from its first direct child
// that declares it: Python page containers and source-mode Loaders hold the
// real page one level down. Call from a binding so every read is tracked.
// 先读页面项本身，再读首个声明了该属性的直接子项：Python 页面容器与 source
// 模式 Loader 的真实页面都在下一层。须在绑定中调用，以追踪每次读取。
function declaredInset(widget) {
    if (!widget) return 0
    var own = widget[PROPERTY]
    if (own !== undefined) return sanitize(own)
    var children = widget.children
    if (!children) return 0
    for (var index = 0; index < children.length; index++) {
        var value = children[index][PROPERTY]
        if (value !== undefined) return sanitize(value)
    }
    return 0
}
