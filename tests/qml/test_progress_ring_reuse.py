# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Progress ring reuse regressions. 进度环复用回归。"""

import os
from pathlib import Path
import re
import subprocess
import sys
import textwrap

from PySide6.QtCore import QEventLoop, QObject, QTimer, QUrl
from PySide6.QtQuick import QQuickItem
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent

from prismqml import register_types

ROOT = Path(__file__).resolve().parents[2]
QML_ROOT = ROOT / "prismqml" / "PrismQML"
CANONICAL_RING = QML_ROOT / "controls" / "feedback" / "Progress" / "ProgressRing.qml"
INDETERMINATE_ARC = (
    QML_ROOT
    / "controls"
    / "feedback"
    / "Progress"
    / "_internal"
    / "IndeterminateArcImpl.qml"
)
LOADING_OVERLAY = QML_ROOT / "_internal" / "LoadingOverlay.qml"
LAZY_LOADING_HELPER = (
    QML_ROOT / "controls" / "navigation" / "_internal" / "LazyLoadingHelper.qml"
)
LAZY_OVERLAY = LAZY_LOADING_HELPER.with_name("LazyLoadingOverlay.qml")
LAZY_PAGE_CIRCLE_TRANSITION = LAZY_LOADING_HELPER.with_name(
    "LazyPageCircleTransition.qml"
)
STACKED_WIDGET = LAZY_LOADING_HELPER.parent.parent / "StackedWidget.qml"
QML_PAGE = QML_ROOT / "controls" / "feedback" / "QMLPage.qml"
QML_PAGE_CIRCLE_TRANSITION = (
    QML_ROOT
    / "controls"
    / "feedback"
    / "_internal"
    / "QMLPageCircleTransition.qml"
)
QML_PAGE_CIRCLE_FRAME = QML_PAGE_CIRCLE_TRANSITION.with_name(
    "QMLPageCircleFrame.qml"
)
QML_PAGE_CIRCLE_SHADER = (
    QML_ROOT / "shaders" / "qml_page_circle_transition.frag"
)
QML_PAGE_CIRCLE_SHADER_BINARY = QML_PAGE_CIRCLE_SHADER.with_suffix(".frag.qsb")
SPLASH_SCREEN = (
    QML_ROOT / "controls" / "feedback" / "SplashScreen" / "SplashScreen.qml"
)
RING_CONSUMERS = (
    LOADING_OVERLAY,
    QML_PAGE,
    QML_ROOT / "controls" / "buttons" / "Button" / "ButtonContent.qml",
    SPLASH_SCREEN,
    QML_ROOT / "controls" / "feedback" / "State" / "ResultState.qml",
    QML_ROOT / "controls" / "feedback" / "State" / "StateWidget.qml",
    QML_ROOT
    / "controls"
    / "feedback"
    / "Progress"
    / "_internal"
    / "ProgressRingImpl.qml",
)
NON_PROGRESS_ARC_SOURCES = {
    "_internal/ContentFrame.qml",
    "controls/data/Chart/_internal/BoxplotChartCanvas.qml",
    "controls/data/Chart/_internal/PieChartContent.qml",
    "controls/data/Chart/_internal/RadarChartContent.qml",
    "controls/data/Chart/_internal/ScatterChartContent.qml",
    "controls/data/CircularGauge.qml",
    "controls/inputs/_internal/ImageCropperContent.qml",
}
SCENE_URL = QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "progress-ring-reuse.qml"))
SCENE_SOURCE = b"""
import QtQuick
import PrismQML

Item {
    readonly property int pulseStyle: Enums.progress.indeterminate_style_pulse
    readonly property int fixedArcStyle: Enums.progress.indeterminate_style_fixed_arc
    readonly property int orbitDotStyle: Enums.progress.indeterminate_style_orbit_dot

    width: 800
    height: 600

    Button {
        objectName: "progressButton"
        width: 180
        height: 40
        text: "Working"
        feature: Enums.button.feature_progress_ring
        progress: 0.4
    }

    Progress {
        objectName: "unifiedProgress"
        x: 200
        type: Enums.progress.type_ring
        value: 35
    }

    ProgressRing {
        objectName: "blockingProgressRing"
        x: 420
        width: 48
        height: 48
        indeterminate: true
    }

    ResultState {
        objectName: "resultState"
        y: 80
        state: "loading"
    }

    StateWidget {
        objectName: "stateWidget"
        x: 320
        y: 80
        stateType: Enums.state.type_result
        severity: "loading"
    }

    SplashScreen {
        objectName: "splashScreen"
        showTitleBar: false
        enableShadow: false
    }
}
"""
GUI_THREAD_RING_PROBE_SOURCE = textwrap.dedent(
    '''
    import os
    import sys
    import time
    from pathlib import Path

    from scripts.test_process import prepare_automated_test_process

    prepare_automated_test_process()

    from PySide6.QtCore import QEventLoop, Qt, QTimer, QUrl
    from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
    from PySide6.QtWidgets import QApplication
    from prismqml import register_types


    def pump(milliseconds):
        loop = QEventLoop()
        QTimer.singleShot(milliseconds, loop.quit)
        loop.exec()


    root_dir = Path.cwd()
    app = QApplication(sys.argv)
    engine = QQmlApplicationEngine()
    engine.addImportPath(str(root_dir / "prismqml"))
    register_types(engine)
    component = QQmlComponent(engine)
    style_name = sys.argv[1]
    scene_source = b"""
        import QtQuick
        import PrismQML

        Window {
            width: 320
            height: 240
            visible: true

            ProgressRing {
                anchors.centerIn: parent
                width: 48
                height: 48
                indeterminate: true
                indeterminateStyle: Enums.progress.__STYLE__
            }
        }
        """.replace(b"__STYLE__", style_name.encode("ascii"))
    component.setData(
        scene_source,
        QUrl("inline:gui-thread-progress-ring-probe.qml"),
    )
    for _ in range(100):
        if component.status() != QQmlComponent.Status.Loading:
            break
        pump(10)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    window = component.create(engine.rootContext())
    assert window is not None, [error.toString() for error in component.errors()]

    frame_times = []
    window.frameSwapped.connect(
        lambda: frame_times.append(time.perf_counter()),
        Qt.ConnectionType.DirectConnection,
    )
    pump(250)
    frame_times.clear()

    block_started = time.perf_counter()
    time.sleep(0.5)
    block_finished = time.perf_counter()
    blocked_frames = [
        timestamp
        for timestamp in frame_times
        if block_started <= timestamp <= block_finished
    ]
    assert len(blocked_frames) < 5, blocked_frames
    sys.stdout.write(f"BLOCKED_FRAMES={len(blocked_frames)}\\n")
    sys.stdout.flush()
    os._exit(0)
    '''
)


def _pump(milliseconds: int = 20) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _create_scene():
    engine = QQmlApplicationEngine()
    warnings = []
    engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors)
    )
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE_SOURCE, SCENE_URL)
    for _ in range(50):
        if component.status() != QQmlComponent.Status.Loading:
            break
        _pump()
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    root = component.create(engine.rootContext())
    assert root is not None, [error.toString() for error in component.errors()]
    _pump()
    assert warnings == []
    return engine, component, root


def _standard_progress_rings(item: QObject) -> list[QObject]:
    return [
        child
        for child in item.findChildren(QObject)
        if child.metaObject().className().startswith("ProgressRing_")
    ]


def test_ring_consumers_delegate_to_canonical_progress_ring():
    forbidden = (
        "Canvas {",
        "RotationAnimation on rotation",
        "RotationAnimator on rotation",
        "BusyIndicator {",
    )
    for source_path in RING_CONSUMERS:
        source = source_path.read_text(encoding="utf-8")
        assert "ProgressRing {" in source, source_path
        for marker in forbidden:
            assert marker not in source, (source_path, marker)


def test_lazy_pages_use_one_circle_without_close_ripple_layers():
    """真实懒加载页面使用单层圆形遮罩，不复用窗口关闭涟漪。"""
    helper_source = LAZY_LOADING_HELPER.read_text(encoding="utf-8")
    overlay_source = LAZY_OVERLAY.read_text(encoding="utf-8")
    assert "LazyLoadingOverlay {" in helper_source
    assert "QMLPage {" in overlay_source
    assert "backgroundColor: Enums.transparent" in overlay_source
    assert "required property var pageTransition" in helper_source
    assert "pageTransition.collapse(currentLoader)" in helper_source
    assert "pageTransition.expand(targetLoader)" in helper_source
    assert "loadingOverlay.finish()" in helper_source
    assert "CloseRipple" not in helper_source

    stacked_source = STACKED_WIDGET.read_text(encoding="utf-8")
    assert "PageTransition {" in stacked_source
    assert "property int lazyAnimationType: Enums.lazyAnimation.lazy_circle" in stacked_source
    assert "animationType: control.lazyAnimationType" in stacked_source
    assert "LazyPageCircleTransition {" not in stacked_source
    assert 'objectName: "lazyPageCircleTransition"' in stacked_source

    page_source = QML_PAGE.read_text(encoding="utf-8")
    assert "indeterminateStyle: Enums.progress.indeterminate_style_fixed_arc" in page_source
    assert "spinDuration: Enums.duration.scroll" in page_source
    assert "trackColorLight: Enums.transparent" in page_source
    assert "trackColorDark: Enums.transparent" in page_source
    assert "Column {" in page_source
    assert "spacing: Enums.spacing.xl" in page_source
    assert "anchors.horizontalCenter: parent.horizontalCenter" in page_source
    assert "function finish()" in page_source
    assert "signal finished()" in page_source
    assert "QMLPageCircleTransition" not in page_source
    assert "ShaderEffectSource" not in page_source
    assert "CloseRipple" not in page_source

    lazy_transition_source = LAZY_PAGE_CIRCLE_TRANSITION.read_text(encoding="utf-8")
    transition_source = QML_PAGE_CIRCLE_TRANSITION.read_text(encoding="utf-8")
    frame_source = QML_PAGE_CIRCLE_FRAME.read_text(encoding="utf-8")
    shader_source = QML_PAGE_CIRCLE_SHADER.read_text(encoding="utf-8")
    assert 'objectName: "lazyPageCircleOverlayWindow"' in lazy_transition_source
    assert 'objectName: "lazyPageFrozenFrame"' in lazy_transition_source
    assert "source: frozenFrame" in lazy_transition_source
    assert "width: transition._dissolving ? Enums.border.thin" in lazy_transition_source
    assert "opacity: transition._sourceItem" in lazy_transition_source
    assert "scale: transition._sourceItem" in lazy_transition_source
    assert "ShaderEffectSource" not in lazy_transition_source
    assert "transition._beginPageLayerTransition(collapsing)" in lazy_transition_source
    assert "sourceItem.layer.effect = pageLayerEffect" in lazy_transition_source
    assert "sourceItem.layer.enabled = true" in lazy_transition_source
    assert "transition._restorePageLayer()" in lazy_transition_source
    assert "if (overlayWindow) overlayWindow.visible = false" in lazy_transition_source
    assert "if (frozenFrame) transition._releaseSnapshot()" in lazy_transition_source
    assert "transition._captureItem.grabToImage" in lazy_transition_source
    assert "FeedbackInternal.QMLPageCircleTransition" in lazy_transition_source
    assert "FeedbackInternal.QMLPageCircleFrame" in lazy_transition_source
    assert "transition._sourceItem.visible = true" in lazy_transition_source
    assert "property bool _hasLoaderItem" in lazy_transition_source
    assert "signal expandStarted()" in lazy_transition_source
    assert "radiusTransition.prepare(transition._captureCollapsing)" in lazy_transition_source
    assert "target: transition._hostWindow" in lazy_transition_source
    assert "transition._mainFramePending = true" in lazy_transition_source
    assert "Easing.InOutQuad" in transition_source
    assert "Easing.OutQuint" in transition_source
    assert "from: transition._collapsing" in transition_source
    assert "to: transition._collapsing" in transition_source
    assert "qml_page_circle_transition.frag.qsb" in frame_source
    assert shader_source.count("smoothstep(") == 2
    assert "float apertureRadius" in shader_source
    assert "float maskAlpha" in shader_source
    assert "property real borderWidthPixels" in frame_source
    assert "Enums.splashScreenMetrics.progressRingBorderWidth" in frame_source
    assert "property color borderColor" in frame_source
    assert "borderColor.rgb" in shader_source
    assert "float borderAlpha" in shader_source
    assert "wave" not in shader_source.lower()
    assert "refraction" not in shader_source.lower()
    assert QML_PAGE_CIRCLE_SHADER_BINARY.stat().st_size > 0
    assert "CloseRipple" not in transition_source
    assert "CloseRipple" not in frame_source
    assert "CloseRipple" not in lazy_transition_source

    splash_source = SPLASH_SCREEN.read_text(encoding="utf-8")
    assert "indeterminateStyle: Enums.progress.indeterminate_style_orbit_dot" in splash_source
    assert "spinDuration: Enums.duration.splashProgressSpin" in splash_source

    overlay_source = LOADING_OVERLAY.read_text(encoding="utf-8")
    assert "indeterminateStyle: Enums.progress.indeterminate_style_fixed_arc" in overlay_source
    assert "spinDuration: Enums.duration.scroll" in overlay_source


def test_all_non_progress_arc_painters_remain_explicitly_classified():
    arc_sources = {
        path.relative_to(QML_ROOT).as_posix()
        for path in QML_ROOT.rglob("*.qml")
        if "ctx.arc(" in path.read_text(encoding="utf-8") and path != CANONICAL_RING
    }
    assert arc_sources == NON_PROGRESS_ARC_SOURCES


def test_no_qt_busy_indicator_or_extra_rotating_ring_remains():
    sources = {
        path.relative_to(QML_ROOT).as_posix(): path.read_text(encoding="utf-8")
        for path in QML_ROOT.rglob("*.qml")
    }
    assert not {
        path
        for path, source in sources.items()
        if re.search(r"\bBusyIndicator\s*\{", source)
    }
    rotating_sources = {
        path
        for path, source in sources.items()
        if re.search(r"Rotation(?:Animation|Animator)\s+on\s+rotation", source)
    }
    assert rotating_sources == {
        "controls/feedback/Confetti.qml",
        "controls/feedback/Progress/_internal/IndeterminateArcImpl.qml",
    }


def test_progress_ring_repaint_handlers_do_not_allocate_connections(qapp):
    """Direct handlers preserve repainting without QQmlConnections. 直接处理器避免额外对象。"""
    source = CANONICAL_RING.read_text(encoding="utf-8")
    assert "onTrackColorChanged: _requestCanvasPaint()" in source
    assert "onProgressColorChanged: _requestCanvasPaint()" in source
    assert "Connections {" not in source

    engine, component, root = _create_scene()
    try:
        ring = root.findChild(QQuickItem, "blockingProgressRing")
        assert ring is not None
        assert not {
            child.metaObject().className()
            for child in ring.findChildren(QObject)
            if child.metaObject().className() == "QQmlConnections"
        }
    finally:
        root.deleteLater()
        del component
        engine.deleteLater()
        _pump(1)


def test_progress_ring_creates_only_the_active_visual_branch(qapp):
    engine, component, root = _create_scene()
    try:
        ring = root.findChild(QQuickItem, "blockingProgressRing")
        assert ring is not None

        def child(name):
            return ring.findChild(QObject, name)

        # Pulse is the default indeterminate style: only the Shape branch exists.
        assert child("progressRingCanvas") is None
        assert child("progressRingSpinningArc") is not None
        assert child("progressRingOrbitingDot") is None

        ring.setProperty("indeterminateStyle", root.property("fixedArcStyle"))
        _pump(1)
        assert child("progressRingSpinningArc") is not None
        assert child("progressRingOrbitingDot") is None

        ring.setProperty("indeterminateStyle", root.property("orbitDotStyle"))
        _pump(1)
        assert child("progressRingSpinningArc") is None
        assert child("progressRingOrbitingDot") is not None

        ring.setProperty("indeterminate", False)
        _pump(1)
        assert child("progressRingCanvas") is not None
        assert child("progressRingIndeterminateArc") is None

        ring.setProperty("indeterminate", True)
        ring.setProperty("indeterminateStyle", root.property("pulseStyle"))
        _pump(1)
        assert child("progressRingCanvas") is None
        assert child("progressRingSpinningArc") is not None
        assert child("progressRingOrbitingDot") is None
    finally:
        root.deleteLater()
        del component
        engine.deleteLater()
        _pump(1)


def test_progress_ring_visibility_preserves_the_active_visual_branch(qapp):
    engine, component, root = _create_scene()
    try:
        ring = root.findChild(QQuickItem, "blockingProgressRing")
        assert ring is not None
        arc = ring.findChild(QObject, "progressRingIndeterminateArc")
        assert arc is not None
        assert arc.property("running") is True

        ring.setVisible(False)
        _pump(1)
        assert ring.findChild(QObject, "progressRingIndeterminateArc") is arc
        assert arc.property("running") is False

        ring.setVisible(True)
        _pump(1)
        assert ring.findChild(QObject, "progressRingIndeterminateArc") is arc
        assert arc.property("running") is True
    finally:
        root.deleteLater()
        del component
        engine.deleteLater()
        _pump(1)


def test_indeterminate_ring_spin_uses_gui_thread_animation():
    """旋转必须留在 GUI 线程：渲染线程 Animator 会把同窗其他动画压到半刷新率。"""
    source = INDETERMINATE_ARC.read_text(encoding="utf-8")
    assert "RotationAnimator" not in source
    assert source.count("RotationAnimation on rotation") == 2


def test_indeterminate_ring_spin_stops_when_gui_thread_is_blocked():
    """环旋转走 GUI 动画驱动：GUI 阻塞时不再由渲染线程独立出帧。"""
    env = os.environ.copy()
    env.update(
        {
            "QSG_RENDER_LOOP": "threaded",
            "QSG_RHI_BACKEND": "software",
        }
    )
    styles = (
        "indeterminate_style_pulse",
        "indeterminate_style_fixed_arc",
        "indeterminate_style_orbit_dot",
    )
    for style_name in styles:
        result = subprocess.run(
            [sys.executable, "-c", GUI_THREAD_RING_PROBE_SOURCE, style_name],
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
            check=False,
        )
        output = result.stdout + result.stderr
        assert result.returncode == 0, (style_name, output)
        match = re.search(r"^BLOCKED_FRAMES=(\d+)$", output, re.MULTILINE)
        assert match is not None, (style_name, output)
        assert int(match.group(1)) < 5, (style_name, output)


def test_public_consumers_create_the_standard_ring_at_runtime(qapp):
    engine, component, root = _create_scene()
    try:
        for object_name in (
            "progressButton",
            "unifiedProgress",
            "resultState",
            "stateWidget",
            "splashScreen",
        ):
            consumer = root.findChild(QQuickItem, object_name)
            assert consumer is not None, object_name
            rings = _standard_progress_rings(consumer)
            assert len(rings) == 1, (
                object_name,
                [ring.metaObject().className() for ring in rings],
            )
    finally:
        root.deleteLater()
        del component
        engine.deleteLater()
        _pump(1)
