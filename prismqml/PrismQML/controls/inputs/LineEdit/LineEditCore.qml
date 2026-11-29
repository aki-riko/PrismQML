// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."
import ".."
import "_internal" as LineEditInternal

// LineEdit - Unified single-line input component 统一单行输入组件
// Control via inputType 通过inputType控制类型
// Modular architecture: uses internal modules 模块化架构
InputCore {
    id: control

    // ==================== Public Props 公开属性 ====================
    // 注意：text 使用双向同步而非绑定，防止外部 .text = "" 赋值打破绑定
    property int inputType: Enums.input.type_normal
    property string text: ""
    property string placeholderText: ""
    property bool readOnly: false
    property int maximumLength: 32767
    property bool clearButtonEnabled: true
    // Optional input filtering 可选输入过滤
    // 例如: validator: IntValidator { bottom: 0; top: 99999 } / DoubleValidator / RegularExpressionValidator
    property var validator: null
    // Example: 例如: inputMethodHints: Qt.ImhDigitsOnly (软键盘 + IME 提示)
    property int inputMethodHints: Qt.ImhNone
    property bool showPassword: false
    property bool collapsible: false
    property int collapsedWidth: Enums.controlSize.inputHeight  // Match height for square 正方形
    property int expandedWidth: Enums.controlSize.inputDefaultWidth
    property string label: ""
    property var tags: []
    property string separator: " "
    property int maxTags: -1
    property var suggestions: []
    property bool allowCustomTags: true   // Allow custom (non-suggested) tags 允许自定义标签
    property var extraSeparators: []      // Extra separator chars for split/paste 额外分隔符
    property var validateTag: null        // Optional function(text)->bool 校验回调
    property var tagColors: ({})          // Optional {tagText: color} outline map 按标签描边
    property bool showSearchButton: true  // Tag-mode: magnifier button 仅标签模式: 展开全部建议的按钮
    property string tagIcon: ""           // Tag-mode: default tag icon 仅标签模式: 标签默认图标
    property var textInput: loader.item ? loader.item.textInput : null

    // ==================== Internal Props 内部属性 ====================
    property bool _syncing: false  // Prevent a sync loop 防止同步循环

    // ==================== Readonly State 只读状态 ====================
    // 透传 TextInput 状态 (Loader 异步加载时 textInput 可能为 null, 故用 1 级三元)
    readonly property int cursorPosition: textInput ? textInput.cursorPosition : 0
    readonly property int selectionStart: textInput ? textInput.selectionStart : 0
    readonly property int selectionEnd: textInput ? textInput.selectionEnd : 0
    readonly property string selectedText: textInput ? textInput.selectedText : ""
    // Whether current text passes the validator 当前 text 是否通过 validator 验证 (无 validator 时永远 true)
    readonly property bool acceptableInput: textInput ? textInput.acceptableInput : true
    readonly property bool _isSearch: inputType === Enums.input.type_search
    readonly property bool expanded: !collapsible || (loader.item ? loader.item.expanded : true)

    // ==================== Signals 信号 ====================
    signal textEdited(string text)
    signal accepted()
    signal editingFinished()
    signal searched(string text)
    signal cleared()
    signal textModified(string newText)
    signal tagAdded(string tag)
    signal tagRemoved(int index, string tag)
    signal tagsModified(var newTags)
    signal selectionChanged()  // Selection changed 选择变化

    // ==================== Public Methods 公开方法 ====================
    // Set text 设置文本 (现在也可直接用 .text = value)
    function setText(t) { text = t }
    function getText() { return text }

    function isEnabled() { return enabled }

    // Has input focus 输入框是否有焦点
    function inputHasFocus() { return textInput ? textInput.activeFocus : false }

    // Set alignment 设置对齐方式
    function setAlignment(align) { if (textInput) textInput.horizontalAlignment = align }

    // ==================== Tag Methods 标签方法 ====================
    function addTag(tagText, icon) { return tagForwarder.addTag(tagText, icon) }
    function clearTags() { return tagForwarder.clearTags() }
    function showAllSuggestions() { return tagForwarder.showAllSuggestions() }

    // ==================== Size 尺寸 ====================
    focusTarget: textInput
    editActionTarget: inputType === Enums.input.type_tag && loader.item
        ? loader.item.editActionTarget : textInput
    focused: loader.item ? loader.item.focused : false
    hovered: loader.item ? loader.item.hovered : false
    _folderDropTarget: control
    _folderDropWritable: !readOnly && inputType === Enums.input.type_normal

    // Override InputCore content size 按 inputType 计算内容尺寸
    contentWidth: {
        switch (inputType) {
            case Enums.input.type_label: return Enums.controlSize.lineEditLabelWidth
            case Enums.input.type_tag: return Enums.controlSize.lineEditTagWidth
            default:
                if (_isSearch && collapsible) return expanded ? expandedWidth : collapsedWidth
                return Enums.controlSize.inputDefaultWidth
        }
    }
    contentHeight: {
        switch (inputType) {
            case Enums.input.type_label: return Enums.controlSize.inputHeightLabel
            case Enums.input.type_tag: return Math.max(Enums.controlSize.inputHeightCompact, loader.item ? loader.item.contentHeight : Enums.controlSize.inputHeightCompact)
            default: return Enums.controlSize.inputHeight
        }
    }

    onTextChanged: {
        if (!_syncing && loader.item && loader.item.text !== text) {
            _syncing = true
            loader.item.text = text
            _syncing = false
        }
    }

    onActiveFocusChanged: {
        if (activeFocus && textInput && !textInput.activeFocus) {
            textInput.forceActiveFocus()
        }
    }

    // Animate the content width that drives both visible and implicit width 动画化内容宽度
    Behavior on contentWidth {
        enabled: _isSearch && collapsible
        NumberAnimation { duration: Enums.duration.medium; easing.type: Easing.OutCubic }
    }

    // ==================== Content 内容 ====================
    LineEditInternal.LineEditVariants {
        id: lineEditVariants
        lineEditControl: control
    }

    // Tag-only API forwarding, kept out of the entry 标签专属 API 转发, 不占入口篇幅
    LineEditInternal.LineEditTagForwarder {
        id: tagForwarder
        host: control
    }

    // Dynamic loader 动态加载器
    Loader {
        id: loader
        // Keep embedded controls above InputCore's focus interaction layer 高于基类焦点交互层
        z: Enums.zIndex.inputControls
        anchors.fill: parent
        sourceComponent: {
            switch (control.inputType) {
                case Enums.input.type_normal:
                case Enums.input.type_password:
                case Enums.input.type_search:
                    return lineEditVariants.normalComponent
                case Enums.input.type_label:
                    return lineEditVariants.labelComponent
                case Enums.input.type_tag:
                    return lineEditVariants.tagComponent
                default:
                    return lineEditVariants.normalComponent
            }
        }
        // Loader 加载完成时同步初始文本
        onLoaded: {
            if (item && control.text && item.text !== control.text) {
                item.text = control.text
            }
        }
    }

    // Inner component syncs out to the public text property 内部组件 → 外部 text 同步
    Connections {
        function onTextChanged() {
            if (!control._syncing && loader.item && control.text !== loader.item.text) {
                control._syncing = true
                control.text = loader.item.text
                control._syncing = false
            }
        }

        target: loader.item
    }
}
