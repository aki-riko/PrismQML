# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Content frame leading backdrop inset contracts. 内容框左侧背板让位合同。

A page may declare ``prismqmlLeadingBackdropInset`` to let the window Mica show
behind its leading strip (for example an in-page secondary navigation rail).
The frame surface steps aside only while Mica is really transparent; pages
that declare nothing, or windows without Mica, keep the exact old geometry.
页面可声明 ``prismqmlLeadingBackdropInset``，让窗口云母透到其左侧条带后方
（例如页内第二列导航）。仅在云母真正透明时内容框表面才让位；未声明的页面、
无云母的窗口保持原有几何不变。
"""

from PySide6.QtCore import (
    QCoreApplication,
    QEvent,
    QEventLoop,
    QObject,
    Property,
    QTimer,
    QUrl,
    Slot,
)
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow

import prismqml.python.window as window_module
from prismqml import Skin, Theme, register_types, setSkin, setTheme
from windows_split_conventions_shared import INTERNAL_PATH, ROOT

SCENE_URL = QUrl.fromLocalFile(str(INTERNAL_PATH / "content-frame-leading-inset.qml"))
PAGE_INSET = 48


class _FakeNativeWindow(QObject):
    @Slot(QObject, result=bool)
    def finalizeAttach(self, _window):
        return True

    @Slot(QObject, result=bool)
    def detach(self, _window):
        return True


class _MicaManager(QObject):
    def __init__(self, supported: bool):
        super().__init__()
        self._supported = supported

    @Property(bool, constant=True)
    def isMicaSupported(self) -> bool:
        return self._supported

    @Slot(QObject, bool, bool, result=bool)
    def setMicaEffect(self, _window, _enabled, _dark) -> bool:
        return True

    @Slot(QObject, bool, result=bool)
    def setWindowCorner(self, _window, _rounded) -> bool:
        return True


def _scene(shell: str, extra: str = "") -> bytes:
    return f"""
import QtQuick
import PrismQML
import "." as Internal

Internal.{shell} {{
    width: 760
    height: 540
    visible: true
    splashEnabled: false
    micaEnabled: true
    shadowMode: Enums.windowShadow.mode_none
    readonly property color contentBorderColorProbe: Enums.stateColor.contentBorder
    {extra}

    Item {{
        objectName: "plainPage"
    }}

    Item {{
        objectName: "insetPage"
        property real prismqmlLeadingBackdropInset: {PAGE_INSET}
    }}

    Item {{
        objectName: "wrappedPageHost"
        Item {{
            objectName: "wrappedPage"
            property real prismqmlLeadingBackdropInset: {PAGE_INSET}
        }}
    }}

    Item {{
        objectName: "invalidPage"
        property real prismqmlLeadingBackdropInset: -10
    }}
}}
""".encode("utf-8")


def _pump(milliseconds: int = 20) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _wait_for(predicate, timeout_ms: int = 2400) -> bool:
    elapsed = 0
    while elapsed < timeout_ms:
        if predicate():
            return True
        _pump()
        elapsed += 20
    return predicate()


def _create(monkeypatch, source: bytes, mica_supported: bool):
    engine = QQmlApplicationEngine()
    native_window = _FakeNativeWindow(engine)
    monkeypatch.setattr(window_module, "get_native_window_hook", lambda: native_window)
    warnings: list[str] = []
    engine.warnings.connect(lambda errors: warnings.extend(e.toString() for e in errors))
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(engine)
    mica = _MicaManager(mica_supported)
    engine.rootContext().setContextProperty("MicaManager", mica)
    component = QQmlComponent(engine)
    component.setData(source, SCENE_URL)
    assert component.status() == QQmlComponent.Status.Ready, [
        e.toString() for e in component.errors()
    ]
    window = component.create(engine.rootContext())
    assert isinstance(window, QQuickWindow), [e.toString() for e in component.errors()]
    assert _wait_for(lambda: window.property("stackedWidget") is not None)
    stack = window.property("stackedWidget")
    assert _wait_for(lambda: stack.property("count") == 4)
    return engine, component, window, warnings, mica


def _make_mica_transparent(window) -> None:
    """Drive the real native-hook path until the backdrop commits. 走真实路径直到背板提交。"""
    window.nativeHookReady.emit()
    assert _wait_for(lambda: window.property("_micaBackdropReady") is True)
    assert window.property("_micaTransparent") is True


def _dispose(engine, component, window) -> None:
    window.setVisible(False)
    window.deleteLater()
    component.deleteLater()
    engine.collectGarbage()
    engine.clearComponentCache()
    engine.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    _pump()


def _frame_layers(window):
    background = window.findChild(QQuickItem, "contentFrameBackground")
    border = window.findChild(QQuickItem, "contentFrameBorder")
    assert background is not None and border is not None
    return background, border


def _assert_leading_cap_and_corner(window, expected: float) -> None:
    """The outline must stay closed where the surface is cut by the seam.

    The canvas covers only the remaining surface, so its top border starts after
    the radius; without a cap the leading strip's top stays open and the rail
    reads as a separate floating piece. The cap walks the top edge straight to
    the frame's left edge, and the surface's leading top corner squares off so
    the fill, the border and the cap meet at one junction.
    表面被接缝切断处, 轮廓必须保持闭合。画布只覆盖剩余表面, 其顶边从圆角之后才
    开始; 没有段首时让位条带顶部一直豁着, 窄栏看起来是块独立的漂浮碎片。段首把
    顶边直线拉回内容框左边缘, 表面让位侧顶角同时方掉, 使填充、描边与段首在同一
    交界处汇合。
    """
    background, _border = _frame_layers(window)
    frame = background.parentItem()
    cap = window.findChild(QQuickItem, "contentFrameLeadingCap")
    assert cap is not None
    assert cap.parentItem() is frame
    corner = background.findChild(QQuickItem, "contentFrameLeadingCornerFill")
    assert corner is not None
    if expected <= 0:
        assert cap.isVisible() is False
        assert corner.isVisible() is False
        return
    assert cap.isVisible() is True
    assert cap.x() == 0
    assert cap.y() == 0
    # Spans the strip plus the radius the cap has to meet. 覆盖条带加上它要接上的圆角。
    assert cap.width() > expected
    assert cap.width() <= expected + frame.property("_effectiveRadius")
    # One border wide, in the content border ink the divider already carries.
    # 一个边框宽, 与竖线同用内容边框墨色。
    assert 0 < cap.height() <= expected
    probe_color = window.property("contentBorderColorProbe")
    assert probe_color is not None
    assert cap.property("color") == probe_color
    assert corner.isVisible() is True
    assert corner.width() == frame.property("_effectiveRadius")
    assert corner.height() == frame.property("_effectiveRadius")


def _select(window, index: int) -> None:
    window.setProperty("currentIndex", index)
    stack = window.property("stackedWidget")
    assert _wait_for(lambda: stack.property("_displayIndex") == index)


def _assert_inset(window, expected: float) -> None:
    background, border = _frame_layers(window)
    assert _wait_for(lambda: window.property("contentLeadingInset") == expected), (
        window.property("contentLeadingInset")
    )
    # The surface moves by exactly the declared width in frame coordinates. The
    # content area keeps its one-border offset, so the border lands on the last
    # column of the declared strip, just outside the remaining content, as before.
    # 表面在内容框坐标中恰好移动声明宽度；内容区保留一个边框宽度的偏移，
    # 因此描边落在声明条带最后一列，紧贴其余内容外侧，与原几何一致。
    assert background.x() == expected
    assert border.x() == expected
    frame = background.parentItem()
    assert background.width() == frame.width() - expected
    _assert_leading_divider(window, frame, expected)
    _assert_leading_cap_and_corner(window, expected)


def _assert_leading_divider(window, frame, expected: float) -> None:
    """The divider keeps the window-navigation edge while the surface steps aside.

    Moving the border with the surface used to drop the line between the window
    navigation and the in-page rail. The divider stays on the frame's original
    left edge, one border wide, in the content border colour, and only exists
    while something steps aside.
    让位时描边随表面右移，窗口导航与页内窄栏之间的分隔线会丢失。分隔线留在内容框
    原左边缘，宽度为一个边框、颜色为内容边框色，且只在让位时存在。
    """
    divider = window.findChild(QQuickItem, "contentFrameLeadingDivider")
    assert divider is not None
    assert divider.parentItem() is frame
    if expected <= 0:
        assert divider.isVisible() is False
        return
    assert divider.isVisible() is True
    assert divider.x() == 0
    assert divider.y() == 0
    assert divider.height() == frame.height()
    assert 0 < divider.width() <= expected
    border_color = window.property("contentBorderColorProbe")
    assert border_color is not None
    assert divider.property("color") == border_color


def _run_switch_contract(monkeypatch, shell: str, extra: str = "") -> None:
    setTheme(Theme.LIGHT)
    setSkin(Skin.FLUENT)
    engine, component, window, warnings, _mica = _create(
        monkeypatch, _scene(shell, extra), mica_supported=True
    )
    try:
        # Before the backdrop commits nothing steps aside. On Linux the native
        # startup helper may fire nativeHookReady on its own and commit the
        # backdrop before this check, so hold Mica off for the "not yet" state.
        # 背板提交前不让位。Linux 上原生启动助手可能自行发出 nativeHookReady 并
        # 抢先提交背板，因此在"尚未提交"阶段先关闭云母。
        window.setProperty("micaEnabled", False)
        _select(window, 1)
        _assert_inset(window, 0)

        window.setProperty("micaEnabled", True)
        _make_mica_transparent(window)
        _assert_inset(window, PAGE_INSET)

        # Pages without a declaration keep the old geometry. 未声明页保持原几何。
        _select(window, 0)
        _assert_inset(window, 0)

        # A page wrapped one level down (Python container, Loader) is still read.
        # 下一层包装的页面（Python 容器、Loader）同样可读到。
        _select(window, 2)
        _assert_inset(window, PAGE_INSET)

        # Invalid declarations never move the frame. 非法声明不移动内容框。
        _select(window, 3)
        _assert_inset(window, 0)

        # Turning Mica off drops the inset at once. 关闭云母立即取消让位。
        _select(window, 1)
        _assert_inset(window, PAGE_INSET)
        window.setProperty("micaEnabled", False)
        _assert_inset(window, 0)
        assert warnings == []
    finally:
        _dispose(engine, component, window)


def test_bar_window_steps_aside_only_for_declared_pages_under_mica(monkeypatch, qapp):
    _run_switch_contract(monkeypatch, "WindowsBar")


def test_split_window_steps_aside_only_for_declared_pages_under_mica(monkeypatch, qapp):
    _run_switch_contract(monkeypatch, "WindowsSplit")


def _set_mirrored(window, enabled: bool) -> None:
    from PySide6.QtCore import Q_ARG, QMetaObject, Qt

    assert QMetaObject.invokeMethod(
        window, "setMirrored", Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", enabled))


def test_leading_divider_mirrors_with_the_navigation_under_rtl(monkeypatch, qapp):
    """Under RTL the navigation sits on the right, so the divider must follow.

    The surface layers mirror through their anchors; a divider pinned to x=0
    stayed on the side away from the navigation.
    RTL 下导航位于右侧, 分隔线必须随之镜像。表面层经锚点镜像; 钉在 x=0 的分隔线
    会留在远离导航的一侧。
    """
    setTheme(Theme.LIGHT)
    setSkin(Skin.FLUENT)
    extra = """function setMirrored(enabled) {
        LayoutMirroring.enabled = enabled
        LayoutMirroring.childrenInherit = true
    }"""
    engine, component, window, warnings, _mica = _create(
        monkeypatch, _scene("WindowsSplit", extra), mica_supported=True
    )
    try:
        _make_mica_transparent(window)
        _select(window, 1)
        _assert_inset(window, PAGE_INSET)

        _set_mirrored(window, True)
        background, _border = _frame_layers(window)
        frame = background.parentItem()
        divider = window.findChild(QQuickItem, "contentFrameLeadingDivider")
        assert _wait_for(lambda: background.x() == 0)
        assert background.width() == frame.width() - PAGE_INSET
        assert divider.isVisible() is True
        assert divider.x() == frame.width() - divider.width()
        assert divider.height() == frame.height()

        # Leaving RTL restores the original left-edge geometry. 退出 RTL 恢复原左侧几何。
        _set_mirrored(window, False)
        _assert_inset(window, PAGE_INSET)
        assert warnings == []
    finally:
        _dispose(engine, component, window)


def test_no_mica_support_keeps_frame_in_place(monkeypatch, qapp):
    setTheme(Theme.LIGHT)
    setSkin(Skin.FLUENT)
    engine, component, window, warnings, _mica = _create(
        monkeypatch, _scene("WindowsBar"), mica_supported=False
    )
    try:
        window.nativeHookReady.emit()
        _select(window, 1)
        _pump(100)
        assert window.property("_micaTransparent") is False
        _assert_inset(window, 0)
        assert warnings == []
    finally:
        _dispose(engine, component, window)


def test_outlined_skin_keeps_frame_in_place(monkeypatch, qapp):
    setTheme(Theme.LIGHT)
    setSkin(Skin.FLUENT)
    engine, component, window, warnings, _mica = _create(
        monkeypatch, _scene("WindowsBar"), mica_supported=True
    )
    try:
        _make_mica_transparent(window)
        _select(window, 1)
        _assert_inset(window, PAGE_INSET)
        for skin in (Skin.VINTAGE_TICKET, Skin.NEOBRUTALISM):
            setSkin(skin)
            _assert_inset(window, 0)
            setSkin(Skin.FLUENT)
            _make_mica_transparent(window)
            _assert_inset(window, PAGE_INSET)
        assert warnings == []
    finally:
        setSkin(Skin.FLUENT)
        _dispose(engine, component, window)
