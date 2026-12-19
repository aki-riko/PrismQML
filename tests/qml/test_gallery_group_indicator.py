# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Gallery grouped-navigation indicator regression. 画廊分组导航指示条回归。

Runs the real Gallery in each window type and checks that the selection
indicator sits on the row that carries the current page. Group headers own a
model slot but no page slot, so a shell that treats the page index as a row
index puts the pill one row off (LeftNavigationWindow), loses it on a collapsed
group (Window), or highlights the wrong page (MSStyle).
在每种窗口类型下运行真实画廊, 检查选中指示条落在承载当前页的行上。分组头占模型
槽位但不占页面槽位, 外壳若把页面索引当行下标, 胶囊会错一行(LeftNavigationWindow)、
在折叠分组上丢失(Window)、或高亮错误页面(MSStyle)。
"""

from __future__ import annotations

import time
from pathlib import Path

import pytest
from PySide6.QtCore import QEventLoop, QMetaObject, QObject, QPointF, QTimer
from PySide6.QtCore import Property, Q_ARG, Qt, QUrl, Signal, Slot
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem

from prismqml import register_types
import prismqml.python.config as config_module


ROOT = Path(__file__).resolve().parents[2]
GALLERY_QML = ROOT / "examples" / "main.qml"
SETTLE_MS = 900
# Gallery model layout: group headers at 0, 5, 9, 13. 画廊模型: 分组头位于 0/5/9/13。
FIRST_GROUP = 0
LAST_GROUP = 13
# Pages under test: 标签 (model 3), 反馈 (model 14), settings (bottom item).
# 被测页面: 标签(模型 3)、反馈(模型 14)、设置(底部项)。
PAGE_LABEL = 2
PAGE_FEEDBACK = 10
PAGE_SETTINGS = 14
LABEL_KEY = "gallery_1d0fd5f9336d9103"
FEEDBACK_KEY = "gallery_8b2106ca13719cb2"
SETTINGS_KEY = "gallery_df3d58c7d84b85f2"
# Header of the first group, which holds 标签. 第一个分组(含「标签」)的分组头。
FIRST_GROUP_KEY = "gallery_bd0935ebd5850f3c"


class _GalleryConfig(QObject):
    windowTypeChanged = Signal()
    lazyLoadingStyleChanged = Signal()

    def __init__(self, window_type: int) -> None:
        super().__init__()
        self._window_type = window_type

    def _bind_appearance_runtime(
        self, _callback, *, apply_persisted: bool = True
    ) -> None:
        pass

    @Property(bool, constant=True)
    def appearancePersistenceEnabled(self) -> bool:
        return True

    @Property(int, notify=windowTypeChanged)
    def windowType(self) -> int:
        return self._window_type

    @Property(int, notify=lazyLoadingStyleChanged)
    def lazyLoadingStyle(self) -> int:
        return 0

    @Slot(int)
    def setLazyLoadingStyle(self, _value: int) -> None:
        pass

    @Property(bool, constant=True)
    def dwmShadow(self) -> bool:
        return False

    @Property(bool, constant=True)
    def micaEnabled(self) -> bool:
        return False

    @Property(bool, constant=True)
    def lazyLoading(self) -> bool:
        return False


def _pump(ms: int) -> None:
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


def _walk(item, out: list) -> None:
    if item is None:
        return
    out.append(item)
    for child in item.childItems():
        if isinstance(child, QQuickItem):
            _walk(child, out)


def _scene_y(item) -> float:
    return round(item.mapToScene(QPointF(0, 0)).y(), 1)


def _snapshot(nav):
    """Selected rows and the shared indicator. 选中行与共享指示条。"""
    items: list = []
    _walk(nav, items)
    selected = []
    indicator = None
    for item in items:
        name = item.metaObject().className()
        if "SlidingIndicator" in name and "Animation" not in name:
            children = [c for c in item.childItems() if c.height() > 0]
            if children and indicator is None:
                pill = children[0]
                indicator = {
                    "visible": item.isVisible() and pill.isVisible(),
                    "y": _scene_y(pill),
                    "height": round(pill.height(), 1),
                    "opacity": round(item.opacity(), 2),
                }
        if item.property("selected") is True and item.isVisible():
            selected.append({
                "text": item.property("text"),
                "y": _scene_y(item),
                "height": round(item.height(), 1),
            })
    return selected, indicator


def _row(nav, text):
    items: list = []
    _walk(nav, items)
    for item in items:
        if item.property("text") == text and item.isVisible() and (
            item.metaObject().indexOfProperty("rowSlot") >= 0
        ):
            return {"y": _scene_y(item), "height": round(item.height(), 1)}
    return None


def _assert_indicator_on(indicator, row, label):
    assert indicator is not None, label
    assert indicator["visible"], (label, indicator)
    assert indicator["opacity"] > 0.99, (label, indicator)
    centre = indicator["y"] + indicator["height"] / 2
    assert row["y"] <= centre <= row["y"] + row["height"], (label, indicator, row)


def _gallery_session(qapp, monkeypatch, tmp_path, window_type, collapse_defaults):
    manager = _GalleryConfig(window_type)
    monkeypatch.setattr(
        config_module, "getConfigManager", lambda *_args, **_kwargs: manager
    )
    engine = QQmlApplicationEngine()
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(
        engine, config_path=tmp_path / "gallery.json", persist_appearance=False
    )
    component = QQmlComponent(engine, QUrl.fromLocalFile(str(GALLERY_QML)))
    root = component.create(engine.rootContext())
    assert root is not None, [error.toString() for error in component.errors()]
    window = root.property("windowInstance")
    if collapse_defaults:
        window.setProperty("defaultGroupsExpanded", False)
    window.show()
    nav = None
    for _ in range(300):
        nav = window.property("navigationView")
        if nav is not None:
            break
        _pump(10)
    assert nav is not None
    _pump(SETTLE_MS * 2)
    try:
        yield window, nav
    finally:
        window.close()
        root.deleteLater()
        component.deleteLater()
        engine.collectGarbage()
        engine.clearComponentCache()
        engine.deleteLater()
        qapp.processEvents()


@pytest.fixture
def gallery(qapp, monkeypatch, tmp_path, request):
    # Legacy geometry/animation cases assume collapsed groups so all rows fit.
    # 既有几何/动画用例假设分组默认收起, 以便所有行落在视口内。
    yield from _gallery_session(qapp, monkeypatch, tmp_path, request.param, True)


@pytest.fixture
def expanded_gallery(qapp, monkeypatch, tmp_path):
    yield from _gallery_session(qapp, monkeypatch, tmp_path, 2, False)


def test_gallery_groups_expand_by_default(expanded_gallery) -> None:
    """Gallery groups start expanded and honor the window-level override."""
    window, nav = expanded_gallery
    assert window.property("defaultGroupsExpanded") is True
    assert nav.property("defaultGroupsExpanded") is True
    assert _row(nav, LABEL_KEY) is not None
    window.setProperty("defaultGroupsExpanded", False)
    _pump(SETTLE_MS // 2)
    assert _row(nav, LABEL_KEY) is None


def _selection_settled(nav) -> bool:
    """Selected row, indicator visibility and their alignment all hold.

    This mirrors exactly what the callers assert: one selected row, the indicator
    reported visible, and the row containing the indicator's centre. It must not
    add conditions the callers do not check -- requiring ``opacity > 0.99`` here
    would wait forever on the flat icon bar, whose indicator legitimately reports
    ``visible`` with opacity 0.0 for some pages.
    与调用方的断言完全一致: 恰好一个选中行、指示条可见、该行包含指示条中心。这里不得
    加入调用方并不检查的条件——例如要求 opacity > 0.99 会在扁平图标栏上永远等下去,
    那个栏的指示条在某些页面上确实以 opacity 0.0 报 visible。
    """
    if nav is None:
        return False
    selected, indicator = _snapshot(nav)
    if len(selected) != 1 or indicator is None:
        return False
    if not indicator["visible"]:
        return False
    centre = indicator["y"] + indicator["height"] / 2
    row = selected[0]
    return row["y"] <= centre <= row["y"] + row["height"]


def _select(window, page: int, nav=None) -> None:
    """Select a page, then wait for the navigation to actually settle.

    A fixed pump is enough on an idle runner but not under CI load: the list has
    to scroll the newly selected row into view before the indicator lands on it.
    Linux CI observed a selected row at y=652 while the indicator sat at y=202.
    Poll until the callers' own conditions hold; the assertions stay untouched.
    选定页面并等到导航真正落定。空载下固定泵够用, CI 负载下列表滚动可能来不及把
    新选中的行带进视口: Linux CI 实测出现过选中行 y=652、指示条停在 y=202。这里
    轮询到调用方自带的断言条件成立为止, 断言本身不变。
    """
    window.setProperty("currentIndex", page)
    if nav is None:
        _pump(SETTLE_MS)
        return
    budget = SETTLE_MS * 4
    waited = 0
    while waited < budget:
        if _selection_settled(nav):
            return
        _pump(30)
        waited += 30
    # Fall through without asserting: the caller owns the failure message.
    # 不在此断言, 失败信息由调用方给出。
    _pump(SETTLE_MS)


def _toggle(nav, model_index: int) -> None:
    QMetaObject.invokeMethod(
        nav, "toggleGroup", Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", model_index))
    _pump(SETTLE_MS // 2)


# 0 = Window (NavigationView), 2 = LeftNavigationWindow (ToggleNavigationBar).
@pytest.mark.parametrize("gallery", (0, 2), indirect=True, ids=("window", "left-navigation"))
def test_grouped_indicator_lands_on_the_selected_page_row(gallery) -> None:
    window, nav = gallery
    _toggle(nav, FIRST_GROUP)
    _toggle(nav, LAST_GROUP)
    for page, key in ((PAGE_LABEL, LABEL_KEY), (PAGE_FEEDBACK, FEEDBACK_KEY)):
        _select(window, page, nav)
        selected, indicator = _snapshot(nav)
        assert [row["text"] for row in selected] == [key], (page, selected)
        _assert_indicator_on(indicator, selected[0], page)


@pytest.mark.parametrize("gallery", (0, 2), indirect=True, ids=("window", "left-navigation"))
def test_collapsed_group_carries_the_indicator(gallery) -> None:
    """A page inside a collapsed group is marked on its group row, as in WinUI.

    折叠分组内的页面标在其分组行上, 与 WinUI 一致。
    """
    window, nav = gallery
    _select(window, PAGE_LABEL, nav)
    selected, indicator = _snapshot(nav)
    header = _row(nav, FIRST_GROUP_KEY)
    assert header is not None
    _assert_indicator_on(indicator, header, "collapsed")
    # The carrying header draws as selected, so hover and press keep that look
    # instead of falling back to the plain row style.
    # 承载选中的分组头按选中态绘制, 悬停与按下不会退回普通行样式。
    assert [row["text"] for row in selected] == [FIRST_GROUP_KEY], selected

    # Opening the group moves the pill onto the page row itself.
    # 打开分组后胶囊移到页面行本身。
    _toggle(nav, FIRST_GROUP)
    selected, indicator = _snapshot(nav)
    assert [row["text"] for row in selected] == [LABEL_KEY], selected
    _assert_indicator_on(indicator, selected[0], "expanded")


@pytest.mark.parametrize("gallery", (0, 2), indirect=True, ids=("window", "left-navigation"))
def test_indicator_follows_rows_displaced_by_a_toggle(gallery) -> None:
    """Expanding a group above the selection moves the selected row; the pill
    must arrive with it. 在选中项上方展开分组会挪动选中行, 胶囊必须随之到位。
    """
    window, nav = gallery
    _toggle(nav, LAST_GROUP)
    _select(window, PAGE_FEEDBACK, nav)
    before, _ = _snapshot(nav)
    _toggle(nav, FIRST_GROUP)
    selected, indicator = _snapshot(nav)
    assert selected[0]["y"] > before[0]["y"], (before, selected)
    _assert_indicator_on(indicator, selected[0], "displaced")


@pytest.mark.parametrize("gallery", (0, 2), indirect=True, ids=("window", "left-navigation"))
def test_indicator_lands_when_one_long_frame_finishes_the_toggle(gallery) -> None:
    """A frame that outlasts the whole pass (first-time work, a busy machine)
    finishes the pass before the rows' Behavior moves them in the same tick; the
    pill must still land on its row. Linux CI hit this on every run.
    一帧就耗尽整轮(首次开销、机器繁忙)时, 同一拍里本轮先结束、行的 Behavior 后推进;
    胶囊仍须落在所在行上。Linux CI 每次都命中这一情形。
    """
    window, nav = gallery
    _toggle(nav, LAST_GROUP)
    _select(window, PAGE_FEEDBACK, nav)
    QMetaObject.invokeMethod(
        nav, "toggleGroup", Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", FIRST_GROUP))
    _pump(1)
    # Wall-clock stall: the animation clock then advances past the pass at once.
    # 墙钟停顿: 动画时钟随后一次越过整轮。
    time.sleep(SETTLE_MS * 2 / 1000)
    _pump(SETTLE_MS)
    selected, indicator = _snapshot(nav)
    _assert_indicator_on(indicator, selected[0], "long frame")


def _pill_path(nav, model_index: int, frames: int = 12) -> list:
    """Toggle and sample the pill's top on every tick. 开合后逐拍采样胶囊顶边。"""
    QMetaObject.invokeMethod(
        nav, "toggleGroup", Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", model_index))
    path = []
    for _ in range(frames):
        _pump(16)
        path.append(_snapshot(nav)[1]["y"])
    _pump(SETTLE_MS // 2)
    return path


@pytest.mark.parametrize("gallery", (0, 2), indirect=True, ids=("window", "left-navigation"))
def test_indicator_glides_when_a_toggle_moves_the_selection(gallery) -> None:
    """Opening or closing the selection's group hands the pill to another row;
    it must travel there on the rows' rhythm, not jump in one frame.
    开合选中项所在分组会把胶囊交给另一行; 它必须按行的节奏移过去, 而不是一帧跳到位。
    """
    window, nav = gallery
    _select(window, PAGE_LABEL, nav)
    # Warm up: in a fresh offscreen gallery the first toggle sometimes spends one
    # long tick (106-272ms measured, about 1 run in 4) on first-time work, and the
    # animation clock skips the whole pass. 预热: 新建的离屏画廊首次开合有时会有一拍
    # 很长(实测 106-272ms, 约 4 次 1 次)的首次开销, 动画时钟会直接跳过整轮。
    _toggle(nav, FIRST_GROUP)
    _toggle(nav, FIRST_GROUP)
    header_y = _snapshot(nav)[1]["y"]

    path = _pill_path(nav, FIRST_GROUP)
    child_y = _snapshot(nav)[1]["y"]
    assert child_y > header_y, (header_y, child_y)
    between = [y for y in path if header_y < y < child_y]
    assert len(between) >= 2, ("expand", header_y, child_y, path)

    path = _pill_path(nav, FIRST_GROUP)
    assert _snapshot(nav)[1]["y"] == pytest.approx(header_y), path
    between = [y for y in path if header_y < y < child_y]
    assert len(between) >= 2, ("collapse", header_y, child_y, path)


def _tail_rows(nav) -> dict:
    """Rows of the last group, by model index. 末尾分组的行, 以模型下标为键。"""
    items: list = []
    _walk(nav, items)
    return {item.property("index"): item for item in items
            if item.metaObject().indexOfProperty("rowSlot") >= 0
            and item.property("index") >= LAST_GROUP}


def _shown(row) -> float:
    """How much of a row the user sees: clipped height times opacity.
    用户看到的一行有多少: 裁剪后的可见高度乘以透明度。"""
    if not row.isVisible():
        return 0.0
    layout = row.parentItem()
    seen = 1.0
    if layout.clip():
        seen = (layout.height() - row.y()) / max(1.0, row.height())
    return round(max(0.0, min(1.0, seen)) * row.opacity(), 2)


def _tail_path(nav, frames: int = 14) -> list:
    """Toggle the last group and sample its children every tick.
    开合末尾分组, 逐拍采样其子行。"""
    rows = _tail_rows(nav)
    children = [rows[i] for i in sorted(rows) if i > LAST_GROUP]
    QMetaObject.invokeMethod(
        nav, "toggleGroup", Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", LAST_GROUP))
    path = []
    for _ in range(frames):
        _pump(8)
        path.append([_shown(row) for row in children])
    _pump(SETTLE_MS // 2)
    return path


@pytest.mark.parametrize("gallery", (0, 2), indirect=True, ids=("window", "left-navigation"))
def test_tail_group_wipes_instead_of_popping(gallery) -> None:
    """Nothing follows the last group, so no row glides to carry the motion.
    Expanding must not idle before the rows appear, and collapsing must not drop
    them in one frame; the eased bottom edge wipes them in and out instead.
    末尾分组后面没有行, 没有被挤动的行来承担动感。展开不得先空等再出现, 收起不得
    一帧消失; 改由缓动的底边把它们擦入擦出。
    """
    _window, nav = gallery
    # Warm up: the first time these rows show, the offscreen run spends one long
    # tick (168ms measured) on first-time work, and the animation clock skips the
    # whole pass. 预热: 这些行首次显示时, 离屏运行会有一拍很长(实测 168ms)的首次
    # 开销, 动画时钟会直接跳过整轮。
    _tail_path(nav)
    _tail_path(nav)
    path = _tail_path(nav)
    # Expand: the first row is partly on screen within two frames, then grows.
    # Samples are 8ms apart, so two frames are four samples; the first frame may
    # still be 0 when the first animation tick lands late.
    # 展开: 两帧内首个子行已部分可见, 之后逐步变满。采样间隔 8ms, 两帧即 4 个采样;
    # 首个动画 tick 晚到时, 第一帧仍可能是 0。
    first = [frame[0] for frame in path]
    assert 0 < max(first[:4]) < 1, ("expand", path)
    assert first == sorted(first) and first[-1] == 1.0, ("expand", path)
    path = _tail_path(nav)
    # Collapse: the first child passes through partial values before it goes.
    # 收起: 首个子行要经过中间值才消失。
    first = [frame[0] for frame in path]
    assert first[-1] == 0.0, ("collapse", path)
    assert any(0 < value < 1 for value in first), ("collapse", path)
    assert first == sorted(first, reverse=True), ("collapse", path)


# 1 = MSStyle (NavigationBar): page items are listed flat, no group headers.
@pytest.mark.parametrize("gallery", (1,), indirect=True, ids=("msstyle",))
def test_flat_icon_bar_selects_the_current_page(gallery) -> None:
    window, nav = gallery
    for page, key in (
        (PAGE_LABEL, LABEL_KEY),
        (PAGE_FEEDBACK, FEEDBACK_KEY),
        (PAGE_SETTINGS, SETTINGS_KEY),
    ):
        _select(window, page, nav)
        selected, indicator = _snapshot(nav)
        assert [row["text"] for row in selected] == [key], (page, selected)
        assert indicator is not None and indicator["visible"], (page, indicator)
        centre = indicator["y"] + indicator["height"] / 2
        row = selected[0]
        assert row["y"] <= centre <= row["y"] + row["height"], (page, indicator, row)
