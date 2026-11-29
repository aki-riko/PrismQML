// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// LineEditTagForwarder - Tag-mode API forwarding 标签模式 API 转发
//
// Owns the tag-only surface of the LineEdit facade so LineEditCore stays a thin entry.
// Every call resolves the real control through the host's ``editActionTarget``: in tag
// mode the Loader's item is an outer wrapper Item (see LineEditVariants.tagComponent),
// and only ``editActionTarget`` points at the TagLineEdit that implements these methods.
// 集中承载 LineEdit 门面的 tag 专属接口，让 LineEditCore 保持轻量入口。所有调用都经宿主的
// ``editActionTarget`` 解析真实控件：tag 模式下 Loader 的 item 是外层包壳 Item（见
// LineEditVariants.tagComponent），只有 ``editActionTarget`` 指向实现了这些方法的 TagLineEdit。
//
// Target selection is a capability check, exactly like InputCore._dispatchEditAction:
// these three methods exist only on the tag implementation, so a missing method means
// "not tag mode" and the call degrades to false instead of throwing. Do not reintroduce
// an ``Enums.input.type_tag`` gate here — this file imports only QtQuick, so ``Enums``
// is undefined in this context and such a gate silently disables every forward.
// 目标判定采用能力检测，与 InputCore._dispatchEditAction 完全一致：这三个方法只存在于 tag
// 实现上，方法缺失即代表"非 tag 模式"，调用降级为 false 而不抛错。不要在这里重新引入
// ``Enums.input.type_tag`` 判定——本文件只 import QtQuick，该上下文中 ``Enums`` 未定义，
// 那样的判定会让所有转发静默失效。
//
// The standard edit commands (clear / selectAll / undo / redo / copy / cut / paste) are
// intentionally NOT forwarded here. InputCore already dispatches them to
// ``editActionTarget``, which covers both modes; re-declaring them on the entry shadowed
// the base implementation and silently broke them in normal mode.
// 标准编辑命令（clear / selectAll / undo / redo / copy / cut / paste）刻意不在此转发。
// InputCore 已经把它们分发到 ``editActionTarget``，两种模式都覆盖；在入口重复声明会遮蔽基类
// 实现，并让普通模式静默失效。
QtObject {
    id: forwarder

    // ==================== Required Props 必需属性 ====================
    required property var host

    // ==================== Internal Props 内部属性 ====================
    // Resolved editing target of the host 宿主解析后的编辑目标
    readonly property var target: host.editActionTarget

    // Return the target method only when it really exists. 仅当目标方法真实存在时返回它。
    function _method(name) {
        var current = forwarder.target
        if (!current) return null
        var candidate = current[name]
        return typeof candidate === "function" ? candidate : null
    }

    // ==================== Public Methods 公开方法 ====================
    // Add a tag by text 按文本添加标签
    function addTag(tagText, icon) {
        var method = forwarder._method("addTag")
        return method ? method.call(forwarder.target, tagText, icon) : false
    }

    // Remove every tag 清空全部标签
    function clearTags() {
        var method = forwarder._method("clearTags")
        return method ? method.call(forwarder.target) : false
    }

    // Expand all suggestions without typing 不输入也展开全部候选
    // Business code calls this on focus to show every option immediately.
    // 业务侧在获得焦点时调用即可弹出全部候选。
    function showAllSuggestions() {
        var method = forwarder._method("showAllSuggestions")
        return method ? method.call(forwarder.target) : false
    }
}
