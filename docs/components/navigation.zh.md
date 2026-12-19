# 导航

## NavigationBar / NavigationView

主窗口的侧边导航，由 [窗口](../guide/windows.md) 的 `WindowType` 决定紧凑/展开形态。`window.addPage()` 添加导航项。

### 页内独立使用

两者都是普通 `Item`，可以脱离窗口外壳直接放进页面（画廊 "Vertical navigation" 区就是这么展示的）。独立使用时有两件事必须知道：

**① 选中项是单向绑定，必须由宿主回灌。** 面板被点击时只发 `itemClicked(index)`，自己不修改 `currentIndex` —— 这是为了避免破坏"窗口 → 导航"的单向绑定：

```qml
NavigationView {
    model: [
        { key: "home", text: "Home", icon: ... },
        { key: "docs", text: "Documents", icon: ... }
    ]
    onItemClicked: (index) => currentIndex = index   // 页面里这段接线就是那个"宿主外壳"
}
```

`ToggleNavigationBar` 与 `NavigationView` 一样是**受控型**：点击只发 `itemClicked(index)`，不自写 `currentIndex`，页内独立使用时必须接线回写。见下文 [选中索引的绑定约定](#selection-index-binding-contract)：

```qml
ToggleNavigationBar {
    model: navigationItems
    onItemClicked: (index) => currentIndex = index
}
```

分组头的点击只切换展开、绝不切页，因此不需要额外处理。

**② `titleBarHeight` 默认等于窗口标题栏高度。** 页内没有标题栏，不归零就会白白留出顶部空白（实测 48px，条目整体被压低）：

```qml
NavigationView {
    titleBarHeight: 0        // 页内无标题栏
    showReturnButton: false  // 页内也不需要返回按钮
}
```

### 面板显示模式

`paneDisplayMode` 让面板自己决定形态，不必再手工设 `isExpanded`：

| 模式 | 行为 |
|---|---|
| `Enums.navigation.pane_unspecified`（默认） | 不接管 `isExpanded`，行为与历史完全一致 |
| `pane_auto` | 面板宽度 ≥ `Enums.controlSize.navPanelExpandWidth` 时展开，否则紧凑 |
| `pane_left` | 始终展开侧边栏 |
| `pane_left_compact` | 始终紧凑图标栏 |
| `pane_left_minimal` | 折叠到只剩菜单按钮；`openPane()` / `togglePane()` 打开后就地展开为图标栏，点菜单按钮即开合 |

```qml
Fluent.NavigationView {
    paneDisplayMode: Enums.navigation.pane_auto
    // pane_left_minimal 时用 isPaneOpen / openPane() / closePane() / togglePane() 控制
}
```

设置任一模式后 `isExpanded` 由模式接管（"展开与否"正是模式要决定的事）；只有 `pane_unspecified` 例外，仍归调用方。

面板自带的菜单按钮在同一个实例上就能开合，不需要按模式克隆控件：

| 模式 | 菜单按钮的行为 |
|---|---|
| `pane_left` | `toggle()`：展开侧边栏 ↔ 折叠成图标栏 |
| `pane_left_compact` | `toggle()`：折叠态下点击即展开 |
| `pane_left_minimal` | `togglePane()`：开关浮层面板（`isPaneOpen`） |

`pane_auto` 只看面板**自身宽度**，所以做响应式时把宽度交给布局即可；图库里用一根滑杆演示了切换点。

顶栏（Top）形态不在 `paneDisplayMode` 范围内：那是窗口外壳的职责，`WindowsBar` 当前用 `NavigationBar` 承载。

### 返回按钮

`NavigationView` 顶部的返回箭头只发 `returnButtonClicked()`，返回到哪里由宿主决定；`returnButtonEnabled` 为 `false` 时箭头置灰、不响应悬停与点击。

`WindowType.SPLIT` 窗口已接好：它记录已访问页面（导航项、底部项与 `navigateTo` 引起的切页都算，连续重复同一页只记一次），点返回回到上一页，返回本身不记录；没有上一页时按钮置灰。只有在页面列表末尾追加时历史才保留；导航项的其他任何变化（插入、删除、重排、把页面换成分组头，或在已有底部页面时新增顶部页面）都会清空历史，因此返回永远不会落到已不存在的页面上。

`NavigationView` 本身不记录历史，也没有返回上一页的方法。页内独立使用时，历史栈必须由宿主自己维护：

```qml
Item {
    id: host
    property var visited: [0]   // 宿主维护的已访问页面栈，末项是当前页

    NavigationView {
        id: nav
        model: navigationItems
        titleBarHeight: 0
        returnButtonEnabled: host.visited.length > 1
        onItemClicked: (index) => {
            if (index !== nav.currentIndex) host.visited = host.visited.concat([index])
            nav.currentIndex = index                   // 受控型：宿主回写
        }
        onReturnButtonClicked: {
            host.visited = host.visited.slice(0, -1)
            nav.currentIndex = host.visited[host.visited.length - 1]
        }
    }
}
```

### 分组与就地展开

`NavigationView` 与 `ToggleNavigationBar` 支持把导航项收进可折叠的分组里，展开时子项**就地插入**在父项下方并缩进一级。

**分组头不占页面槽位。** 这是引擎自动处理的：页面索引只分配给携带页面的行，分组头被完全跳过。因此插入表头不会让任何既有页面重新编号，也不需要手工补空占位页。

```qml
Fluent.NavigationView {
    model: [
        { "text": "内容管理", "isGroup": true },                 // 分组头：不占页面
        { "text": "文章", "parent": "内容管理", "icon": ... },    // 页面 0
        { "text": "评论", "parent": "内容管理", "icon": ... },    // 页面 1
        { "text": "设置" }                                        // 页面 2
    ]
}
```

Python 侧用 `addGroup` + `addPage(parent=...)`：

```python
window.addGroup("内容管理", "Folder")
window.addPage(ArticlePage, "Document", "文章", parent="内容管理")
window.addPage(CommentPage, "Comment", "评论", parent="内容管理")
window.addPage(SettingsPage, "Settings", "设置")
```

C++ 侧完全对称：

```cpp
w.addGroup("内容管理", "Folder");
w.addPage("pages/Article.qml", "Document", "文章", NavPosition::Top,
          true, true, "内容管理");
```

约定与边界：

| 行为 | 说明 |
|---|---|
| 分组头 | `isGroup: true`；不持有页面槽位，点击只切换展开 |
| 分组文本唯一 | 子项按 `parent` 文本匹配首个同名行，所以分组头文本在整个模型里必须唯一，翻译后的文本同样不能重复。与分组头同名的页面行会成为自己的父项：它按自引用处理为顶层行，并与分组头共享子项，子项在两处重复出现 |
| 带子项的页面行 | 非分组行只要有子项，点击就只切换展开，不选中、也不发 `itemClicked`；它仍占一个页面槽位 |
| 页面索引 | 只统计非分组行，与 `page_N` 容器严格一一对应 |
| 折叠 | 子项不占显示槽位，父项行显示展开箭头 |
| 展开 | 子项插在父项之后，缩进一级；再点父项行收起 |
| 层级上限 | `NavigationTree.MAX_DEPTH = 3`，超出部分不渲染（仍留在模型里） |
| 孤儿项 | `parent` 指向不存在的项时按顶层行显示，不会凭空消失 |
| 自引用 / 成环 | 自动截断，不会无限递归 |
| 隐藏父项 | 子项仍归属该父项，折叠时随父项一起收起 |
| 紧凑模式 | 图标栏不缩进；`NavigationViewItem` 的箭头在紧凑模式下隐藏 |
| 指示条 | 落在承载当前页的行上；当前页在折叠分组里时落在其最近的已显示祖先（分组头）上，与 WinUI 一致 |
| 开合动画 | 与 `ComboBoxTree` 同节奏：被挤动的行滑到新位置，新出现的行就地透明出现、短暂停顿后淡入；箭头同步转动。开合把选中交给另一行时（展开或收起选中页所在分组），指示条按同一节奏滑过去。滚动渐隐的边缘与内容高度随行一起缓动，跨过溢出阈值或滚动中收起时不会出现一帧跳变。末尾分组下方没有可滑动的行，其子项不再停顿，而由缓动的底边擦入擦出 |
| `groupAnimationEnabled` | 公开属性，默认 `true`；设为 `false` 时开合直接跳变，行不滑动、新行不淡入 |
| `defaultGroupsExpanded` | 公开属性，默认 `true`：分组初始展开；设为 `false` 时默认收起。逐组 `toggleGroup(modelIndex)` 仍可切换，显式切换结果独立于默认值保存；窗口外壳通过同名属性转发，可在窗口初始化时覆写 |
| 底部导航项 | 不支持分组：QML / Python 的 `addGroup(..., "bottom")` 与 C++ 的 `NavPosition::Bottom` 都会输出警告并被拒绝，不添加任何行（Python 返回 -1） |
| `NavigationBar` / `BottomTabBar` | 不支持分组：分组头被过滤掉，页面项按页面顺序平铺 |

展开状态保存在组件的内部属性 `_expandedGroups`（以分组文本为键）；未显式切换过的分组跟随 `defaultGroupsExpanded`（默认展开），可用 `toggleGroup(modelIndex)` 以程序方式开合。

> **为什么要这样设计**：页面栈的 `count` 直接等于 `pageSources.length`，而 `pageSources[index]` 就是页面索引。如果分组头在模型里占了位置却不占页面，页面就会被错位取到相邻页面。让分组头`占模型位、不占页面槽位`，并在两侧各做一次索引换算，是唯一不破坏既有页面路由的做法。

## SegmentedControl / Pivot 分段控件与透视导航

两者共用 `items` 模型（`{ key, text, icon }` 或纯字符串）与 `currentIndex`，默认横向排列：

```qml
Fluent.SegmentedControl {
    items: ["常规", "外观", "高级"]
    onItemClicked: (index, byUser) => currentIndex = index
}
Fluent.Pivot {
    items: [{ key: "docs", text: "文档" }, { key: "img", text: "图片" }]
    onItemClicked: (index, byUser) => currentIndex = index
}
```

`orientation: Qt.Vertical` 改为纵向堆叠，指示器从底部细条变成贴左边缘的竖条：

```qml
Fluent.SegmentedControl {
    orientation: Qt.Vertical
    items: ["General", "Appearance", "Advanced"]
    onItemClicked: (index, byUser) => currentIndex = index
}
```

纵向时单元按内容定宽（不会拉伸铺满），控件宽度取最宽单元。需要"整行铺满"的纵向导航请用 `NavigationView` 或 `ToggleNavigationBar`。

## SelectorBar 选择条

无边框的选择条：条带直接铺在页面上，只有选中项带滑动胶囊。适合在一小组视图
（2~5 个）之间切换，视觉重量比 `SegmentedControl` 更轻，比 `TabBar` 更扁平。

```qml
Fluent.SelectorBar {
    items: [
        { key: "overview", text: "总览" },
        { key: "activity", text: "活动", icon: "History" },
        { key: "about", text: "关于" }
    ]
    onItemClicked: (index, byUser) => {
        currentIndex = index
        view.push(pages[index])
    }
}
```

| 成员 | 说明 |
|------|------|
| `items: var` | `{ key, text, icon }` 或纯字符串 |
| `currentIndex: int` | 选中索引；越界时胶囊隐藏而不抛错 |
| `orientation` | `Qt.Horizontal`（默认）/ `Qt.Vertical`，纵向按内容定宽堆叠 |
| `itemFontSize / iconSize` | 单元文字与图标尺寸 |
| `pillAnimationEnabled` | 是否动画滑动胶囊；时长与曲线同标签页切换（`Enums.duration.slow` + `OutCubic`）。首次就位不带动画，之后每次选中都滑动 |
| `scrollDuration` | 程序化平移时长，默认 `Enums.duration.scroll`（与 TabBar / 滚动区一致） |
| `scrollable / maxScrollOffset / scrollOffset` | 只读：横向溢出与当前滚动位置 |
| `itemClicked(index, byUser)` | 用户点击请求，**不改** `currentIndex`；编程式选中不发出 |
| `currentItemChanged(key)` | 选中键变化（任何来源，含编程式与回写） |
| `setCurrentIndex(idx) / setCurrentItem(key)` | 编程式选中；越界或未知键被忽略 |
| `addItem(key, text, icon) / getCurrentKey()` | 追加项 / 取当前键 |
| `revealCurrent()` | 把选中项滚入可视区（选中变化时自动调用，按最小滚动量并优先对齐单元格边界） |

横向条带在宽度不足时可横向滚动：选中项会自动滚入可视区（最小滚动量，并优先让前缘落在
单元格边界上，因此不会留下半截标签），滚轮与拖拽平移条带。程序化位移（滚轮、自动滚入）
复用仓库的平滑滚动引擎，是平滑滑行而非瞬跳；`scrollDuration` 可调。滚轮归属与 `TabBar`
一致 —— 溢出时条带自己消费滚轮；未溢出的条带不参与竞争，滚轮原样交给页面滚动区。
纵向条带不滚动，按内容定高。

## TabBar / TabWidget 标签页

```qml
import PrismQML as Fluent

Fluent.TabWidget {
    // 标签 + 内容
}
```

横向（默认）支持拖拽排序、滚动、关闭、添加按钮。`TabBar` 只渲染标签，页面内容由调用方或 `TabWidget` 承载。

`orientation: Qt.Vertical` 把标签列放到起始边（左），页面内容占据其余区域：

```qml
Fluent.TabWidget {
    orientation: Qt.Vertical
    width: 360
    height: 220
    tabs: [ { title: "标签1", content: page1 }, { title: "标签2", content: page2 } ]
}
```

纵向形态的行为：标签行占满列宽、**行高取行高**（`tabWidth` 若设置则作为行高）、标题过长省略、关闭按钮贴右、拖拽沿纵轴重排、添加按钮落在列尾、溢出沿 Y 轴滚动。列宽默认取 `Enums.controlSize.tabBarVerticalWidth`，可用公开属性 `stripWidth` 覆盖（横向的对应属性是 `tabBarHeight`，`TabWidget` 也代理了 `stripWidth`）。

### TabBar 受控、TabWidget 自管

`TabBar` 是**受控型**：点击与拖拽松手都只发信号，选中由宿主回写。拖拽后宿主需要先重排 `tabs`，再把 `currentIndex` 设为落点 `to`：

```qml
Fluent.TabBar {
    tabs: ["Alpha", "Bravo", "Charlie"]
    movable: true
    onTabClicked: (index) => currentIndex = index
    onTabsReordered: (from, to) => {
        var next = tabs.slice()
        next.splice(to, 0, next.splice(from, 1)[0])
        tabs = next
        currentIndex = to
    }
}
```

受控只针对点击与拖拽。`removeTab(index)` 与 `clear()` 会自己改 `currentIndex`：删除后若 `currentIndex` 超出标签数，`removeTab` 把它夹到最后一个标签；`clear()` 总是把它设为 0。这是命令式赋值，会断开宿主写在 `currentIndex` 上的内联绑定。在 `onTabClosed` 里调用 `removeTab` 时，随后要同步外部状态并重建绑定：

```qml
Fluent.TabBar {
    currentIndex: appState.tab
    closable: true
    onTabClicked: (index) => appState.tab = index
    onTabClosed: (index) => {
        removeTab(index)
        appState.tab = currentIndex                    // 采纳控件调整后的索引
        currentIndex = Qt.binding(() => appState.tab)  // 重建内联绑定
    }
}
```

改用 `Binding` 元素驱动 `currentIndex` 时，只需保留同步外部状态那一行。

`TabWidget` 是**自管型**：它的内容区直接读自己的 `currentIndex`，所以点击与拖拽后由它自己选中，宿主不用写回写处理。它只管选中：拖拽松手后仍要由宿主在 `onTabsReordered` 里自己重排 `tabs`，`TabWidget` 随后把选中移到落点 `to`。代价是它的 `currentIndex` 不能写内联绑定，一次点击就会把绑定断开；需要跟随外部状态时用 `Binding` 元素（见下文「选中索引的绑定约定」写法 D）。需要完全受控请直接用 `TabBar`。

## CommandPalette 命令面板

Ctrl+K 风格的命令面板：模态浮层 + 搜索框 + 排名结果列表。过滤、模糊匹配、分组标题、命中高亮与 ↑↓ 导航复用库内搜索栈（`SearchResultList`），本组件只负责开合、遮罩、焦点与命令派发。

```qml
Fluent.CommandPalette {
    id: palette
    shortcut: "Ctrl+K"                        // 可选全局快捷键, 留空则关闭
    placeholderText: "输入命令..."
    hintText: "↑↓ 导航  Enter 执行  Esc 关闭"   // 留空则隐藏底部提示
    items: [
        { key: "open-file", title: "打开文件", subtitle: "Ctrl+O",
          section: "文件", icon: Enums.iconPath + "FolderOpen.svg" },
        { key: "toggle-theme", title: "切换主题", keywords: ["dark", "light"] }
    ]
    onCommandTriggered: (key, item) => runCommand(key)
}
```

- **打开**：`open()` / `toggle()`，或 `shortcut` 指定的快捷键；每次打开都会清空查询并把键盘焦点收进搜索框。
- **关闭**：`Esc`、点击遮罩、`close()`。执行命令时先关闭再发 `onCommandTriggered(key, item)`，宿主拿到的状态已经收敛。
- **数据**：`items` 每项支持 `key / title / subtitle / icon / section / keywords / enabled`；`section` 非空且 `sectionHeaders` 为真时按分组显示。
- **文案**：`placeholderText` / `emptyText` / `hintText` 由调用方注入本地化文本，组件内不硬编码。
- **键路由**：面板打开期间 ↑ / ↓ / Enter / Esc 走窗口级快捷键——焦点在搜索框上，其内部文本输入会先吞掉方向键，事件冒泡不到面板。

## Breadcrumb 面包屑

层级路径导航。属于**自管型**：点击某一级会经 `setCurrentItem()` 自己写 `currentIndex` 并截掉其后的层级，`currentIndex` 不能写内联绑定。

## PipsPager 分页指示器

```qml
Fluent.HorizontalPipsPager { count: 5; currentIndex: 0 }
Fluent.VerticalPipsPager { count: 4 }
```

支持翻页按钮、可见数量限制。`PipsPager`、`HorizontalPipsPager`、`VerticalPipsPager` 都属于**自管型**：点击分页点或翻页按钮会自己写 `currentIndex`（`HorizontalPipsPager` / `VerticalPipsPager` 的滚轮也会），`currentIndex` 不能写内联绑定。

## 选中索引的绑定约定 { #selection-index-binding-contract }

导航类控件分成两类，区别在于**点击时谁负责改 `currentIndex`**。

### 两类控件

| 类别 | 控件 | 点击行为 |
|------|------|----------|
| **受控型** | `NavigationBar`、`NavigationView`、`ToggleNavigationBar`、`BottomTabBar`、`SegmentedControl`、`SelectorBar`、`Pivot`、`TabBar`、`FilterBar` | 点击（`TabBar` 还包括拖拽松手）只发请求信号，**不自写**索引。宿主必须回写 |
| **自管型** | `TabWidget`、`PipsPager`（含 `HorizontalPipsPager` / `VerticalPipsPager`）、`Breadcrumb` | 点击后自己写 `currentIndex`，宿主不用回写 |

受控型控件的点击与拖拽路径**不会**对 `currentIndex` 做命令式赋值，所以调用方写 `currentIndex: 外部状态` 是安全的，绑定不会被点击打断。这一保证只覆盖用户交互：宿主自己调用的公开方法照常命令式赋值，同样会断开内联绑定。例如 `setCurrentIndex()` / `setCurrentItem()`，以及 `TabBar` 的 `removeTab()` / `clear()`（见上文「TabBar 受控、TabWidget 自管」）。有外部状态时，改外部状态，不要调用这些方法。

自管型控件的点击会命令式写 `currentIndex`，内联绑定会在第一次点击时断开。要跟随外部状态，用 `Binding` 元素（写法 D，`Breadcrumb` 除外），或者不绑定 `currentIndex`，只在点击/变化信号里把新值写进外部状态。

`FilterBar` 有两套请求信号：单选监听 `itemClicked(index)`，多选监听 `selectionRequested(indices)`（携带切换后的新数组）。`indexChanged` / `selectionChanged` 是**状态变化通知**，不再由点击直接触发。`indexChanged` 只在 `currentIndex` 取到不同值时发出；`selectionChanged` 在每次给 `selectedIndices` 赋新数组时都会发出，即使内容与原来相同（载荷是归一化后的数组副本）。

### 正确写法

**A. 独立使用、没有外部状态**——在请求信号里回写自己：

```qml
Fluent.SegmentedControl {
    items: [{ key: "a", text: "甲" }, { key: "b", text: "乙" }]
    onItemClicked: (index, byUser) => currentIndex = index
}
```

**B. 有外部状态**——内联绑定 + 在请求信号里改外部状态：

```qml
Fluent.SelectorBar {
    currentIndex: appState.view
    onItemClicked: (index, byUser) => appState.view = index
}
```

**C. FilterBar 多选**——宿主写回 `selectedIndices`：

```qml
Fluent.FilterBar {
    exclusive: false
    selectedIndices: appState.filters
    onSelectionRequested: (indices) => appState.filters = indices
}
```

**D. 自管型控件跟随外部状态**——用 `Binding` 元素，并在变化信号里同步外部状态：

```qml
Fluent.TabWidget {
    id: tabs
    tabs: [{ title: "标签1", content: page1 }, { title: "标签2", content: page2 }]
    onCurrentIndexChanged: appState.tab = currentIndex
}
Binding { target: tabs; property: "currentIndex"; value: appState.tab }
```

`Binding` 元素在控件自写 `currentIndex` 后依然生效，外部状态再变化时会重新写入。`PipsPager` 同理。`Breadcrumb` 例外：直接写它的 `currentIndex` 不会截掉后面的层级，因此不要绑定该属性；在 `currentItemChanged(key)` 里把新值写进外部状态，需要跳转时调用 `setCurrentItem()` / `setCurrentIndex()`。

对受控型控件，内联绑定现在是安全的，**不再需要 `Binding` 元素**。已有的 `Binding` 写法仍然正确，不必改。

### 历史说明

0.8.1.0 及之前，这 6 个控件（`ToggleNavigationBar`、`SegmentedControl`、`SelectorBar`、`Pivot`、`TabBar`、`FilterBar`）点击时自己写索引，导致调用方的内联绑定被打断——典型症状是 `WindowType.FILLED` 窗口导航残留的"白色幽灵行"。从 0.9.0.0 起统一改为受控型。

### 从 0.8.1.0 迁移

| 控件 | 原来靠控件自己切换的，现在要加什么 |
|------|-------------------------------------|
| `SegmentedControl` / `SelectorBar` / `Pivot` | `onItemClicked: (index, byUser) => currentIndex = index` |
| `TabBar` | `onTabClicked: (index) => currentIndex = index`；拖拽另加 `onTabsReordered` 里重排后 `currentIndex = to` |
| `ToggleNavigationBar` | `onItemClicked: (index) => currentIndex = index` |
| `FilterBar` 单选 | `onItemClicked: (index) => currentIndex = index`；`indexChanged` 不再随点击发出 |
| `FilterBar` 多选 | `onSelectionRequested: (indices) => selectedIndices = indices`；`selectionChanged` 不再随点击发出 |
| `TabWidget` | 不用改（自管型；内联绑定在点击后断开的问题在 0.8.1.0 就已存在） |
| `PipsPager` / `Breadcrumb` | 不用改（自管型，行为未变） |

除点击语义外，还有一处通知时机变化：

| 控件 | 0.8.1.0 | 现在 |
|------|---------|------|
| `SegmentedControl` / `SelectorBar` / `Pivot` 的 `currentItemChanged(key)` | 只在 `setCurrentIndex()`（及调用它的 `setCurrentItem()`、旧版点击）里发出 | 由 `onCurrentIndexChanged` 发出：`currentIndex` 的任何变化都会触发（前提是对应项的委托已创建），包括宿主回写与外部绑定的变化 |

如果原来把 `currentItemChanged` 当作"用户切换"来处理，绑定值变化现在也会触发它。只关心用户操作时，改为监听 `itemClicked(index, byUser)`。

已有的 `Binding` 元素写法可以保留：它在两种语义下都正确，只是不再必要。

## 皮肤适配

新粗野下：导航选中项为**橙实心块 + 黑边 + 白图标文字**（替代 Fluent 的淡色高亮 + 滑动指示条）；TabWidget 选中标签白底粗黑边 + 硬阴影；分页点选中橙、未选黑。
