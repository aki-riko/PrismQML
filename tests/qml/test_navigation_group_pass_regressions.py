# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Group pass regressions in both grouped sidebars. 两种分组侧边栏的开合轮回归。

A group open/close pass moves rows for a short while. A page switch during the
pass must still leave the indicator on the final row, a model replaced during a
tail collapse must lay out by its own rows, and the toggle bar's rows must keep
their content width when they do not fill the bar.
一轮分组开合会让行移动一小段时间。本轮中途切页后指示条仍须落在最终行上; 收起末尾
分组时替换的模型必须按自己的行布局; 切换栏不铺满时, 行必须保持内容宽度。
"""

from __future__ import annotations

import time

import pytest
from PySide6.QtCore import QEventLoop, QPointF, Qt, QTimer, QUrl
from PySide6.QtQml import QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow
from PySide6.QtTest import QTest


# Long enough for a pass (Enums.duration.fast plus ultraFast) and the host's
# stretch animation (Enums.duration.dialog) on a loaded offscreen clock.
# 足够走完一轮开合(fast + ultraFast)与宿主的拉伸动画(dialog), 离屏时钟满载也够。
SETTLE_MS = 900
SAMPLE_MS = 30

HOSTS = {
    "view": (
        "NavigationView",
        "showReturnButton: false",
        "Enums.controlSize.navItemHeight + Enums.controlSize.navItemSpacing",
    ),
    "toggle": (
        "ToggleNavigationBar",
        "",
        "Enums.controlSize.buttonHeight + Enums.spacing.xs",
    ),
}

# Pages: Home 0, Child A 1, Child B 2, Tail 3; the group header owns none.
# 页面: Home 0、Child A 1、Child B 2、Tail 3; 分组头不持有页面。
GROUP_SCENE = """
import QtQuick
import QtQuick.Window
import PrismQML

Window {{
    id: win
    width: 420
    height: 600
    visible: true

    readonly property real slot: {slot}
    property int clickedPage: -1
    // Replacement whose rows differ from the held tail-collapse rows: N2 has
    // no slot and N3 sits one slot higher. 与收起末尾分组时留存的行不同: N2 不占
    // 槽位, N3 高一个槽位。
    property var replacement: [
        {{"text": "N0"}},
        {{"text": "G2", "isGroup": true}},
        {{"text": "N2", "parent": "G2"}},
        {{"text": "N3"}}
    ]

    function toggleAt(modelIndex) {{ nav.toggleGroup(modelIndex) }}
    function toggleAndSwitch(modelIndex, page) {{
        nav.toggleGroup(modelIndex)
        nav.currentIndex = page
    }}
    function collapseAndReplace(modelIndex) {{
        nav.toggleGroup(modelIndex)
        nav.model = win.replacement
    }}

    {host} {{
        id: nav
        objectName: "nav"
        anchors.fill: parent
        defaultGroupsExpanded: false
        {extra}
        model: {model}
        bottomItems: [{{"text": "Settings", "key": "settings"}}]
        onItemClicked: function(index) {{ win.clickedPage = index }}
    }}
}}
"""

DISPLACING_MODEL = """[
            {"text": "Home"},
            {"text": "Group", "isGroup": true},
            {"text": "Child A", "parent": "Group"},
            {"text": "Child B", "parent": "Group"},
            {"text": "Tail"}
        ]"""

TAIL_GROUP_MODEL = """[
            {"text": "Home"},
            {"text": "Group", "isGroup": true},
            {"text": "Child A", "parent": "Group"},
            {"text": "Child B", "parent": "Group"}
        ]"""

FLAT_MODEL = """[{"text": "Home"}, {"text": "Mail"}]"""


def _pump(ms: int) -> None:
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


def _descendants(item):
    for child in item.childItems():
        if isinstance(child, QQuickItem):
            yield child
            yield from _descendants(child)


@pytest.fixture
def scene(qml_engine):
    created = []
    # Any QML warning fails the test, e.g. a pass touching destroyed rows.
    # 任何 QML 警告都算失败, 例如某轮开合去碰已销毁的行。
    warnings = []

    def collect(errors):
        warnings.extend(error.toString() for error in errors)

    qml_engine.warnings.connect(collect)

    def make(host_key: str, model: str, extra: str = ""):
        host, host_extra, slot = HOSTS[host_key]
        source = GROUP_SCENE.format(
            host=host, extra="\n        ".join(filter(None, (host_extra, extra))),
            slot=slot, model=model)
        component = QQmlComponent(qml_engine)
        component.setData(
            source.encode("utf-8"),
            QUrl.fromLocalFile(f"tests/qml/group-pass-{host_key}-{len(created)}.qml"))
        window = component.create(qml_engine.rootContext())
        assert isinstance(window, QQuickWindow), [
            error.toString() for error in component.errors()]
        created.append((component, window))
        _pump(300)
        nav = window.findChild(QQuickItem, "nav")
        assert nav is not None
        return window, nav

    yield make
    qml_engine.warnings.disconnect(collect)
    for component, window in created:
        window.close()
        window.deleteLater()
        component.deleteLater()
    assert warnings == []


def _rows(nav) -> dict:
    """Top rows by model index. 以模型下标为键的顶部行。"""
    return {item.property("index"): item for item in _descendants(nav)
            if item.metaObject().indexOfProperty("rowSlot") >= 0}


def _indicator_centre(nav) -> float | None:
    for item in _descendants(nav):
        name = item.metaObject().className()
        if "SlidingIndicator" not in name or "Animation" in name:
            continue
        pills = [child for child in item.childItems() if child.height() > 0]
        if pills and pills[0].isVisible():
            pill = pills[0]
            return pill.mapToScene(QPointF(0, pill.height() / 2)).y()
    return None


def _row_span(row) -> tuple:
    top = row.mapToScene(QPointF(0, 0)).y()
    return round(top, 1), round(top + row.height(), 1)


def _wait_settled(read, minimum_ms: int = SETTLE_MS, timeout_ms: int = 4000):
    """Wait at least minimum_ms of wall clock, then until `read` stops changing.
    至少等待 minimum_ms 墙钟时间, 再等到 read 的结果不再变化。"""
    start = time.perf_counter()
    _pump(minimum_ms)
    previous, stable = read(), 0
    while stable < 3 and (time.perf_counter() - start) * 1000 < timeout_ms:
        _pump(SAMPLE_MS)
        current = read()
        stable = stable + 1 if current == previous else 0
        previous = current
    return previous


def _toggle(window, nav, model_index: int) -> None:
    window.toggleAt(model_index)
    _wait_settled(lambda: _indicator_centre(nav))


# (start expanded, start page, page switched to, its model row, its final slot)
# (初始是否展开, 初始页, 切到的页, 其模型行, 其最终槽位)
SWITCH_CASES = {
    "expand_to_displaced": (False, 0, 3, 4, 4),
    "collapse_to_displaced": (True, 0, 3, 4, 2),
    "expand_to_still_row": (False, 3, 0, 0, 0),
}


@pytest.mark.parametrize("case", sorted(SWITCH_CASES))
@pytest.mark.parametrize("host_key", sorted(HOSTS))
def test_page_switch_mid_pass_lands_on_the_final_row(qapp, scene, host_key, case):
    """A switch in the same tick as a toggle aimed the host's own animation at a
    row still gliding; the pill must end on that row's final slot.
    与开合同一拍的切页会让宿主动画瞄准仍在滑动的行; 胶囊最终必须落在该行的最终槽位。
    """
    expanded, start_page, page, model_row, final_slot = SWITCH_CASES[case]
    window, nav = scene(host_key, DISPLACING_MODEL)
    nav.setProperty("currentIndex", start_page)
    _wait_settled(lambda: _indicator_centre(nav))
    # Warm up: the first offscreen toggle may spend one long tick and skip the
    # whole pass. 预热: 离屏首次开合可能有一拍很长, 直接跳过整轮。
    _toggle(window, nav, 1)
    _toggle(window, nav, 1)
    if expanded:
        _toggle(window, nav, 1)

    window.toggleAndSwitch(1, page)
    row = _rows(nav)[model_row]
    centre = _wait_settled(lambda: (_indicator_centre(nav), _row_span(row)))[0]
    top, bottom = _row_span(row)
    slot = window.property("slot")
    assert row.y() == pytest.approx(final_slot * slot), (row.y(), slot)
    assert centre is not None
    assert top <= centre <= bottom, (host_key, case, centre, top, bottom)


@pytest.mark.parametrize("host_key", sorted(HOSTS))
def test_model_replaced_mid_tail_collapse_lays_out_by_its_own_rows(
        qapp, scene, host_key):
    """The held rows of a collapsing tail group are indexed by model row, so a
    new model must not inherit them for the rest of the pass.
    收起末尾分组时留存的行按模型下标索引, 新模型在本轮剩余时间里不得沿用它们。
    """
    window, nav = scene(host_key, TAIL_GROUP_MODEL)
    _toggle(window, nav, 1)
    slot = window.property("slot")

    window.collapseAndReplace(1)
    samples = []
    for _ in range(4):
        rows = _rows(nav)
        samples.append((rows[2].isVisible(), rows[3].property("depth")))
        _pump(20)
    # N2 sits in a collapsed group and N3 is a root row from the first frame.
    # A replaced model's rows may still glide into their slot, as they do with
    # no pass running, so y is checked once settled.
    # 从第一帧起 N2 位于折叠分组内、N3 是根行。换模型后的行仍可能滑入槽位(没有开合
    # 时也一样), 因此 y 在落定后检查。
    assert samples == [(False, 0)] * 4, (host_key, samples)
    _wait_settled(lambda: round(_rows(nav)[3].y(), 1))
    rows = _rows(nav)
    assert [rows[i].isVisible() for i in range(4)] == [True, True, False, True]
    assert rows[3].property("depth") == 0
    assert rows[3].y() == pytest.approx(2 * slot), (rows[3].y(), slot)


def test_toggle_bar_rows_keep_their_content_width_without_fill(qapp, scene):
    """With fillWidth off a top row takes its content width, like the pinned
    bottom rows, so it still hovers, presses and clicks.
    关闭 fillWidth 时顶部行取内容宽度, 与固定底部行一致, 因此仍可悬停、按下与点击。
    """
    window, nav = scene("toggle", FLAT_MODEL, "fillWidth: false")
    rows = _rows(nav)
    for index in (0, 1):
        width = rows[index].property("contentWidth")
        assert width > 0, index
        assert rows[index].width() == pytest.approx(width), index
    bottom = next(item for item in _descendants(nav)
                  if item.metaObject().indexOfProperty("globalIndex") >= 0)
    assert bottom.width() == pytest.approx(bottom.property("contentWidth"))

    row = rows[1]
    point = row.mapToScene(QPointF(row.width() / 2, row.height() / 2)).toPoint()
    QTest.mouseClick(window, Qt.MouseButton.LeftButton, pos=point)
    _pump(100)
    assert window.property("clickedPage") == 1
