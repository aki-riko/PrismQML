# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Domain bucket 1/2 of the former test_timeline_conventions.py."""
import pytest  # noqa: F401
from timeline_conventions_shared import *
from timeline_conventions_shared import (
    _pump,
    _wait_for,
    _new_visible_windows,
    _visual_descendants,
    _named_visible_descendants,
    _send_wheel,
    _create_scene,
    _dispose_scene,
    _virtual_viewport_and_helper,
)

def test_timeline_nonvirtual_header_and_card_clicks(timeline_scene):
    window, timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    headers = []
    cards = []
    card_data = []
    timeline.itemClicked.connect(lambda index, title: headers.append((index, title)))
    timeline.cardClicked.connect(
        lambda group, index, text: cards.append((group, index, text))
    )
    timeline.cardClickedData.connect(
        lambda group, index, data: card_data.append((group, index, data))
    )

    QTest.mouseClick(window, Qt.MouseButton.LeftButton, pos=QPoint(100, 36))
    assert _wait_for(lambda: headers == [(0, "Plan")])
    QTest.mouseClick(window, Qt.MouseButton.LeftButton, pos=QPoint(120, 82))
    assert _wait_for(lambda: cards == [(0, 0, "One")])
    assert card_data[0][0:2] == (0, 0)
    assert card_data[0][2]["commit"] == "one"
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []


def test_timeline_virtual_viewport_supports_native_drag(timeline_scene):
    """Virtual timeline scrolling must accept native touch/mouse drags. 虚拟时间线必须支持原生触摸/鼠标拖拽。"""
    window, _timeline, virtual_timeline, warnings, windows_before = timeline_scene
    viewport, _helper = _virtual_viewport_and_helper(virtual_timeline)
    assert viewport.property("interactive") is True
    viewport.setProperty("contentY", viewport.property("originY"))
    _pump(60)
    pos = viewport.mapToScene(
        QPointF(viewport.width() / 2, viewport.height() * 0.75)
    ).toPoint()
    QTest.mousePress(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pos
    )
    for _ in range(12):
        pos = QPoint(pos.x(), pos.y() - 12)
        QTest.mouseMove(window, pos)
        _pump(16)
    QTest.mouseRelease(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pos
    )
    _pump(220)
    assert viewport.property("contentY") > 0

    virtual_timeline.setProperty("dragScrollEnabled", False)
    _pump(60)
    assert viewport.property("interactive") is False
    virtual_timeline.setProperty("dragScrollEnabled", True)
    _pump(60)
    assert viewport.property("interactive") is True
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_status_connectors_share_the_node_center(timeline_scene):
    window, timeline, virtual_timeline, warnings, windows_before = timeline_scene

    for owner in (timeline, virtual_timeline):
        nodes = _named_visible_descendants(owner, "timelineStatusNode")
        connectors = _named_visible_descendants(owner, "timelineStatusConnector")
        assert nodes
        assert connectors
        node_center = nodes[0].mapToItem(
            owner, QPointF(nodes[0].width() / 2, 0)
        ).x()
        connector_centers = [
            connector.mapToItem(
                owner, QPointF(connector.width() / 2, 0)
            ).x()
            for connector in connectors
        ]
        assert connector_centers == pytest.approx([node_center] * len(connectors))

    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_cards_keep_their_single_managed_inset(timeline_scene):
    window, timeline, virtual_timeline, warnings, windows_before = timeline_scene
    cards = [
        item
        for owner in (timeline, virtual_timeline)
        for item in _visual_descendants(owner)
        if item.property("clickEnabled") is True
        and item.property("contentPadding") is not None
    ]

    assert cards
    assert all(card.property("contentPadding") == 0 for card in cards)
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_append_preserves_scroll_and_reaches_end(timeline_scene):
    window, _timeline, virtual_timeline, warnings, windows_before = timeline_scene
    list_view = next(
        item
        for item in virtual_timeline.findChildren(QQuickItem)
        if "ListView" in item.metaObject().className()
    )
    reached = []
    virtual_timeline.reachedEnd.connect(lambda: reached.append(True))
    assert _wait_for(
        lambda: list_view.property("count") == window.property("virtualFlatCount")
    )
    assert list_view.property("count") == 36
    assert virtual_timeline.property("_lastFlatBuildGroupCount") == 12
    max_y = list_view.property("contentHeight") - list_view.height()
    list_view.setProperty("contentY", max_y - 5)
    assert _wait_for(lambda: reached)
    before_y = list_view.property("contentY")

    assert QMetaObject.invokeMethod(window, "appendVirtualGroup")
    assert _wait_for(lambda: window.property("virtualFlatCount") == 39)
    assert _wait_for(lambda: list_view.property("count") == 39)
    assert virtual_timeline.property("_lastFlatBuildGroupCount") == 1
    assert list_view.property("contentY") == pytest.approx(before_y)
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_same_group_reference_refreshes_existing_rows(timeline_scene):
    window, _timeline, virtual_timeline, warnings, windows_before = timeline_scene
    assert _wait_for(lambda: window.property("virtualFirstTitle") == "Group 0")

    assert QMetaObject.invokeMethod(window, "updateVirtualFirstGroupInPlace")
    assert _wait_for(
        lambda: window.property("virtualFirstTitle") == "Updated Group 0"
    )
    assert window.property("virtualFirstCardText") == "Updated Card 0A"
    assert virtual_timeline.property("_lastFlatBuildGroupCount") == 12
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_scroll_to_start_tracks_dynamic_origin(timeline_scene):
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    large_timeline = window.findChild(QQuickItem, "largeVirtualTimeline")
    assert large_timeline is not None
    list_view = next(
        item
        for item in large_timeline.findChildren(QQuickItem)
        if "ListView" in item.metaObject().className()
    )
    helper = next(
        item
        for item in large_timeline.findChildren(QQuickItem)
        if "SmoothScrollHelper" in item.metaObject().className()
    )
    scroll_bar = next(
        item
        for item in large_timeline.findChildren(QQuickItem)
        if "ScrollBar" in item.metaObject().className()
    )
    handle = next(
        item
        for item in scroll_bar.childItems()
        if item.metaObject().className().startswith("QQuickRectangle")
    )

    assert _wait_for(
        lambda: list_view.property("count")
        == window.property("largeVirtualFlatCount")
    )
    assert list_view.property("count") == 93
    assert QMetaObject.invokeMethod(list_view, "positionViewAtEnd")
    assert _wait_for(
        lambda: abs(list_view.property("originY")) > 1,
        timeout_ms=3000,
    )
    assert QMetaObject.invokeMethod(helper, "syncPosition")

    assert QMetaObject.invokeMethod(helper, "scrollToStart")
    assert _wait_for(
        lambda: list_view.property("contentY")
        == pytest.approx(list_view.property("originY"), abs=1)
        and helper.property("targetPos")
        == pytest.approx(list_view.property("originY"), abs=1),
        timeout_ms=3000,
    ), (
        list_view.property("contentY"),
        list_view.property("originY"),
        helper.property("targetPos"),
        helper.property("smoothPos"),
        helper.property("minScroll"),
        helper.property("maxScroll"),
    )
    assert helper.property("targetPos") == pytest.approx(
        list_view.property("originY"), abs=1
    )
    assert handle.y() == pytest.approx(0, abs=1)
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_wheel_bounces_at_both_boundaries_without_jitter(
    timeline_scene,
):
    """Wheel overshoot must return once without boundary jitter. 滚轮越界须单次回弹且不抖动。"""
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    large_timeline = window.findChild(QQuickItem, "largeVirtualTimeline")
    assert large_timeline is not None
    list_view = next(
        item
        for item in large_timeline.findChildren(QQuickItem)
        if item.objectName() == "timelineVirtualViewport"
    )
    helper = next(
        item
        for item in large_timeline.findChildren(QQuickItem)
        if "SmoothScrollHelper" in item.metaObject().className()
    )
    assert _wait_for(
        lambda: list_view.property("count")
        == window.property("largeVirtualFlatCount")
        and helper.property("maxScroll") > helper.property("minScroll")
    )

    for at_start, wheel_delta in ((True, 120), (False, -120)):
        method = "scrollToStart" if at_start else "scrollToEnd"
        boundary_name = "minScroll" if at_start else "maxScroll"
        assert QMetaObject.invokeMethod(helper, method)
        assert _wait_for(
            lambda: list_view.property("contentY")
            == pytest.approx(helper.property(boundary_name), abs=0.5)
            and not helper.property("isOvershot")
        )
        visual_row = None
        baseline_row_y = 0.0
        if at_start:
            visual_rows = [
                item
                for item in _visual_descendants(list_view)
                if "TimelineVirtualRow" in item.metaObject().className()
                and item.isVisible()
            ]
            assert visual_rows
            visual_row = min(
                visual_rows,
                key=lambda item: item.mapToItem(list_view, QPointF(0, 0)).y(),
            )
            baseline_row_y = visual_row.mapToItem(list_view, QPointF(0, 0)).y()
        boundary = float(helper.property(boundary_name))
        maximum_overshoot = float(helper.property("_maxOvershoot"))
        visual_offsets = []
        position_samples = [
            (
                float(list_view.property("contentY")),
                float(helper.property("minScroll")),
                float(helper.property("maxScroll")),
            )
        ]
        helper._visualOvershootOffsetChanged.connect(
            lambda bucket=visual_offsets: bucket.append(
                float(helper.property("_visualOvershootOffset"))
            )
        )
        list_view.contentYChanged.connect(
            lambda bucket=position_samples: bucket.append(
                (
                    float(list_view.property("contentY")),
                    float(helper.property("minScroll")),
                    float(helper.property("maxScroll")),
                )
            )
        )

        # The wheel layer is a blocking WheelHandler, so isAccepted() is not a
        # usable signal; the overshoot legs asserted below prove it handled the
        # wheel. 滚轮层是 blocking WheelHandler, isAccepted() 不可作判据;
        # 下述外移断言证明本层确实处理了滚轮。
        _send_wheel(window, list_view, wheel_delta)
        crossed = (lambda value: value > 1) if at_start else (
            lambda value: value < -1
        )
        assert _wait_for(
            lambda: any(crossed(value) for value in visual_offsets)
        ), visual_offsets
        if visual_row is not None:
            shifted_row_y = visual_row.mapToItem(list_view, QPointF(0, 0)).y()
            assert shifted_row_y > baseline_row_y + 1
        assert all(
            abs(value) <= maximum_overshoot + 0.5 for value in visual_offsets
        ), visual_offsets
        assert all(
            minimum - 0.5 <= content_y <= maximum + 0.5
            for content_y, minimum, maximum in position_samples
        ), position_samples
        assert _wait_for(
            lambda: list_view.property("contentY")
            == pytest.approx(boundary, abs=0.5)
            and helper.property("_visualOvershootOffset")
            == pytest.approx(0, abs=0.5)
            and not helper.property("isOvershot"),
            timeout_ms=3000,
        )
        if visual_row is not None:
            assert visual_row.mapToItem(
                list_view, QPointF(0, 0)
            ).y() == pytest.approx(baseline_row_y, abs=0.5)
        magnitudes = [abs(value) for value in visual_offsets]
        outward = magnitudes[: magnitudes.index(max(magnitudes)) + 1]
        assert all(
            outward[index] + 2 >= outward[index - 1]
            for index in range(1, len(outward))
        ), visual_offsets
        settled_index = len(visual_offsets)
        _pump(300)
        assert all(
            value == pytest.approx(0, abs=0.5)
            for value in visual_offsets[settled_index:]
        ), visual_offsets

    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_continuous_same_direction_wheel_keeps_one_bounce(
    timeline_scene,
):
    """Continuous same-direction wheel must not re-bounce at a boundary.

    连续同向滚轮在边界不得反复回弹。
    """
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    large_timeline = window.findChild(QQuickItem, "largeVirtualTimeline")
    assert large_timeline is not None
    list_view, helper = _virtual_viewport_and_helper(large_timeline)
    assert _wait_for(
        lambda: list_view.property("count")
        == window.property("largeVirtualFlatCount")
        and helper.property("maxScroll") > helper.property("minScroll")
    )

    assert QMetaObject.invokeMethod(helper, "scrollToStart")
    assert _wait_for(
        lambda: list_view.property("contentY")
        == pytest.approx(helper.property("minScroll"), abs=0.5)
        and not helper.property("isOvershot"),
        timeout_ms=3000,
    )
    maximum_overshoot = float(helper.property("_maxOvershoot"))
    samples = []

    def capture_sample():
        samples.append(
            (
                round(float(helper.property("_visualOvershootOffset")), 1),
                round(float(list_view.property("contentY")), 1),
                round(float(helper.property("minScroll")), 1),
                round(float(helper.property("maxScroll")), 1),
            )
        )

    helper._visualOvershootOffsetChanged.connect(capture_sample)
    list_view.contentYChanged.connect(
        capture_sample
    )
    content_heights = []
    list_view.contentHeightChanged.connect(
        lambda: content_heights.append(float(list_view.property("contentHeight")))
    )
    capture_sample()

    # Keep wheeling the same direction while the bounce is still in flight.
    # Force wrapped delegates to remeasure during the burst; this is the real
    # geometry path that used to clamp contentY to zero. 回弹进行中强制换行委托
    # 重测,覆盖此前会把 contentY 夹回零的真实几何路径。
    burst_offsets = []
    original_width = large_timeline.width()
    for index in range(6):
        if index == 2:
            large_timeline.setWidth(original_width - 64)
        _send_wheel(window, list_view, 120)
        _pump(40)
        burst_offsets.append(float(helper.property("_visualOvershootOffset")))
    # 采样边界在宽度复位之前冻结: 复位会让外移归零, 那个归零样本属于"回弹结束",
    # 不属于同一滚轮串, 若延后到补等之后切分会把它算进串内而误判。
    # Freeze the sample boundary before the width restore: the restore drives the
    # offset back to zero, and that zero belongs to the bounce ending, not to the
    # same wheel burst -- slicing after a later wait would count it as in-burst.
    burst_sample_count = len(samples)
    heights_before_restore = len(content_heights)
    large_timeline.setWidth(original_width)
    # 满负载下重测可能落在一帧之后, 补等到 contentHeight 真的变化; 这段等待发生在
    # 采样边界之外, 不改变上面已经冻结的串内样本。
    # Under load the re-measure can land a frame later, so wait for contentHeight to
    # actually change. This wait sits outside the frozen boundary above and cannot
    # alter the in-burst samples.
    _wait_for(
        lambda: len(content_heights) > heights_before_restore,
        timeout_ms=3000,
    )
    _pump(40)
    # Settle against the live boundary, which delegate re-measurement may have moved.
    # 与实时边界比较落位，delegate 重新测量可能已移动它。
    assert _wait_for(
        lambda: list_view.property("contentY")
        == pytest.approx(float(helper.property("minScroll")), abs=0.5)
        and helper.property("_visualOvershootOffset")
        == pytest.approx(0, abs=0.5)
        and not helper.property("isOvershot"),
        timeout_ms=3000,
    )
    _pump(200)

    assert samples
    assert content_heights
    # The first overshoot remains visible, but logical contentY never leaves the
    # current ListView bounds. 首次超出仍可见,逻辑 contentY 始终留在实时合法边界内。
    assert any(offset > 1 for offset, *_rest in samples), samples
    assert all(
        abs(offset) <= maximum_overshoot + 1
        for offset, *_rest in samples
    ), samples
    assert all(
        minimum - 0.5 <= content_y <= maximum + 0.5
        for _offset, content_y, minimum, maximum in samples
    ), samples
    # Once the outward visual leg starts, the same wheel burst must not reset it
    # to zero and launch it again. 同一滚轮串的视觉外移一旦开始,不得归零后重新外移。
    active_samples = samples[:burst_sample_count]
    first_outward = next(
        index for index, sample in enumerate(active_samples) if sample[0] > 1
    )
    assert all(
        offset > 0.5 for offset, *_rest in active_samples[first_outward:]
    ), active_samples
    assert all(offset > 0.5 for offset in burst_offsets), burst_offsets
    # Rest against the boundary as it stands now, not the pre-burst snapshot.
    # 与当前边界比较落位，而非滚轮前的快照。
    assert list_view.property("contentY") == pytest.approx(
        float(helper.property("minScroll")), abs=0.5
    )
    assert helper.property("_visualOvershootOffset") == pytest.approx(0, abs=0.5)
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_reverse_wheel_rearms_boundary_bounce(timeline_scene):
    """Reverse input into content must re-arm the boundary bounce.

    反向输入回到内容区后必须重新武装边界回弹。
    """
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    large_timeline = window.findChild(QQuickItem, "largeVirtualTimeline")
    assert large_timeline is not None
    list_view, helper = _virtual_viewport_and_helper(large_timeline)
    assert _wait_for(
        lambda: list_view.property("count")
        == window.property("largeVirtualFlatCount")
        and helper.property("maxScroll") > helper.property("minScroll")
    )

    assert QMetaObject.invokeMethod(helper, "scrollToStart")
    assert _wait_for(
        lambda: list_view.property("contentY")
        == pytest.approx(helper.property("minScroll"), abs=0.5)
        and not helper.property("isOvershot"),
        timeout_ms=3000,
    )
    boundary = float(helper.property("minScroll"))

    for _ in range(4):
        _send_wheel(window, list_view, 120)
        _pump(40)
    assert _wait_for(
        lambda: list_view.property("contentY") == pytest.approx(boundary, abs=0.5)
        and helper.property("_visualOvershootOffset")
        == pytest.approx(0, abs=0.5)
        and not helper.property("isOvershot"),
        timeout_ms=3000,
    )

    # Reverse into the content region, then come back to the boundary.
    # 反向进入内容区，再回到边界。
    _send_wheel(window, list_view, -120)
    assert _wait_for(lambda: list_view.property("contentY") > boundary + 5)
    _pump(400)
    assert QMetaObject.invokeMethod(helper, "scrollToStart")
    assert _wait_for(
        lambda: list_view.property("contentY") == pytest.approx(boundary, abs=0.5)
        and not helper.property("isOvershot"),
        timeout_ms=3000,
    )

    visual_trajectory = []
    helper._visualOvershootOffsetChanged.connect(
        lambda: visual_trajectory.append(
            float(helper.property("_visualOvershootOffset"))
        )
    )
    _send_wheel(window, list_view, 120)
    assert _wait_for(
        lambda: any(value > 1 for value in visual_trajectory)
    ), visual_trajectory
    assert _wait_for(
        lambda: list_view.property("contentY") == pytest.approx(boundary, abs=0.5)
        and helper.property("_visualOvershootOffset")
        == pytest.approx(0, abs=0.5)
        and not helper.property("isOvershot"),
        timeout_ms=3000,
    )
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_scrollbar_stays_visible_during_height_relayout(
    timeline_scene,
):
    """Remeasure must not expose transient scrollbar state. 重测不得暴露瞬态滚动条状态。"""
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    large_timeline = window.findChild(QQuickItem, "largeVirtualTimeline")
    assert large_timeline is not None
    descendants = large_timeline.findChildren(QQuickItem)
    list_view = next(
        item
        for item in descendants
        if item.objectName() == "timelineVirtualViewport"
    )
    scroll_state = next(
        item
        for item in descendants
        if "ScrollViewportState" in item.metaObject().className()
    )
    scroll_bar = next(
        item
        for item in descendants
        if item.metaObject().className().split("_QMLTYPE_")[0] == "ScrollBar"
    )

    assert _wait_for(
        lambda: list_view.property("count")
        == window.property("largeVirtualFlatCount")
        and bool(scroll_state.property("needsVertical"))
        and bool(scroll_bar.property("visible"))
    )
    model_count = int(list_view.property("count"))
    needs_states = []
    visible_states = []
    scroll_state.needsVerticalChanged.connect(
        lambda: needs_states.append(bool(scroll_state.property("needsVertical")))
    )
    scroll_bar.visibleChanged.connect(
        lambda: visible_states.append(bool(scroll_bar.property("visible")))
    )

    for index in range(60):
        maximum = max(
            0.0,
            float(list_view.property("contentHeight")) - list_view.height(),
        )
        ratio = ((index * 37) % 59) / 58 if index else 0
        list_view.setProperty("contentY", maximum * ratio)
        QCoreApplication.processEvents()
        _pump(8)
    _pump(100)

    assert int(list_view.property("count")) == model_count
    assert False not in needs_states, needs_states
    assert False not in visible_states, visible_states
    assert bool(scroll_state.property("needsVertical")) is True
    assert bool(scroll_bar.property("visible")) is True
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_graph_type_uses_virtual_rows_and_renders_graph_layers(timeline_scene):
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    graph_timeline = window.findChild(QQuickItem, "graphTimeline")
    assert graph_timeline is not None
    list_view = next(
        item
        for item in graph_timeline.findChildren(QQuickItem)
        if "ListView" in item.metaObject().className()
    )

    assert graph_timeline.property("_usesVirtualList") is True
    assert _wait_for(
        lambda: list_view.property("count") == window.property("graphFlatCount")
    )
    assert list_view.property("count") == 3
    def visible_graph_layers():
        return [
            item
            for item in _visual_descendants(graph_timeline)
            if item.objectName() == "timelineGraphLayer" and item.isVisible()
        ]

    assert _wait_for(lambda: len(visible_graph_layers()) == 3)
    graph_layers = visible_graph_layers()
    assert all(
        layer.width() == pytest.approx(graph_timeline.property("_graphWidth"))
        for layer in graph_layers
    )
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_time_badges_are_optional_and_keep_header_dates(timeline_scene):
    window, timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    graph_timeline = window.findChild(QQuickItem, "graphTimeline")
    assert graph_timeline is not None
    assert _wait_for(
        lambda: len(
            [
                item
                for item in _visual_descendants(graph_timeline)
                if item.objectName() == "timelineCardTimeBadge" and item.isVisible()
            ]
        ) == 2
    )
    standard_badges = [
        item
        for item in _visual_descendants(timeline)
        if item.objectName() == "timelineCardTimeBadge" and item.isVisible()
    ]
    assert standard_badges == []
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_time_badges_use_distinct_am_pm_colors(timeline_scene):
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    graph_timeline = window.findChild(QQuickItem, "graphTimeline")
    assert graph_timeline is not None
    assert _wait_for(
        lambda: len(
            [
                item
                for item in _visual_descendants(graph_timeline)
                if item.objectName() == "timelineCardTimeLabel" and item.isVisible()
            ]
        ) == 2
    )
    labels = [
        item
        for item in _visual_descendants(graph_timeline)
        if item.objectName() == "timelineCardTimeLabel" and item.isVisible()
    ]
    colors = [item.property("color").name() for item in labels]
    assert colors[0] != colors[1]
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_pulse_is_shared_and_bounded(timeline_scene):
    window, _timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    graph_timeline = window.findChild(QQuickItem, "graphTimeline")
    assert graph_timeline is not None
    assert _wait_for(
        lambda: any(
            item.objectName() == "timelineGraphLayer" and item.isVisible()
            for item in _visual_descendants(graph_timeline)
        )
    )
    graph_layer = next(
        item
        for item in _visual_descendants(graph_timeline)
        if item.objectName() == "timelineGraphLayer" and item.isVisible()
    )
    samples = []
    for _ in range(10):
        samples.append(float(window.property("timelinePulseOpacity")))
        assert graph_layer.opacity() == pytest.approx(samples[-1], abs=0.001)
        _pump(120)

    assert min(samples) >= 0.84
    assert max(samples) <= 1.01
    assert max(samples) - min(samples) > 0.02, samples
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_nonvirtual_card_action_link_click(timeline_scene):
    window, timeline, _virtual_timeline, warnings, windows_before = timeline_scene
    cards, card_data, actions = [], [], []
    timeline.setProperty("items", [
        {
            "title": "Plan",
            "status": "info",
            "cards": [
                {"text": "One", "commit": "one", "actionText": "跳转"},
                {"text": "Two", "commit": "two"},
            ],
        }
    ])
    _pump(30)
    timeline.cardClicked.connect(
        lambda group, index, text: cards.append((group, index, text))
    )
    timeline.cardClickedData.connect(
        lambda group, index, data: card_data.append((group, index, data))
    )
    timeline.cardActionClicked.connect(
        lambda group, index, data: actions.append((group, index, data))
    )
    links = _named_visible_descendants(timeline, "timelineCardAction")
    assert len(links) == 1
    action = links[0]
    center = action.mapToScene(
        QPointF(action.width() / 2, action.height() / 2)
    ).toPoint()
    QTest.mouseClick(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, center
    )
    assert _wait_for(lambda: len(actions) == 1)
    assert actions[0][0:2] == (0, 0)
    assert actions[0][2]["commit"] == "one"
    assert actions[0][2]["actionText"] == "跳转"
    assert cards == []
    assert card_data == []
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []

def test_timeline_virtual_card_action_link_click(timeline_scene):
    window, _timeline, virtual_timeline, warnings, windows_before = timeline_scene
    cards, card_data, actions = [], [], []
    window.setProperty("virtualItems", [
        {
            "title": "Group 0",
            "status": "info",
            "cards": [
                {
                    "text": "Card 0A", "commit": "a0", "actionText": "跳转",
                    "time": "10:42", "timePeriod": "AM"
                },
                {"text": "Card 0B", "commit": "b0"},
            ],
        }
    ])
    _pump(30)
    virtual_timeline.cardClicked.connect(
        lambda group, index, text: cards.append((group, index, text))
    )
    virtual_timeline.cardClickedData.connect(
        lambda group, index, data: card_data.append((group, index, data))
    )
    virtual_timeline.cardActionClicked.connect(
        lambda group, index, data: actions.append((group, index, data))
    )
    # 虚拟行委托是异步实例化的: 固定 _pump 在慢速 runner 上会偶发 0 个链接
    # (CI 实测过一次 0 == 1 的门禁失败)。与同文件其他断言一致改为轮询,
    # 断言本身不放松, 仍要求恰好 1 个链接。
    # The virtual-row delegate is built asynchronously, so a fixed pump flakes
    # to zero links on a slow runner (observed once as 0 == 1 in CI). Poll like
    # the rest of this file; the assertion still requires exactly one link.
    action_name = "timelineCardAction"
    assert _wait_for(
        lambda: len(_named_visible_descendants(virtual_timeline, action_name)) == 1
    )
    links = _named_visible_descendants(virtual_timeline, action_name)
    action = links[0]
    # 动作链接必须位于时间徽章正下方,且右缘与徽章右缘对齐。
    badges = _named_visible_descendants(virtual_timeline, "timelineCardTimeBadge")
    assert len(badges) == 1
    badge = badges[0]

    def action_edge_delta():
        action_right = action.mapToItem(virtual_timeline, action.width(), 0).x()
        badge_right = badge.mapToItem(virtual_timeline, badge.width(), 0).x()
        return abs(action_right - badge_right)

    # 右缘对齐要等布局落定再量。满负载下固定泵不足一帧预算, 曾量到 12px 的
    # 中间态 (action_right=320 / badge_right=308)。轮询到对齐为止, 断言本身不放松。
    # Measure the right-edge alignment only after layout settles. Under full load a
    # fixed pump misses the frame budget and used to read a 12px mid-layout state
    # (action_right=320 / badge_right=308). Poll until aligned; the bound is unchanged.
    assert _wait_for(lambda: action_edge_delta() <= 2)
    assert action_edge_delta() <= 2
    action_top = action.mapToItem(virtual_timeline, 0, 0).y()
    badge_bottom = badge.mapToItem(virtual_timeline, 0, badge.height()).y()
    assert action_top >= badge_bottom
    center = action.mapToScene(
        QPointF(action.width() / 2, action.height() / 2)
    ).toPoint()
    QTest.mouseClick(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, center
    )
    assert _wait_for(lambda: len(actions) == 1)
    assert actions[0][0:2] == (0, 0)
    assert actions[0][2]["commit"] == "a0"
    assert actions[0][2]["actionText"] == "跳转"
    assert cards == []
    assert card_data == []
    assert warnings == []
    assert _new_visible_windows(windows_before, window) == []
