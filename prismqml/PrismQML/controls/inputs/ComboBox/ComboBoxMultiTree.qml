// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../.."
import ".."
import "_internal"
import "_internal/ComboBoxTreeNodes.js" as TreeNodes
import "_internal/ComboBoxTreeRows.js" as TreeRows
import QtQuick  // After library import: unprefixed native types stay unshadowed 置于库import后:去前缀后保原生类型不被库覆盖

// ComboBoxMultiTree - Tree multi-select dropdown with search 带搜索的树形多选下拉框
// Extends ComboBoxCore for consistent styling 继承ComboBoxCore保持样式一致
ComboBoxCore {
    id: control

    // ==================== Public Props 公开属性 ====================
    property var selectedPaths: []  // Selected node paths 已选节点路径 [["root", "child"], ...]
    property string delimiter: ", "
    property int maxDisplay: 3  // Max items to display 最多显示数量
    property bool searchEnabled: true
    property string searchPlaceholder: {
        Translator._v
        return Translator.tr("placeholder_keyword")
    }

    // ==================== Internal Props 内部属性 ====================
    property var _expandedNodes: ({})
    property string _searchText: ""
    property real _targetX: 0
    property real _smoothContentX: 0
    //: 弹层高度（按行数算 + 生长动画 + 原生窗口跟随）由共用件持有，与单树同一口径。
    property var _sizer: multiTreeSizer
    //: 只有展开/折叠给行增删走过渡动画；搜索收窄与换模型整体重建，逐键不闪。
    property bool _animateRowChange: false
    //: 弹层里搜索框的引用（由 popupContent 实例化时回写），用于「打开即聚焦搜索框」
    //: 与「点分类展开后把焦点还给它」——弹层内容是独立 Component，作用域够不到它的 id。
    property var _searchBox: null
    property alias _flatListModel: multiTreeContent.flatListModel
    property alias tokenFlickable: multiTreeContent.tokenFlickable

    // ==================== Readonly State 只读状态 ====================
    readonly property var _safeSelectedPaths: {
        var values = selectedPaths
        if (!values || typeof values.length !== "number") return []
        var result = []
        for (var i = 0; i < values.length; i++) {
            if (Array.isArray(values[i])) result.push(values[i])
        }
        return result
    }
    // Filter out parent nodes, only show leaf nodes in token 过滤父节点，token只显示叶子节点
    readonly property var _leafSelectedPaths: {
        var leaves = []
        for (var i = 0; i < _safeSelectedPaths.length; i++) {
            if (Array.isArray(_safeSelectedPaths[i]) && !_nodeHasChildren(_safeSelectedPaths[i])) {
                leaves.push(_safeSelectedPaths[i])
            }
        }
        return leaves
    }

    readonly property string displayText: {
        if (_leafSelectedPaths.length === 0) return ""
        var texts = []
        for (var i = 0; i < _leafSelectedPaths.length && i < maxDisplay; i++) {
            texts.push(_leafSelectedPaths[i][_leafSelectedPaths[i].length - 1])
        }
        var result = texts.join(delimiter)
        if (_leafSelectedPaths.length > maxDisplay) result += " +" + (_leafSelectedPaths.length - maxDisplay)
        return result
    }

    // ==================== Signals 信号 ====================
    signal selectionChanged(var paths)

    // ==================== Internal Methods 内部方法 ====================
    function _initTree() {
        if (_safeModel.length > 0) {
            _expandAllNodes()
            _rebuildFlatModel()
        }
    }

    // Traversal is owned by TreeNodes 遍历由 TreeNodes 持有
    function _expandAllNodes() {
        _expandedNodes = TreeNodes.expandAll(_safeModel)
    }

    function _rebuildFlatModel() {
        var rows = []
        var searchText = _searchText.toLowerCase()
        TreeNodes.flatten(
            _safeModel,
            { expandedNodes: _expandedNodes, searchText: searchText },
            function (row) {
                // Selection state is this control's own concern 选中状态是本控件自有语义
                var selectionState = control._getSelectionState(row.node, row.path)
                rows.push({
                    text: row.text,
                    depth: row.depth,
                    nodeId: row.nodeId,
                    // ListModel 只存基本类型；path 序列化后由本控件反解
                    path: JSON.stringify(row.path),
                    hasChildren: row.hasChildren,
                    expanded: row.expanded,
                    selected: selectionState === 2,
                    isPartialSelected: selectionState === 1
                })
            })
        var animate = _animateRowChange
        _animateRowChange = false
        // Row insert/remove is the smallest structural edit so expand/collapse
        // transitions have something to animate. 行增删只做最小结构变更（展开/折叠是单段插入/删除），过渡动画才有对象可动。
        TreeRows.syncRows(_flatListModel, rows, "nodeId", animate)
        // Rows that keep their identity (notably the parent just expanded or
        // collapsed) are never rewritten by insert/remove, so their fields stay
        // stale: the children appear while the chevron still points at the old
        // state. Sync the display fields like the single-tree combo does.
        // 保留下来的行（尤其刚展开/收起的父行）不会随插入/删除更新字段：
        // 子行已经出现、父行箭头却还停在旧状态。按单树同一口径补同步展示字段。
        TreeRows.syncRowFields(_flatListModel, rows, "nodeId", ["expanded", "text"])
        _updatePopupContentHeight()
    }

    /// 弹层高度：按行数算目标高度并让原生窗口跟随（与单树共用 `TreePopupSizer`）。
    function _updatePopupContentHeight() {
        multiTreeSizer.itemCount = _flatListModel.count
        multiTreeSizer.searchEnabled = searchEnabled
        multiTreeSizer.update()
    }

    // Get selection state for a node 获取节点的选中状态
    // Returns: 0=none, 1=partial, 2=all 返回：0=未选中，1=部分选中，2=全选
    function _getSelectionState(node, path) {
        if (!node.children || node.children.length === 0) {
            // Leaf node 叶子节点
            return _isSelected(path) ? 2 : 0
        }
        if (_safeSelectedPaths.length === 0) return 0
        // Parent node: check all descendants 父节点：检查所有后代
        var leafPaths = _getLeafPaths(node, path)
        var selectedCount = 0
        for (var i = 0; i < leafPaths.length; i++) {
            if (_isSelected(leafPaths[i])) selectedCount++
        }
        if (selectedCount === 0) return 0
        if (selectedCount === leafPaths.length) return 2
        return 1
    }

    function _toggleExpand(nodeId) {
        _animateRowChange = true
        _expandedNodes = TreeNodes.toggleExpanded(_expandedNodes, nodeId)
    }

    function _pathToString(path) {
        return path.join("→")
    }

    function _isSelected(path) {
        var pathStr = _pathToString(path)
        for (var i = 0; i < _safeSelectedPaths.length; i++) {
            if (_pathToString(_safeSelectedPaths[i]) === pathStr) return true
        }
        return false
    }

    // Find node by path 根据路径查找节点
    function _findNodeByPath(path) {
        if (!path || path.length === 0 || _safeModel.length === 0) return null
        var nodes = _safeModel
        var node = null
        for (var i = 0; i < path.length; i++) {
            var found = false
            for (var j = 0; j < nodes.length; j++) {
                var n = nodes[j]
                if (!n) continue
                var text = typeof n === "string" ? n : (n.text || "")
                if (text === path[i]) {
                    node = n
                    nodes = n.children || []
                    found = true
                    break
                }
            }
            if (!found) return null
        }
        return node
    }

    // Get all leaf paths under a node 获取节点下所有叶子节点路径
    function _getLeafPaths(node, currentPath) {
        var leaves = []
        if (!node) return leaves
        var children = node.children
        if (!children || children.length === 0) {
            // This is a leaf node 这是叶子节点
            leaves.push(currentPath.slice())
        } else {
            // Recurse into children 递归子节点
            for (var i = 0; i < children.length; i++) {
                var child = children[i]
                if (!child) continue
                var childText = typeof child === "string" ? child : (child.text || "")
                var childPath = currentPath.concat([childText])
                var childLeaves = _getLeafPaths(child, childPath)
                for (var j = 0; j < childLeaves.length; j++) {
                    leaves.push(childLeaves[j])
                }
            }
        }
        return leaves
    }

    // Check if node has children 检查节点是否有子节点
    function _nodeHasChildren(path) {
        var node = _findNodeByPath(path)
        return node && node.children && node.children.length > 0
    }

    function _toggleSelection(path) {
        var node = _findNodeByPath(path)
        var hasChildren = node && node.children && node.children.length > 0

        if (hasChildren) {
            // Parent node: toggle all leaf descendants 父节点：切换所有叶子后代
            var leafPaths = _getLeafPaths(node, path)
            var allSelected = true
            for (var i = 0; i < leafPaths.length; i++) {
                if (!_isSelected(leafPaths[i])) {
                    allSelected = false
                    break
                }
            }

            var newPaths = _safeSelectedPaths.slice()
            if (allSelected) {
                // Deselect all leaves 取消选中所有叶子
                for (var i = 0; i < leafPaths.length; i++) {
                    var leafStr = _pathToString(leafPaths[i])
                    newPaths = newPaths.filter(function(p) { return _pathToString(p) !== leafStr })
                }
            } else {
                // Select all leaves 选中所有叶子
                for (var i = 0; i < leafPaths.length; i++) {
                    if (!_isSelected(leafPaths[i])) {
                        newPaths.push(leafPaths[i].slice())
                    }
                }
            }
            selectedPaths = newPaths
        } else {
            // Leaf node: toggle single 叶子节点：切换单个
            var pathStr = _pathToString(path)
            var newPaths = []
            var found = false
            for (var i = 0; i < _safeSelectedPaths.length; i++) {
                if (_pathToString(_safeSelectedPaths[i]) === pathStr) {
                    found = true
                } else {
                    newPaths.push(_safeSelectedPaths[i])
                }
            }
            if (!found) newPaths.push(path.slice())
            selectedPaths = newPaths
        }

        selectionChanged(selectedPaths)
        _updateSelectionStates()  // Only update selection states, not rebuild 只更新选中状态，不重建
    }

    // Update selection states in ListModel without rebuilding 更新ListModel中的选中状态而不重建
    function _updateSelectionStates() {
        for (var i = 0; i < _flatListModel.count; i++) {
            var item = _flatListModel.get(i)
            var path = JSON.parse(item.path)
            var node = _findNodeByPath(path)
            var selectionState = _getSelectionState(node, path)
            _flatListModel.setProperty(i, "selected", selectionState === 2)
            _flatListModel.setProperty(i, "isPartialSelected", selectionState === 1)
        }
    }

    // ==================== Public Methods 公开方法 ====================
    function smoothScrollTo(x) {
        _targetX = Math.max(0, Math.min(x, tokenFlickable.contentWidth - tokenFlickable.width))
        _smoothContentX = _targetX
    }

    function openPopup() {
        _rebuildFlatModel()
        _popup.popupWidth = Math.max(control.width, Enums.comboBoxMetrics.treePopupMinWidth)
        _popup.openAtControl(control)
        isOpen = true
        _searchText = ""
        _focusPopupSearch()
    }

    /// 弹层自己抢焦点、搜索框就在弹层里：打开即聚焦它，用户可以直接打字收窄。
    /// `_searchBox` 由弹层内容的 `Component.onCompleted` 回写，而弹层窗口是懒创建的，
    /// 所以这一刻可能还是 null —— 下一拍再试（弹层关了或已就绪就停）。
    function _focusPopupSearch() {
        if (!searchEnabled || !isOpen) return
        if (_searchBox) {
            _searchBox.focusInput()
            return
        }
        Qt.callLater(_focusPopupSearch)
    }

    // Base property overrides 基类属性覆盖
    showFocusedBorder: false  // No focus line for multi-tree 多选树不显示聚焦下划线
    useDefaultContent: false
    // Only intercept wheel when content overflows 仅当内容溢出时拦截滚轮
    acceptWheel: tokenFlickable.contentWidth > tokenFlickable.width

    // ==================== Size 尺寸 ====================
    implicitWidth: 280

    // Popup content and token visuals live in the dedicated internal owner. 弹层内容与标签视觉由专用内部子组件承载
    popupContent: multiTreeContent.popupContent

    Behavior on _smoothContentX { NumberAnimation { duration: Enums.duration.medium; easing.type: Easing.OutCubic } }

    // Keep the flattened model synchronized with source and filters.
    // 保持扁平模型与源数据及筛选条件同步。
    Component.onCompleted: _initTree()
    onModelChanged: _initTree()
    on_ExpandedNodesChanged: _rebuildFlatModel()
    on_SearchTextChanged: _rebuildFlatModel()
    on_SmoothContentXChanged: tokenFlickable.contentX = _smoothContentX

    // Use base class wheel signal 使用基类滚轮信号
    onWheelScrolled: (delta) => smoothScrollTo(_targetX - delta * 0.8)
    onIsOpenChanged: {
        if (!isOpen) multiTreeSizer.heightAnimation.stop()
    }

    // ==================== Content 内容 ====================
    // Popup height owner (shared with the single tree) 弹层高度所有者（与单树共用）
    TreePopupSizer {
        id: multiTreeSizer

        host: control
    }

    ComboBoxMultiTreeContent {
        id: multiTreeContent
        comboControl: control
    }
}
