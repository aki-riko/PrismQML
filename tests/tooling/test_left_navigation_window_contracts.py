# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""LeftNavigationWindow source contracts. 左侧常驻展开导航窗口源码合同。

The WinUI NavigationView ``PaneDisplayMode="Left"`` shell is a thin variant of
WindowsFilled, so the page stack keeps its single owner. Type 2 is this shell:
the old SplitWindow name and accent-capsule look are gone.
该 WinUI NavigationView Left 外壳是 WindowsFilled 的薄变体, 因此页面栈仍只有
一个所有者。类型 2 就是该外壳: 旧的 SplitWindow 名称与强调色胶囊外观均移除。
"""

from qml_architecture_shared import _source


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


def test_left_navigation_window_is_a_thin_windowsfilled_variant():
    source = _source(
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml"
    ).read_text(encoding="utf-8")
    assert "WindowsFilled {" in source
    # No second page-stack owner and no copied shell scaffolding.
    # 不得出现第二个页面栈所有者, 也不得复制外壳脚手架。
    assert "WindowsPageStack {" not in source
    assert "WindowsFilledStartupTimer {" not in source
    assert "Loader {" not in source
    # WinUI NavigationView Left: expanded pane, neutral selection, no divider,
    # title-bar back control, centred title content.
    # WinUI NavigationView Left: 展开面板、中性选中、无分割线、标题栏返回按钮、居中标题内容。
    assert "Enums.controlSize.navPanelExpandWidth" in source
    assert "navigationSelectionNeutral: true" in source
    assert "panelDividerVisible: false" in source
    assert "contentTopInset: titleBarHeight" in source
    assert "titleBarBackButtonVisible: true" in source
    assert "NavigationPageHistory" in source
    assert "titleBarCenterContent: Component {" in source
    assert "LocalSearchBar {" in source


def test_windowsfilled_stays_the_neutral_off_base():
    filled = _source("prismqml/PrismQML/_internal/WindowsFilled.qml").read_text(
        encoding="utf-8"
    )
    assert "property bool navigationSelectionNeutral: false" in filled
    assert "property int contentTopInset: 0" in filled
    assert "anchors.topMargin: window.contentTopInset" in filled
    assert "neutralSelection: window.navigationSelectionNeutral" in filled


def test_toggle_navigation_bar_neutral_selection_uses_the_themed_surface():
    bar = _source("prismqml/PrismQML/navigation/ToggleNavigationBar.qml").read_text(
        encoding="utf-8"
    )
    row = _source(
        "prismqml/PrismQML/navigation/_internal/ToggleNavigationBarRow.qml"
    ).read_text(encoding="utf-8")
    item = _source(
        "prismqml/PrismQML/navigation/ToggleNavigationBarItem.qml"
    ).read_text(encoding="utf-8")
    assert "property bool neutralSelection: false" in bar
    assert "indicatorColor: control.neutralSelection" in bar
    assert "Enums.stateColor.navSelected" in bar
    assert "neutralSelection: host.neutralSelection" in row
    assert "readonly property color _selectedContentColor" in item
    assert "control._selectedContentColor" in item
