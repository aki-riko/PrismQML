// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."
import "../icons"
import "../data"
import "../feedback/Tooltip"
import "_internal" as MenuInternal
import "_internal/ActionLogic.js" as ActionLogic

// Action - Menu action item 菜单动作项
// Supports text position: side (default) or bottom 支持文本位置：侧边（默认）或底部
Rectangle {
    id: control
    
    // ==================== Public Props 公开属性 ====================
    property string text: ""
    property string icon: ""
    property string shortcut: ""          // Keyboard accelerator, e.g. "Ctrl+O" 键盘加速器
    property string radioGroup: ""        // Non-empty enables single-choice semantics 非空即启用单选语义
    property bool exclusive: true         // Clear the other checked rows of the group 清除组内其它已选项
    // Dynamic CanExecute: null always allows, a bool is fixed, a function is re-evaluated.
    // 动态 CanExecute: null 始终允许, bool 为固定值, function 每次求值。
    property var canExecute: null
    property bool checkable: false
    property bool checked: false
    property int textPosition: Enums.position.side  // side or bottom 侧边或底部
    property string actionId: ""         // Unique ID for targeting 唯一标识符
    property string toolTip: ""          // Hover tooltip 悬停提示
    property bool hasSubmenu: false       // Show submenu arrow 显示子菜单箭头
    // The level this row opens, mirroring QAction::menu(). Owned by the menu that created
    // it; kept here so a data-built row can carry its own submenu.
    // 本行打开的层级, 对应 QAction::menu()。由创建它的菜单持有; 置于此处使数据构建的行能
    // 携带自己的子菜单。
    property var _level: null
    // Source data for a data-built level, kept so the level can be rebuilt every time it
    // opens. A level is destroyed when another branch takes over, and QML references do
    // not clear themselves, so reusing the destroyed instance would open an empty panel.
    // 数据构建层级的源数据, 用于每次打开时重建该层级。分支被接管时层级会被销毁, 而 QML 引用
    // 不会自行清空, 因此复用已销毁的实例会开出一个空面板。
    property var _submenuData: null

    // ==================== Readonly State 只读状态 ====================
    readonly property bool hovered: actionInteraction.hoverArea.containsMouse
    // Touch has no hover preview: on touch the hover treatment follows the press
    // 触摸没有 hover 预览: 触摸端 hover 视觉只在按压时生效, 避免松手后残留
    readonly property bool _touchActive: Touch.feedback(hovered, actionInteraction.hoverArea.pressed)
    // A radio group makes the row selectable without the checkable flag 单选组使该行无需 checkable 即可选中
    readonly property bool radioMode: radioGroup !== ""
    readonly property bool canExecuteNow: ActionLogic.canExecute(control)

    // ==================== Internal Props 内部属性 ====================
    readonly property bool _isBottomText: textPosition === Enums.position.bottom
    readonly property int _itemRadius: Enums.radius.small
    readonly property color _itemHoverColor: Enums.stateColor.menuItemHover
    readonly property color _itemPressedColor: Enums.stateColor.menuItemPressed
    readonly property color _itemTextColor: control.enabled ? Enums.textColor.primary : Enums.textColor.disabled
    readonly property color _shortcutTextColor: Enums.stateColor.textMedium
    property var _accelerator: null
    property var _acceleratorComponent: null

    // ==================== Signals 信号 ====================
    signal pressed()
    signal triggered()
    signal submenuRequested()  // Submenu open request 子菜单打开请求

    // ==================== Public Methods 公开方法 ====================
    // Activate exactly like a pointer click or the keyboard accelerator 与指针点击或键盘加速器一致地激活
    function activate() { return ActionLogic.activate(control) }

    // ==================== Internal Methods 内部方法 ====================
    // The accelerator is created on demand: a shortcut-less row keeps no idle object.
    // 加速器按需创建: 没有快捷键的行不常驻多余对象。
    function _syncAccelerator() {
        if (shortcut === "") { _destroyAccelerator(); return }
        if (!_acceleratorComponent)
            _acceleratorComponent = Qt.createComponent(Qt.resolvedUrl("_internal/ActionAccelerator.qml"))
        if (!_acceleratorComponent
                || _acceleratorComponent.status !== Component.Ready) return
        if (!_accelerator)
            _accelerator = _acceleratorComponent.createObject(
                control, { "actionControl": control })
    }

    function _destroyAccelerator() {
        if (_accelerator) { _accelerator.destroy(); _accelerator = null }
    }

    // Stabilize the nearest popup before the press/release hit test begins.
    // 在按下/释放命中测试开始前稳定最近的弹层。
    function _stabilizePopupAncestor() {
        var ancestor = control.parent
        while (ancestor) {
            var popupHost = ancestor._interactionHost
            if (popupHost && popupHost._isPopupWindowCore === true
                    && typeof popupHost.stabilizeInteraction === "function") {
                popupHost.stabilizeInteraction()
                return
            }
            ancestor = ancestor.parent
        }
    }
    
    // ==================== Size 尺寸 ====================
    width: parent ? parent.width : implicitWidth
    implicitWidth: _isBottomText 
        ? Math.max(Enums.controlSize.menuMinWidth, bottomContent.implicitWidth + Enums.spacing.xl * 2)
        : Math.max(Enums.controlSize.menuMinWidth, sideContent.implicitWidth + Enums.controlSize.navBarHeight)
    implicitHeight: _isBottomText 
        ? (Enums.iconSize.xxl + Enums.typography.bodySmall + Enums.spacing.m * 3)
        : Enums.controlSize.emptyStateButtonHeight
    height: implicitHeight
    radius: control._itemRadius
    
    // Background 背景
    // 使用 menuItem* token (与 MenuDelegate/ComboBox 一致), controlBgHover 在白底菜单
    // 上视觉过弱 (#fafafa vs 白底, 仅 2% 差) 几乎看不到 hover 反馈。
    color: {
        if (!enabled) return Enums.transparent
        if (actionInteraction.hoverArea.pressed) return _itemPressedColor
        if ((checkable || radioMode) && checked) return _itemPressedColor
        if (_touchActive) return _itemHoverColor
        return Enums.transparent
    }
    onShortcutChanged: _syncAccelerator()
    
    // ==================== Content 内容 ====================
    // Side layout (default) 默认侧边布局
    Row {
        id: sideContent
        anchors.left: parent.left
        anchors.leftMargin: Enums.spacing.l
        anchors.verticalCenter: parent.verticalCenter
        spacing: Enums.spacing.l
        visible: !control._isBottomText
        
        // Selection indicator: a radio glyph inside a group, otherwise a check mark
        // 选中指示器: 组内使用单选图标, 其余使用勾选图标; 可勾选行的槽位常驻, 切换不重排文本
        Icon {
            iconSize: Enums.iconSize.xs
            color: Enums.accentColor
            width: Enums.spacing.xl
            anchors.verticalCenter: parent.verticalCenter
            visible: control.checkable || control.radioMode
            opacity: control.checked ? 1 : 0
            icon: control.radioMode ? Enums.icon.radio_button : Enums.icon.checkmark
        }
        
        // Icon 图标
        Icon {
            iconSize: Enums.iconSize.m
            anchors.verticalCenter: parent.verticalCenter
            visible: control.icon !== ""
            icon: control.icon
        }
        
        // Text 文字
        Label {
            type: Enums.label.type_caption
            text: control.text
            color: control._itemTextColor
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    
    // Bottom layout 底部布局
    Column {
        id: bottomContent
        anchors.centerIn: parent
        spacing: Enums.spacing.xs
        visible: control._isBottomText
        
        // Icon 图标
        Icon {
            iconSize: Enums.iconSize.xxl
            anchors.horizontalCenter: parent.horizontalCenter
            visible: control.icon !== ""
            icon: control.icon
        }
        
        // Text 文字
        Label {
            type: Enums.label.type_caption
            text: control.text
            color: control._itemTextColor
            anchors.horizontalCenter: parent.horizontalCenter
        }
    }
    
    // Shortcut 快捷键
    Label {
        anchors.right: parent.right
        anchors.rightMargin: Enums.spacing.l
        anchors.verticalCenter: parent.verticalCenter
        type: Enums.label.type_caption
        text: control.shortcut
        font.pixelSize: Enums.typography.captionCompact
        color: control._shortcutTextColor
        visible: control.shortcut !== "" && !control._isBottomText && !control.hasSubmenu
    }
    
    // Submenu arrow 子菜单箭头
    Icon {
        anchors.right: parent.right
        anchors.rightMargin: Enums.spacing.l
        anchors.verticalCenter: parent.verticalCenter
        iconSize: Enums.iconSize.xs
        icon: Enums.icon.chevron_right
        color: control.enabled ? Enums.textColor.secondary : Enums.textColor.disabled
        visible: control.hasSubmenu && !control._isBottomText
    }
    
    MenuInternal.ActionInteraction {
        id: actionInteraction
        actionControl: control
    }
}
