# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""LeftNavigationWindow source contracts. 左侧常驻展开导航窗口源码合同。

The WinUI NavigationView ``PaneDisplayMode="Left"`` shell owns its page-stack
scaffolding directly; the old filled-window files are gone. Type 2 is this
shell and no SplitWindow name remains.
该 WinUI NavigationView Left 外壳直接拥有页面栈脚手架; 旧的填充窗口文件已删除。
类型 2 就是该外壳, 不再保留 SplitWindow 名称。
"""

from qml_architecture_shared import _source

ROOT = _source("prismqml/PrismQML/PrismEnums/WindowType.qml").parents[3]


def test_window_type_enum_exposes_left_navigation():
    source = _source("prismqml/PrismQML/PrismEnums/WindowType.qml").read_text(
        encoding="utf-8"
    )
    assert "readonly property int type_left_navigation: 2" in source
    assert '"LeftNavigationWindow"' in source
    assert "左侧常驻展开导航（WinUI Left）" in source
    # The wrong "Split" name must not come back. 错误名称 SplitWindow 不得回流。
    assert "SplitWindow" not in source
    assert "type_filled_split" not in source


def test_old_filled_window_files_are_gone():
    internal = ROOT / "prismqml" / "PrismQML" / "_internal"
    assert not (internal / "WindowsFilled.qml").exists()
    assert not (internal / "WindowsFilledStartupTimer.qml").exists()


def test_left_navigation_window_owns_the_left_navigation_shell():
    source = _source(
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml"
    ).read_text(encoding="utf-8")
    # Own page-stack scaffolding: one owner, no inherited filled shell.
    # 自带页面栈脚手架: 单一所有者, 不再继承旧的填充外壳。
    assert "NavigationWindowCore {" in source
    assert "WindowsPageStack {" in source
    assert "property alias stackAlias: pageStack.stackAlias" in source
    assert "WindowsLeftNavigationStartupTimer {" in source
    assert "objectName: \"windowsLeftNavigationCoreLoader\"" in source
    assert "WindowsFilled" not in source
    # WinUI NavigationView Left: expanded pane, neutral selection, no divider,
    # title-bar back control, centred title content below the title bar row.
    # WinUI NavigationView Left: 展开面板、中性选中、无分割线、标题栏返回按钮、
    # 标题栏下方的居中标题内容。
    assert "Enums.controlSize.navPanelLeftWidth" in source
    assert "property bool navigationSelectionNeutral" not in source
    assert "neutralSelection: true" in source
    assert "panelDividerVisible: false" in source
    assert "anchors.topMargin: window.titleBarHeight" in source
    assert "titleBarBackButtonVisible: true" in source
    assert "NavigationPageHistory" in source
    assert "titleBarCenterContent: Component {" in source
    assert "LocalSearchBar {" in source


def test_left_navigation_window_enables_resizable_pane_handle():
    source = _source(
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml"
    ).read_text(encoding="utf-8")
    core = _source("prismqml/PrismQML/WindowsCore.qml").read_text(
        encoding="utf-8"
    )
    frame = _source(
        "prismqml/PrismQML/_internal/WindowsCoreFrame.qml"
    ).read_text(encoding="utf-8")
    handle = _source(
        "prismqml/PrismQML/_internal/LeftPanelResizeHandle.qml"
    ).read_text(encoding="utf-8")
    metrics = _source(
        "prismqml/PrismQML/PrismEnums/Metrics.qml"
    ).read_text(encoding="utf-8")

    # Opt-in only: LeftNavigationWindow turns the divider handle on, the shared
    # WindowsCore default stays off. 仅按需开启: 左导航窗口打开, WindowsCore 默认保持关闭。
    assert "_leftPanelResizable: true" in source
    assert "property bool _leftPanelResizable: false" in core
    assert "LeftPanelResizeHandle {" in frame
    assert 'objectName: "leftPanelResizeHandle"' in frame
    assert "visible: control._isLeftLayout && control._leftPanelResizable" in frame
    assert "anchors.topMargin: control.titleBarHeight" in frame
    assert len(frame.splitlines()) < 500
    # The handle owns drag math, clamping, RTL direction and touch feedback.
    # 手柄自己持有拖拽计算、夹紧、RTL 方向和触摸反馈。
    assert "required property var targetWindow" in handle
    assert "cursorShape: Qt.SplitHCursor" in handle
    assert "Touch.feedback(" in handle
    assert "Enums.window.navPanelMinWidth" in handle
    assert "Enums.isRtl" in handle
    assert "leftPanelWidth =" in handle
    assert "onDoubleClicked" in handle
    assert "Enums.controlSize.navPanelLeftWidth" in handle
    assert len(handle.splitlines()) < 160
    for token in (
        "navPanelResizeHandleWidth",
        "navPanelResizeGripLength",
        "navPanelResizeGripLengthActive",
    ):
        assert token in metrics, token


def test_left_navigation_window_exposes_initial_pane_state():
    source = _source(
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml"
    ).read_text(encoding="utf-8")
    core = _source("prismqml/PrismQML/WindowsCore.qml").read_text(
        encoding="utf-8"
    )
    frame = _source(
        "prismqml/PrismQML/_internal/WindowsCoreFrame.qml"
    ).read_text(encoding="utf-8")
    reveal = _source(
        "prismqml/PrismQML/_internal/LeftPaneReveal.qml"
    ).read_text(encoding="utf-8")

    # Default expanded; hosts may override at window initialization and toggle
    # at runtime. 默认展开; 宿主可在窗口初始化时覆写并运行期切换。
    assert "property bool navigationPaneExpanded: true" in source
    assert "function expandNavigationPane()" in source
    assert "function collapseNavigationPane()" in source
    assert "function toggleNavigationPane()" in source
    assert "_leftPaneExpanded: navigationPaneExpanded" in source
    assert "property bool _leftPaneExpanded: true" in core
    assert (
        "visible: control._leftPaneExpanded || paneReveal.progress > 0" in frame
    )
    assert "(leftPanel.width + verticalDivider.width) * paneReveal.progress" in frame
    assert "visible: control._isLeftLayout && control._leftPanelResizable" in frame
    assert "&& control._leftPaneExpanded" in frame
    assert "_leftPaneToggleVisible: true" in source
    assert "property bool _leftPaneToggleVisible: false" in core
    assert 'objectName: "leftPaneToggleButton"' in frame
    assert "onClicked: control.toggleNavigationPane()" in frame
    # WinUI TitleBar order: back button first, pane toggle second.
    # WinUI 标题栏顺序: 返回在前, 面板开关在后。
    assert (
        "anchors.left: parent.left\n"
        "                                anchors.leftMargin: control.titleBarLeftMargin\n"
        "                                anchors.verticalCenter: parent.verticalCenter\n"
        "                                onClicked: control.titleBarBackRequested()" in frame
    )
    assert "anchors.left: leftTitleBackButton.visible" in frame
    assert "anchors.leftMargin: leftTitleBackButton.visible" in frame
    frame_lines = frame.splitlines()
    back_index = next(i for i, line in enumerate(frame_lines)
                      if line.strip() == 'objectName: "leftTitleBackButton"')
    toggle_index = next(i for i, line in enumerate(frame_lines)
                        if line.strip() == 'objectName: "leftPaneToggleButton"')
    assert back_index < toggle_index
    # The collapse/expand transition runs through one animated reveal owner.
    # 收起/展开过渡由单一动画揭示所有者驱动。
    assert "LeftPaneReveal {" in frame
    assert "required property var host" in reveal
    assert "Behavior on progress" in reveal
    assert "enabled: host._leftPaneToggleVisible && reveal._ready" in reveal
    assert "Enums.duration.medium" in reveal
    assert "Easing.OutCubic" in reveal
    assert "width: leftPanel.width * paneReveal.progress" in frame


def test_toggle_navigation_bar_neutral_selection_uses_the_themed_surface():
    bar = _source("prismqml/PrismQML/navigation/ToggleNavigationBar.qml").read_text(
        encoding="utf-8"
    )
    row = _source(
        "prismqml/PrismQML/navigation/_internal/ToggleNavigationBarRow.qml"
    ).read_text(encoding="utf-8")
    bottom = _source(
        "prismqml/PrismQML/navigation/_internal/ToggleNavigationBarBottom.qml"
    ).read_text(encoding="utf-8")
    item = _source(
        "prismqml/PrismQML/navigation/ToggleNavigationBarItem.qml"
    ).read_text(encoding="utf-8")
    indicator = _source(
        "prismqml/PrismQML/navigation/_internal/ToggleNavigationIndicator.qml"
    ).read_text(encoding="utf-8")
    assert "property bool neutralSelection: false" in bar
    assert "ToggleNavigationIndicator {" in bar
    layout = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationLayout.js"
    ).read_text(encoding="utf-8")
    # Neutral mode: the shared SlidingIndicator becomes the 3x16 accent bar and
    # keeps the accent colour; the row surface is static.
    # 中性模式: 共用 SlidingIndicator 变为 3x16 强调竖条并保持强调色; 行底色静态。
    assert "NavigationLayout.selectionRect(host.neutralSelection" in indicator
    assert "indicatorColor:" not in bar
    assert "controlSize.navIndicatorWidth" in layout
    assert "controlSize.navIndicatorHeight" in layout
    assert "Enums.stateColor.navSelected" in item
    assert "Behavior on color" not in item
    assert "neutralSelection: host.neutralSelection" in row
    assert "neutralSelection: root.host.neutralSelection" in bottom
    assert "readonly property color _selectedContentColor" in item
    assert "control._selectedContentColor" in item
