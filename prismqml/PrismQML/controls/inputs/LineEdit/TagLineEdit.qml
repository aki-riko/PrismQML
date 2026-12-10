// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."
import ".."
import "../../icons"
import "../../buttons"
import "../../data"
import "./_internal"
import "../_internal" as InputsInternal

// TagLineEdit - Tag input field (extends InputCore) 标签输入框
// Input becomes tags 输入内容变成标签
InputCore {
    id: control

    // ==================== Public Props 公开属性 ====================
    property var tags: []
    property string separator: " "  // Separator 分隔符
    property string placeholderText: ""
    property int maxTags: -1  // Max tags, -1=unlimited 最大标签数
    property bool showSearchButton: true  // Search button visible 搜索按钮可见
    property string tagIcon: ""  // Default tag icon 默认标签图标
    property var suggestions: []  // Autocomplete suggestions 自动完成建议
    property bool allowCustomTags: true  // Allow custom tags 允许自定义标签
    property var extraSeparators: []  // Extra separator chars, e.g. [",",";"] 额外分隔符,粘贴/输入时一并拆分
    property var validateTag: null  // Optional function(text)->bool, reject when returns false 可选校验回调,返回false拒绝
    property var tagColors: ({})  // Optional {tagText: colorString} per-tag outline 可选按标签描边颜色映射
    property alias textInput: inputField
    // Single-line mode: tags never wrap; overflow scrolls horizontally 单行模式: 标签不换行, 溢出横向滚动
    // When false (default) tags wrap onto multiple rows and the control grows taller
    // false(默认)时标签换行、控件变高; true 时固定单行、超出部分横向滚动
    property bool singleLine: false
    // Commit the draft text as a tag when the input loses focus 失去输入框焦点时把草稿提交为标签
    // Off by default: existing callers keep discarding the draft on blur
    // 默认关闭，既有调用方保持失焦丢弃草稿的现状
    property bool commitOnFocusLoss: false
    // Horizontal scroll step per wheel notch in single-line mode 单行模式滚轮步进
    property real scrollStep: 60

    // ==================== Internal Props 内部属性 ====================
    property bool _forceShowAll: false  // Force show all items 强制显示全部
    // Smoothed horizontal scroll position (single-line mode) 单行模式的平滑滚动位置
    property real _smoothContentX: 0

    // ==================== Readonly State 只读状态 ====================
    // Whether the tag row currently overflows in single-line mode 单行模式下是否溢出
    readonly property bool _canScroll: singleLine && tagsFlickable.contentWidth > tagsFlickable.width + 0.5
    readonly property var _safeTags:
        tags === null || tags === undefined ? []
        : (typeof tags.length === "number" ? tags : [])
    readonly property var _safeSuggestions:
        suggestions === null || suggestions === undefined ? []
        : (typeof suggestions.length === "number" ? suggestions : [])
    readonly property var _safeExtraSeparators:
        extraSeparators === null || extraSeparators === undefined ? []
        : (typeof extraSeparators.length === "number" ? extraSeparators : [])
    readonly property bool _allTagsSelected: keyboardController.allTagsSelected
    readonly property int _suggestionIndex: keyboardController.suggestionIndex
    // Filtered suggestions 过滤后的建议列表
    readonly property var _filteredItems: {
        var inputText = _forceShowAll ? "" : inputField.text.trim()
        if (!_forceShowAll && !inputText) return []
        var query = inputText.toLowerCase()
        var result = []
        for (var i = 0; i < _safeSuggestions.length; i++) {
            var item = _safeSuggestions[i]
            var text = typeof item === 'string' ? item : (item ? (item.text || '') : '')
            var matches = _forceShowAll || text.toLowerCase().indexOf(query) >= 0
            if (matches && _safeTags.indexOf(text) < 0) {
                result.push(item)
                if (result.length === 8) break
            }
        }
        return result  // Max 8 items 最多8个
    }
    readonly property bool _showSuggestions: !keyboardController.suggestionsDismissed
        && _filteredItems.length > 0 && inputField.activeFocus
    readonly property string _countText: maxTags > 0 ? _safeTags.length + "/" + maxTags : ""

    // ==================== Signals 信号 ====================
    signal tagAdded(string tag)
    signal tagRemoved(int index, string tag)
    signal tagsModified(var newTags)
    signal searched(string text)  // Search signal 搜索信号

    // ==================== Public Methods 公开方法 ====================
    function addTag(text, icon) {
        return keyboardController.addTag(text, true)
    }

    function clearTags() {
        return keyboardController.clearTags()
    }

    function clear() { return keyboardController.clear() }
    function selectAll() { return keyboardController.selectAll() }
    function undo() { return keyboardController.undo() }
    function redo() { return keyboardController.redo() }
    function copy() { return keyboardController.copy() }
    function cut() { return keyboardController.cut() }
    function paste() { return keyboardController.paste() }

    // Expand every suggestion even when the input is empty 输入为空时也展开全部候选
    // Callers (and LineEditCore.showAllSuggestions) use this for "focus opens the full list"
    // Returns true when there is something to show; false otherwise.
    // 返回 true 表示确实有候选可展示。底层 controller 方法本身没有返回值，
    // 直接 return 它会得到 undefined，调用方无法判断是否生效。
    function showAllSuggestions() {
        keyboardController.showAllSuggestions()
        return _filteredItems.length > 0
    }

    // Scroll the tag row to an absolute content x (single-line mode)
    // 把标签行滚动到指定的内容坐标（单行模式）
    // Clamped to [0, maxScrollX]; the position is animated by the Behavior below
    function scrollTo(contentX) {
        if (!singleLine) return 0
        var maxX = Math.max(0, tagsFlickable.contentWidth - tagsFlickable.width)
        _smoothContentX = Math.max(0, Math.min(maxX, contentX))
        return _smoothContentX
    }

    // Scroll by a delta (positive = right) 按增量滚动（正数向右）
    function scrollBy(delta) {
        return scrollTo(_smoothContentX + delta)
    }

    // Keep the newly added tag visible 把最新标签滚入可见区域
    // Called after tags change so the user sees what they just added
    function scrollToEnd() {
        return scrollTo(tagsFlickable.contentWidth - tagsFlickable.width)
    }

    function scrollToStart() {
        return scrollTo(0)
    }

    // ==================== Internal Methods 内部方法 ====================
    // Remove one tag and publish the same signals as the close button 删除单个标签并发送与关闭按钮相同的信号
    function _removeTagAt(index) {
        return keyboardController.removeTagAt(index)
    }

    // Remove the last tag for keyboard backspace 键盘退格删除最后一个标签
    function _removeLastTag() {
        return _removeTagAt(_safeTags.length - 1)
    }

    function _isTagSelected(index) {
        return keyboardController.isTagSelected(index)
    }

    // All separator chars (primary + extras) 全部分隔符集合
    function _allSeparators() {
        var list = (separator && separator.length) ? [separator] : []
        if (_safeExtraSeparators.length) {
            for (var i = 0; i < _safeExtraSeparators.length; i++) {
                var s = _safeExtraSeparators[i]
                if (s && list.indexOf(s) < 0) list.push(s)
            }
        }
        return list
    }

    // Whether text matches one of the suggestions 文本是否命中建议项 (兼容字符串/对象形态)
    function _isSuggested(text) {
        for (var i = 0; i < _safeSuggestions.length; i++) {
            var item = _safeSuggestions[i]
            var label = typeof item === 'string' ? item : (item ? (item.text || '') : '')
            if (label === text) return true
        }
        return false
    }

    // Unified gate shared by addTag() and key/paste paths 统一校验闸门
    // 去重 / maxTags / allowCustomTags / validateTag 集中一处, 避免逻辑散落
    function _canAcceptTagInList(text, currentTags) {
        if (!text) return false
        if (maxTags > 0 && currentTags.length >= maxTags) return false
        if (currentTags.indexOf(text) >= 0) return false  // Block duplicate 拒绝重复
        if (!allowCustomTags && !_isSuggested(text)) return false  // Only suggested 仅允许建议项
        if (validateTag && !validateTag(text)) return false  // User validation 用户校验
        return true
    }

    function _canAcceptTag(text) {
        return _canAcceptTagInList(text, _safeTags)
    }

    // Split raw text by all separators and add each accepted segment 按分隔符拆分并批量添加
    // 用于粘贴 "a,b,c" 场景; 返回是否消费了输入 (含分隔符即消费)
    function _splitRaw(raw) {
        var seps = _allSeparators()
        if (!seps.length) return null
        var hasSep = false
        for (var s = 0; s < seps.length; s++) {
            if (raw.indexOf(seps[s]) >= 0) { hasSep = true; break }
        }
        if (!hasSep) return null
        // Build a regex-safe split on any separator 用任一分隔符拆分
        var parts = [raw]
        for (var k = 0; k < seps.length; k++) {
            var next = []
            for (var p = 0; p < parts.length; p++) {
                next = next.concat(parts[p].split(seps[k]))
            }
            parts = next
        }
        return parts
    }

    function _addSplit(raw) {
        var parts = _splitRaw(raw)
        if (parts === null) return false
        keyboardController.addTags(parts, true)
        return true
    }

    // Bind InputCore interaction state 绑定 InputCore 交互状态
    focused: inputField.activeFocus
    hovered: hoverHandler.hovered
    onTagsChanged: {
        if (!keyboardController.internalTagsChange) keyboardController.resetForExternalTags()
    }

    // ==================== Size 尺寸 ====================
    implicitWidth: 300
    // 单行模式固定一行高度；多行模式随标签行数增高（tagsFlow.height 由内容算出）
    implicitHeight: singleLine
        ? Math.max(Enums.controlSize.inputHeight, Enums.spacing.xxxl + Enums.spacing.l)
        : Math.max(Enums.controlSize.inputHeight, tagsFlow.height + Enums.spacing.l)
    radius: Enums.surfaceRadius(Enums.radius.small)

    // ==================== Content 内容 ====================
    TagKeyboardController {
        id: keyboardController

        control: control
        editor: inputField
    }

    // Single-line mode: clip + horizontal smooth scroll. Multi-row mode keeps the
    // untouched flow layout (no Flickable) so existing callers see no change.
    // 单行模式：裁剪 + 横向平滑滚动。多行模式保持原有 Flow 布局（不套 Flickable），
    // 因此既有调用方行为完全不变。
    Flickable {
        id: tagsFlickable
        // Keep tag close buttons above this nested InputCore interaction layer.
        // 让标签关闭按钮高于当前嵌套 InputCore 的交互层。
        z: Enums.zIndex.inputControls
        anchors.left: parent.left
        anchors.right: rightArea.left
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: control.paddingLeft
        anchors.rightMargin: control.paddingRight
        height: Enums.spacing.xxxl
        visible: control.singleLine
        clip: true
        contentWidth: tagsFlowInline.width
        contentHeight: height
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.HorizontalFlick
        // Wheel only: dragging inside a text field would fight with text selection
        // 只响应滚轮：在输入框里拖拽会与文本选择冲突
        interactive: false
        contentX: control._smoothContentX

        // Smooth animated scrolling 平滑滚动动画
        Behavior on contentX {
            NumberAnimation {
                duration: Enums.duration.medium
                easing.type: Easing.OutQuart
            }
        }

        // Wheel/trackpad horizontal scroll 滚轮与触控板横向滚动
        // Deltas route through WheelEventUtils so system "natural scrolling" and the
        // repo-wide wheel-delta contract share one normalization
        // 滚轮增量统一经 WheelEventUtils 归一化，不得在此直接读 angleDelta
        WheelHandler {
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: (event) => {
                // Prefer horizontal delta (trackpad), fall back to vertical notch
                // 优先用横向增量（触控板），否则用垂直滚轮刻度
                var horizontal = WheelEventUtils.horizontalDelta(event)
                var vertical = WheelEventUtils.verticalDelta(event)
                var delta = Math.abs(horizontal) > Math.abs(vertical)
                    ? -horizontal
                    : -vertical
                if (delta === 0) return
                control.scrollBy(delta / 120 * control.scrollStep)
                event.accepted = true
            }
        }

        // Single-line tag row: LeftToRight flow never wraps, so width == content width
        // 单行标签行：LeftToRight 不换行，因此 width 即内容总宽
        Flow {
            id: tagsFlowInline
            height: Enums.spacing.xxxl
            spacing: Enums.spacing.xs
            flow: Flow.LeftToRight
            layoutDirection: Qt.LeftToRight

            // Only build delegates while this row is the live tag row
            // 只有单行模式生效时才实例化委托，否则会与多行树重复创建标签
            Repeater {
                model: control.singleLine ? control._safeTags : []

                delegate: Tag {
                    tagControl: control
                    tagColor: control.tagColors ? (control.tagColors[modelData] || "") : ""
                }
            }
        }
    }

    Flow {
        id: tagsFlow
        // Hidden in single-line mode: tagsFlickable renders the same content inline
        // 单行模式下隐藏：由 tagsFlickable 渲染同一批标签
        visible: !control.singleLine
        // Keep tag close buttons above this nested InputCore interaction layer.
        // 让标签关闭按钮高于当前嵌套 InputCore 的交互层。
        z: Enums.zIndex.inputControls
        anchors.left: parent.left
        anchors.right: rightArea.left
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: control.paddingLeft
        anchors.rightMargin: control.paddingRight
        anchors.topMargin: control.paddingTop
        anchors.bottomMargin: control.paddingBottom
        spacing: Enums.spacing.xs

        // Existing tags 已有标签
        // Yield the model in single-line mode: the inline row owns the delegates
        // 单行模式下让出 model，由单行那一行持有委托，避免标签重复
        Repeater {
            id: tagsRepeater
            model: control.singleLine ? [] : control._safeTags

            delegate: Tag {
                tagControl: control  // Use different name to avoid shadowing 使用不同名称避免遮蔽
                tagColor: control.tagColors ? (control.tagColors[modelData] || "") : ""  // Per-tag outline 按标签描边
            }
        }
    }

    // Input field 输入框
    // Declared exactly once and re-parented into the live flow, so the item tree
    // never holds two TextInputs. The textInput alias stays stable across modes.
    // 只声明一次并按当前模式重挂载父级：视觉树里始终只有一个输入框，alias 也保持稳定。
    TextInput {
        id: inputField
        parent: control.singleLine ? tagsFlowInline : tagsFlow
        // Fill the row before the first tag, then grow from a caret-sized slot with the text.
        // 首个标签生成前占满整行；生成后从光标宽度起随输入文本增长。
        width: control.singleLine
            ? Math.max(Enums.spacing.xl, contentWidth + Enums.spacing.m)
            : (control._safeTags.length === 0
                ? tagsFlow.width
                : Math.min(
                    tagsFlow.width,
                    Math.max(Enums.spacing.xl, contentWidth + Enums.spacing.m)
                ))
        height: Enums.spacing.xxxl
        font.family: Enums.fontFamily
        font.pixelSize: control.fontSize
        color: Enums.textColor.primary
        selectionColor: control.selectionColor
        selectedTextColor: control.selectedTextColor
        enabled: control.enabled
        clip: true
        verticalAlignment: Text.AlignVCenter

        onActiveFocusChanged: {
            if (activeFocus) return
            // Commit the draft before resetting focus-derived state
            // 先提交草稿，再重置焦点派生状态
            if (control.commitOnFocusLoss) keyboardController.commitPendingInput()
            keyboardController.resetAfterFocusLoss()
        }

        onTextEdited: {
            control._forceShowAll = false  // Reset when typing 输入时重置
            keyboardController.resetAfterTextEdit()
            // Paste/typed separators → split into multiple tags 粘贴或输入分隔符时拆分成多个标签
            // (single-char separator keystroke also routes here; trailing empty segment is dropped)
            if (control._addSplit(text)) text = ""
        }

        Keys.onPressed: (event) => {
            if (keyboardController.handleKey(event)) event.accepted = true
        }

        InputsInternal.InputPlaceholderLabel {
            anchors.fill: parent
            text: control.placeholderText
            visible: !parent.text && !parent.activeFocus && control._safeTags.length === 0
        }
    }

    // Right area with count and search button 右侧计数与搜索按钮区域
    Row {
        id: rightArea
        // Keep the search button above this nested InputCore interaction layer.
        // 让搜索按钮高于当前嵌套 InputCore 的交互层。
        z: Enums.zIndex.inputControls
        anchors.right: parent.right
        anchors.rightMargin: Enums.spacing.m
        anchors.verticalCenter: parent.verticalCenter
        spacing: Enums.spacing.s
        
        // Count display 计数显示
        Label {
            type: Enums.label.type_caption
            text: control._countText
            color: Enums.stateColor.scrollThumbHover
            visible: control._countText !== ""
            anchors.verticalCenter: parent.verticalCenter
        }
        
        // Search button 搜索按钮
        SearchButton {
            visible: control.showSearchButton
            anchors.verticalCenter: parent.verticalCenter
            onClicked: {
                // Show all completion items 显示所有补全项
                keyboardController.showAllSuggestions()
                inputField.forceActiveFocus()
                control.searched(inputField.text)
            }
        }
    }

    // Autocomplete dropdown 自动完成下拉列表
    TagSuggestionPopup {
        control: control
        filteredItems: control._filteredItems
        showSuggestions: control._showSuggestions
        currentIndex: keyboardController.suggestionIndex
    }

    // Hover and tap detection 悬浮与点击检测
    HoverHandler {
        id: hoverHandler
    }
    
    TapHandler {
        onTapped: inputField.forceActiveFocus()
    }
}
