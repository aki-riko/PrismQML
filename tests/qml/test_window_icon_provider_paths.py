# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""WindowIcon SVG provider path transport regressions. SVG 路径传输回归。"""

from __future__ import annotations

import threading
import time
from pathlib import Path
from urllib.parse import quote

import pytest
import shiboken6
from PySide6.QtCore import (
    QCoreApplication,
    QEvent,
    QEventLoop,
    QObject,
    QSize,
    QTimer,
    QUrl,
)
from PySide6.QtGui import QImage
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickImageProvider

from prismqml.python.core._icon_path import resolve_provider_path
from prismqml import register_types
from prismqml.python.providers.svg_provider import SvgImageProvider


ROOT = Path(__file__).resolve().parents[2]
WINDOW_ICON = ROOT / "prismqml" / "PrismQML" / "_internal" / "WindowIcon.qml"
SVG_CONTENT = """<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">
<rect width="8" height="8" fill="#d02040"/>
</svg>
"""


class _CapturingProvider(QQuickImageProvider):
    """Capture the real QML provider id with a stable image. 捕获真实 provider id。"""

    def __init__(self, records: list[str]):
        super().__init__(QQuickImageProvider.ImageType.Image)
        self._records = records
        self._request_count = 0
        self._in_flight = 0
        self._in_flight_lock = threading.Lock()

    def requestImage(self, provider_id, size, requested_size):
        """Record one asynchronous provider request. 记录异步请求。"""
        with self._in_flight_lock:
            self._request_count += 1
            self._in_flight += 1
        try:
            self._records.append(provider_id)
            image = QImage(2, 2, QImage.Format.Format_ARGB32)
            image.fill(0xFFFFFFFF)
            return image
        finally:
            with self._in_flight_lock:
                self._in_flight -= 1

    def settled(self) -> bool:
        """Whether at least one request ran and none is executing now. 请求已执行且当前无执行。"""
        with self._in_flight_lock:
            return self._request_count > 0 and self._in_flight == 0


def _wait_component(component: QQmlComponent) -> None:
    """Wait for direct-file QML compilation. 等待 QML 编译。"""
    if component.status() != QQmlComponent.Status.Loading:
        return
    # Keep waiting for the whole budget instead of a single 3s window. A loaded runner
    # can take longer than 3s to finish compiling this file, and the old single-shot
    # quit returned while the component was still Loading, so the caller's
    # ``status == Ready`` assertion failed for a machine-speed reason rather than a
    # real regression. The deadline is now an actual upper bound, not a one-shot wait.
    # 在整个预算内持续等待, 而不是只等一次 3 秒窗口。负载高的机器编译该文件可能超过 3 秒,
    # 旧的单次 quit 会在组件仍为 Loading 时返回, 于是调用方的 ``status == Ready`` 断言
    # 因机器速度而非真实回归失败。现在该截止时间才是真正的上限, 而不是一次性等待。
    deadline = time.monotonic() + 20.0
    while (
        component.status() == QQmlComponent.Status.Loading
        and time.monotonic() < deadline
    ):
        loop = QEventLoop()
        component.statusChanged.connect(lambda _status: loop.quit())
        QTimer.singleShot(500, loop.quit)
        loop.exec()



def _source_for(path: Path, source_kind: str) -> str:
    """Build raw path or fully encoded file URL input. 构造两类真实输入。"""
    if source_kind == "raw_path":
        return str(path)
    return QUrl.fromLocalFile(str(path)).toString(QUrl.FullyEncoded)


def _dispose_scene(qapp, engine, component, root, provider) -> None:
    """Dispose QML objects in dependency order. 按依赖顺序销毁 QML 对象。

    Each step is guarded with ``shiboken6.isValid``: a deferred timer inside WindowIcon
    can fire between two ``processEvents`` calls and free a wrapper, and touching an
    invalid PySide wrapper is what produced the 0xC0000005 crash and the silient 900s
    hang seen in serial-runtime-11. Guards turn those into plain skipping.
    每一步都用 ``shiboken6.isValid`` 守卫: WindowIcon 内的延迟计时器可能在两次
    ``processEvents`` 之间触发并释放某个包装对象, 而触碰失效的 PySide 包装对象正是
    serial-runtime-11 中 0xC0000005 崩溃与 900 秒静默卡死的成因。守卫把它们变成普通跳过。

    Clearing ``source`` cancels an in-flight provider request synchronously inside Qt's
    pixmap cache, so wait for the provider to go idle first; serial-runtime-11 hung on
    that cancellation while the loader thread was still inside Python requestImage.
    清空 source 会在 Qt pixmap 缓存里同步取消仍在执行的 provider 请求, 因此先等 provider
    空闲; serial-runtime-11 正是在加载线程仍处于 Python requestImage 时取消了它而卡死。
    """
    if shiboken6.isValid(provider):
        _wait_for(provider.settled, 2000)
    if shiboken6.isValid(root):
        root.setProperty("source", "")
    _flush(qapp)
    if shiboken6.isValid(root):
        root.deleteLater()
    if shiboken6.isValid(component):
        component.deleteLater()
    if shiboken6.isValid(engine):
        engine.collectGarbage()
        engine.clearComponentCache()
        engine.deleteLater()
    _flush(qapp)
    assert not shiboken6.isValid(provider)


def _flush(qapp) -> None:
    """Deliver deferred deletes without running the event loop. 投递延迟删除且不跑事件循环。

    ``processEvents()`` alone can start a QML timer that owns the next object we are
    about to delete, so the deferred deletes are posted explicitly first.
    仅靠 ``processEvents()`` 会启动拥有下一个待删对象的 QML 计时器, 因此先显式投递
    延迟删除。
    """
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    qapp.processEvents()


def _wait_for(predicate, timeout_ms: int = 500) -> bool:
    """Wait for a QML state transition. 等待 QML 状态转换。"""
    if predicate():
        return True
    loop = QEventLoop()
    poll = QTimer()
    poll.setInterval(1)
    poll.timeout.connect(lambda: loop.quit() if predicate() else None)
    poll.start()
    QTimer.singleShot(timeout_ms, loop.quit)
    loop.exec()
    return predicate()


def _window_icon_request(qapp, source: str) -> tuple[str, str]:
    """Run WindowIcon with synchronous child Images. 执行真实 WindowIcon 传输。"""
    records: list[str] = []
    engine = QQmlApplicationEngine()
    register_types(engine)
    capture_provider = _CapturingProvider(records)
    engine.addImageProvider("svg", capture_provider)
    component = QQmlComponent(engine, QUrl.fromLocalFile(str(WINDOW_ICON)))
    _wait_component(component)
    assert component.status() == QQmlComponent.Status.Ready, component.errorString()
    root = component.create()
    assert root is not None
    try:
        for child in root.findChildren(QObject):
            if child.metaObject().indexOfProperty("asynchronous") >= 0:
                child.setProperty("asynchronous", False)
        root.setProperty("colored", True)
        root.setProperty("source", source)
        qapp.processEvents()
        assert records
        return root.property("_svgSource"), records[-1]
    finally:
        _dispose_scene(qapp, engine, component, root, capture_provider)


@pytest.mark.parametrize("source_kind", ["raw_path", "file_url"])
def test_window_icon_renders_reserved_character_svg(
    qapp,
    tmp_path: Path,
    source_kind: str,
) -> None:
    """WindowIcon must render a real path after one URL decode. 只解码一次。"""
    svg_path = tmp_path / "图 标#百分%23.svg"
    svg_path.write_text(SVG_CONTENT, encoding="utf-8")
    source = _source_for(svg_path, source_kind)
    svg_source, provider_id = _window_icon_request(qapp, source)
    assert "%23" in provider_id and "%2523" in provider_id
    if source_kind == "file_url":
        assert svg_source.startswith("image://svg/file:///")
    else:
        expected = quote(source.replace("\\", "/"), safe="")
        assert svg_source == "image://svg/" + expected
    rendered = SvgImageProvider().requestImage(
        provider_id, QSize(), QSize(16, 16)
    )
    assert not rendered.isNull()


def test_window_icon_provider_id_encodes_literal_pipe(qapp, tmp_path: Path) -> None:
    """QML must preserve a literal pipe as one encoded provider layer. 保留竖线。"""
    icon_path = tmp_path / "A|B.svg"
    source = str(icon_path).replace("\\", "/")
    svg_source, provider_id = _window_icon_request(qapp, source)
    encoded_source = quote(source, safe="")
    assert svg_source == "image://svg/" + encoded_source
    assert provider_id == encoded_source
    assert resolve_provider_path(provider_id).replace("\\", "/") == source


def test_window_icon_deferred_load_timer_preserves_state_contract(
    qapp, tmp_path: Path
) -> None:
    """WindowIcon commits deferred source only after its timer. WindowIcon 延迟提交合同。"""
    records: list[str] = []
    engine = QQmlApplicationEngine()
    register_types(engine)
    capture_provider = _CapturingProvider(records)
    engine.addImageProvider("svg", capture_provider)
    component = QQmlComponent(engine, QUrl.fromLocalFile(str(WINDOW_ICON)))
    _wait_component(component)
    assert component.status() == QQmlComponent.Status.Ready, component.errorString()
    root = component.create()
    assert root is not None
    try:
        timer = root.findChild(QObject, "windowIconDeferredLoadTimer")
        assert timer is not None
        assert timer.parent() is root
        assert timer.property("host") is root
        assert root.property("_deferredLoadReady") is True
        assert timer.property("running") is False

        icon_path = tmp_path / "deferred.svg"
        icon_path.write_text(SVG_CONTENT, encoding="utf-8")
        root.setProperty("deferLoad", True)
        root.setProperty("source", str(icon_path))
        assert root.property("_deferredLoadReady") is False
        assert timer.property("running") is True
        assert _wait_for(lambda: root.property("_deferredLoadReady") is True)
        assert timer.property("running") is False
    finally:
        _dispose_scene(qapp, engine, component, root, capture_provider)
