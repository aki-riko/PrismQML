# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Group expand/collapse animation contract. 分组展开/收起动画契约。

A values-only assertion cannot tell an animation from an instant jump. This
probe samples row geometry while the toggle runs and requires the transition to
be visible on intermediate frames: rows must travel, not teleport.
只断言数值无法区分动画与瞬跳。本探针在切换过程中采样行几何, 要求过渡在中间帧上
可见: 行必须真的移动, 而不是瞬移。
"""

import sys
from pathlib import Path

from _test_process_bootstrap import configure_qml_test_process

configure_qml_test_process()

from PySide6.QtCore import QEventLoop, QTimer, QUrl  # noqa: E402
from PySide6.QtGui import QGuiApplication  # noqa: E402
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent  # noqa: E402
from PySide6.QtQuick import QQuickWindow  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from prismqml import configure_qml_environment, register_types  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]

SCENE = """
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: win
    width: 420
    // Sized so the collapsed rows fit and the expanded rows overflow: every pass
    // crosses the scrollable threshold, which is exactly where the bottom fade
    // band switches on or off and used to pop rows within a single frame.
    // 尺寸使收起时的行放得下、展开时溢出: 每轮都跨过可滚动阈值, 那正是底部渐隐带
    // 开关、曾经让行在一帧之内突变的地方。
    height: 480
    // Layout must actually run: NavigationView derives the top Flickable height
    // from its anchored bottom row, which stays 0 while the window is hidden.
    // 布局必须真正跑起来: NavigationView 的顶部 Flickable 高度由锚定的底部行推导,
    // 窗口隐藏时它一直是 0。offscreen 平台下显示窗口不会出现在真实桌面上。
    visible: true

    property real animDuration: Enums.duration.fast
    // Read the live metrics instead of hardcoding them: navItemHeight is
    // DPI-derived and has a floor, so a literal would silently drift.
    // 读取实时度量而非写死: navItemHeight 由 DPI 推导且有下限, 写字面量会悄悄漂移。
    property real rowHeight: Enums.controlSize.navItemHeight
    property real rowSpacing: Enums.controlSize.navItemSpacing
    property real collapsedTailY: rowHeight + rowSpacing
    property real expandedTailY: 4 * rowHeight + 4 * rowSpacing

    function toggleGroupAt(index) { view.toggleGroup(index) }

    function rowY(label) {
        var rows = view._displayRows
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].text !== label) continue
            var item = view.itemAt(rows[i].modelIndex)
            return item ? item.y : -1
        }
        return -1
    }

    function rowOpacity(label) {
        var rows = view._displayRows
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].text !== label) continue
            var item = view.itemAt(rows[i].modelIndex)
            return item ? item.opacity : -1
        }
        return -1
    }

    function revealFactor(label) {
        var rows = view._displayRows
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].text !== label) continue
            var item = view.itemAt(rows[i].modelIndex)
            return item ? item._revealFactor : -1
        }
        return -1
    }

    function rowDebug(label) {
        var rows = view._displayRows
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].text !== label) continue
            var item = view.itemAt(rows[i].modelIndex)
            if (!item) return "noitem"
            return "op=" + item.opacity + " vis=" + item.visible
                + " y=" + item.y + " h=" + item.height
        }
        return "norow"
    }

    function fadeDebug() {
        return rowDebug("Child A")
    }

    // Strength of the bottom fade edge: 0 leaves rows untouched, 1 is the full
    // "more below" ramp. 底部渐隐边缘强度: 0 不影响行, 1 为完整的"下面还有"斜坡。
    function bottomStrength() { return view.scrollFadeHost.bottomStrength }
    function scrollable() { return view.scrollFadeHost.scrollable }

    // Rows the settled scroll hint dims inside the viewport 落定后视口内被渐隐提示压暗的行
    function dimmedInsideViewport() {
        var out = []
        var rows = view._displayRows
        var fade = view.scrollFadeHost
        var viewH = fade.flickable.height
        var contentY = fade.flickable.contentY
        for (var i = 0; i < rows.length; i++) {
            var item = view.itemAt(rows[i].modelIndex)
            if (!item || !item.visible) continue
            var top = item.y - contentY
            if (top + item.height <= 0 || top >= viewH) continue
            if (item.opacity < item._revealFactor - 0.01) out.push(rows[i].text)
        }
        return out.join(",")
    }

    NavigationView {
        id: view
        anchors.fill: parent
        defaultGroupsExpanded: false
        showReturnButton: false
        indicatorAnimationEnabled: false
        model: [
            {"text": "Group", "isGroup": true},
            {"text": "Child A", "parent": "Group"},
            {"text": "Child B", "parent": "Group"},
            {"text": "Child C", "parent": "Group"},
            {"text": "Tail"},
            {"text": "Tail2"},
            {"text": "Tail3"},
            {"text": "Tail4"},
            {"text": "Tail5"}
        ]
        // A pinned bottom row is required here: the top Flickable derives its
        // height from bottomLayout.y, so with no bottom items it collapses to
        // zero and the scroll fade would drive every row to zero opacity.
        // 这里必须有固定底部项: 顶部 Flickable 的高度由 bottomLayout.y 推导,
        // 没有底部项时它塌成 0, 滚动渐隐会把每一行都压成完全透明。
        bottomItems: [{"text": "page_10", "key": "page_10"}]
    }
}
"""


def _pump(ms=16):
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


def main() -> int:
    app = QGuiApplication.instance() or QGuiApplication(sys.argv)
    configure_qml_environment()
    engine = QQmlApplicationEngine()
    qml_warnings = []

    def _on_warnings(warnings):
        for warning in warnings:
            qml_warnings.append(warning.toString())

    engine.warnings.connect(_on_warnings)
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(
        SCENE.encode("utf-8"),
        QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "group-anim-probe.qml")),
    )
    if component.isError():
        print("COMPONENT_ERROR", component.errorString())
        return 1
    window = component.create()
    if not isinstance(window, QQuickWindow):
        print("WINDOW_ERROR", type(window).__name__)
        return 1

    failures = []

    def expect(label, actual, predicate, detail=""):
        ok = predicate(actual)
        print(("OK   " if ok else "FAIL ") + f"{label} = {actual} {detail}")
        if not ok:
            failures.append(label)

    try:
        _pump(120)
        duration = window.property("animDuration")
        expect("animation_duration_positive", duration, lambda v: v and v > 0)
        collapsed_y = float(window.property("collapsedTailY"))
        expanded_y = float(window.property("expandedTailY"))
        tail_before = window.rowY("Tail")
        expect("tail_start_below_header", tail_before, lambda v: v == collapsed_y,
               f"expected={collapsed_y}")

        # The scene must start fitting so the expand crosses the threshold.
        # 场景必须从"放得下"开始, 展开才会跨过阈值。
        expect("collapsed_rows_fit", window.scrollable(), lambda v: v is False)

        # Expand, then sample the Tail row while it is being displaced, and the
        # bottom fade edge as the list starts to overflow. The edge used to
        # switch on in one frame and grey out rows at once; it must ease in.
        # 展开并采样 Tail 行被挤动的过程, 以及列表开始溢出时的底部渐隐边缘。该边缘曾在
        # 一帧之内打开、让行瞬间发灰; 现在必须渐入。
        child_slot = float(window.property("rowHeight")) + float(
            window.property("rowSpacing"))
        window.toggleGroupAt(0)
        samples = []
        strength_samples = []
        child_y_samples = []
        child_reveal_samples = []
        arrived = False
        for _ in range(12):
            _pump(18)
            child_y_samples.append(window.rowY("Child A"))
            child_reveal_samples.append(round(window.revealFactor("Child A"), 2))
            strength_samples.append(round(window.bottomStrength(), 2))
            if arrived:
                continue
            current = window.rowY("Tail")
            samples.append(current)
            arrived = current >= expanded_y
        expect("bottom_fade_eases_in", strength_samples,
               lambda v: v[0] < 1 and any(0 < s < 1 for s in v))

        # ComboBoxTree's add transition: the new row appears in place, never
        # sliding in from a stale y, and fades in instead of popping.
        # 与 ComboBoxTree 的 add 过渡一致: 新行就地出现, 不从陈旧 y 滑入, 且淡入而非突现。
        expect("entering_row_appears_in_place", child_y_samples,
               lambda v: all(y == child_slot for y in v), f"expected={child_slot}")
        expect("entering_row_fades_in", child_reveal_samples,
               lambda v: v[0] < 0.5 and any(0 < r < 1 for r in v))

        # The row must be seen strictly between its start and its final slot.
        # 该行必须被观测到处于起止位置之间, 即真的在移动。
        tail_end = window.rowY("Tail")
        expect("tail_end_moved", tail_end, lambda v: v == expanded_y,
               f"expected={expanded_y}")
        moving = [value for value in samples if collapsed_y < value < expanded_y]
        expect("tail_travel_seen_on_frames", len(moving), lambda v: v >= 1,
               f"samples={samples}")

        # The revealed row must end up fully opaque.
        # 显形的行最终必须完全不透明。
        _pump(200)
        expect("child_visible_after_settle", window.rowOpacity("Child A"),
               lambda v: v is not None and v > 0.99)
        expect("bottom_fade_on_after_expand", window.bottomStrength(),
               lambda v: v == 1, f"scrollable={window.scrollable()}")

        # Collapse must also travel, not teleport, and the edge must ease out.
        # 收起同样必须是移动而不是瞬跳, 且渐隐边缘必须渐出。
        tail_before_collapse = window.rowY("Tail")
        window.toggleGroupAt(0)
        collapse_samples = []
        collapse_strength = []
        for _ in range(10):
            _pump(18)
            collapse_samples.append(window.rowY("Tail"))
            collapse_strength.append(round(window.bottomStrength(), 2))
        expect("bottom_fade_eases_out", collapse_strength,
               lambda v: any(0 < s < 1 for s in v) and v[-1] == 0)
        tail_after_collapse = window.rowY("Tail")
        expect("collapse_end_moved", tail_after_collapse,
               lambda v: v == collapsed_y, f"expected={collapsed_y}")
        moving_back = [
            value for value in collapse_samples
            if collapsed_y < value < tail_before_collapse
        ]
        expect("collapse_travel_seen", len(moving_back), lambda v: v >= 1,
               f"samples={collapse_samples}")
    finally:
        window.close()
        window.deleteLater()
        _pump(50)

    if qml_warnings:
        print("\nQML_WARNINGS:")
        for line in qml_warnings:
            print(" -", line)
        failures.append("qml_warnings")

    if failures:
        print("\nFAILURES:", ", ".join(failures))
        return 1
    print("\nALL_GROUP_ANIMATION_CHECKS_PASSED")
    assert app is QGuiApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
