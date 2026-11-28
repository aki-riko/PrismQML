# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Mica reapply skip-by-readback contracts. 背板回读跳过重应用合同。

背景（2026-11-28 用户实测）：HDR 下点开聊天中心的群选择器会让整窗闪烁。
根因不是选择器本身，而是**主窗口重新激活**触发 Mica 重应用，而重应用会把
整窗底色从「半透明云母」翻成「不透明实色」再翻回来（16ms + 180ms 两次）。
DWM 在这些事件里通常根本没丢背板，所以先用一次只读回读确认，确认了就整体跳过。

本文件锁定三件事：
  1. 回读方法存在、只读、且失败时返回 -1（不得被当成"背板不对"）；
  2. 回读返回 Mica → 不写任何 DWM 属性、不关透明兜底、不启动兜底定时器；
  3. 回读返回非 Mica 或不可用 → 完全退回原有重应用行为（真丢背板时必须照旧恢复）。
"""

from __future__ import annotations

import ctypes

import pytest

from prismqml.python.window import mica_window


class _FakeWindow:
    def __init__(self, handle=0x1234, error=None):
        self.handle = handle
        self.error = error

    def winId(self):
        if self.error is not None:
            raise self.error
        return self.handle


class _FakeDwm:
    """同时充当 DwmSetWindowAttribute 与 DwmGetWindowAttribute。"""

    def __init__(self, results=None, readback=None, errors=None):
        self.results = results or {}
        self.readback = readback
        self.errors = errors or {}
        self.calls = []

    def __call__(self, hwnd, attribute, value_pointer, value_size):
        if self.readback is not None and attribute == mica_window.DWMWA_SYSTEMBACKDROP_TYPE:
            # 回读路径：把 readback 写进调用方缓冲区并记录
            if isinstance(self.readback, Exception):
                raise self.readback
            if self.readback is not None:
                target = ctypes.cast(value_pointer, ctypes.POINTER(ctypes.c_int))
                target.contents.value = self.readback
            self.calls.append((hwnd, attribute, "read", value_size))
            return self.results.get("read_hresult", 0)
        value = ctypes.cast(value_pointer, ctypes.POINTER(ctypes.c_int)).contents.value
        self.calls.append((hwnd, attribute, value, value_size))
        error = self.errors.get(attribute)
        if error is not None:
            raise error
        return self.results.get(attribute, 0)


def _manager(dwm, *, readback=None, build=mica_window.WIN11_BACKDROP_BUILD_THRESHOLD):
    """构造一个管理器，set/get 各自挂到对应假实现上。"""
    manager = mica_window.MicaManager()
    manager._is_win11 = True
    manager._is_mica_supported = build >= mica_window.WIN11_BACKDROP_BUILD_THRESHOLD
    manager._windows_build = build
    setter = _FakeDwm()
    getter = _FakeDwm(readback=readback) if readback is not None else None
    manager._dwm_set_attr = setter
    manager._dwm_get_attr = getter
    manager._current_hwnd = None
    manager._current_window = None
    manager._mica_enabled = False
    manager._setter_probe = setter
    manager._getter_probe = getter
    del dwm
    return manager


# ==================== 回读方法本身 ====================


def test_read_backdrop_type_returns_committed_value(qapp):
    """回读到多少就返回多少。"""
    del qapp
    manager = _manager(None, readback=mica_window.DWM_BACKDROP_MICA)

    assert manager.readBackdropType(_FakeWindow()) == mica_window.DWM_BACKDROP_MICA
    assert manager.readBackdropType(_FakeWindow()) != mica_window.DWM_BACKDROP_NONE


def test_read_backdrop_type_is_read_only(qapp):
    """回读绝不写 DWM（不得产生任何 set 调用）。"""
    del qapp
    manager = _manager(None, readback=mica_window.DWM_BACKDROP_MICA)

    manager.readBackdropType(_FakeWindow())

    assert manager._setter_probe.calls == [], "回读不允许写 DWM"
    assert manager._mica_enabled is False


def test_read_backdrop_type_returns_minus_one_when_unavailable(qapp):
    """取不到时必须是 -1（状态不明），绝不能伪装成"背板不对"。"""
    del qapp
    manager = _manager(None, readback=None)
    manager._dwm_get_attr = None

    assert manager.readBackdropType(_FakeWindow()) == -1
    assert manager.readBackdropType(None) == -1
    assert manager.readBackdropType(_FakeWindow(handle=0)) == -1


def test_read_backdrop_type_returns_minus_one_on_failed_hresult(qapp):
    """HRESULT 失败同样是状态不明。"""
    del qapp
    manager = _manager(None, readback=mica_window.DWM_BACKDROP_MICA)
    manager._getter_probe.results["read_hresult"] = -1

    assert manager.readBackdropType(_FakeWindow()) == -1


@pytest.mark.parametrize("error", [OSError("dwm"), ValueError("bad"), TypeError("dead")])
def test_read_backdrop_type_survives_exceptions(qapp, error):
    """回读异常不得冒泡（它是守卫，不是业务动作）。"""
    del qapp
    manager = _manager(None, readback=error)

    assert manager.readBackdropType(_FakeWindow()) == -1


def test_read_backdrop_type_unsupported_build_returns_minus_one(qapp):
    """不支持背板的系统版本直接 -1，不发生任何 DWM 调用。"""
    del qapp
    manager = _manager(
        None, readback=mica_window.DWM_BACKDROP_MICA,
        build=mica_window.WIN11_BACKDROP_BUILD_THRESHOLD - 1,
    )

    assert manager.readBackdropType(_FakeWindow()) == -1
    assert manager._getter_probe.calls == []


# ==================== QML 侧跳过门禁（源码合同） ====================


def _qml_root():
    from pathlib import Path

    # mica_window.py 位于 prismqml/python/window/ → parents[2] 才是 prismqml 包根
    # mica_window.py lives in prismqml/python/window/ → parents[2] is the prismqml package root
    return Path(mica_window.__file__).resolve().parents[2] / "PrismQML"


def _mica_js_source() -> str:
    return (_qml_root() / "_internal" / "NavigationWindowMica.js").read_text(
        encoding="utf-8"
    )


def test_schedule_reapply_reads_backdrop_before_touching_fallback():
    """跳过判定必须发生在关掉透明兜底之前。

    顺序错了等于白改：先翻成实色再判断，闪烁照旧发生。
    """
    source = _mica_js_source()
    skip_at = source.index("if (backdropStillApplied(")
    fallback_at = source.index("window._micaBackdropReady = false", skip_at)
    assert skip_at < fallback_at, "回读跳过必须早于透明兜底复位"


def test_schedule_reapply_skips_timers_when_backdrop_survives():
    """确认背板仍在时，两个重应用定时器都不许启动。"""
    source = _mica_js_source()
    skip_block_at = source.index("backdropStillApplied(window, manager, micaBackdrop)")
    restart_at = source.index("reapplyTimer.restart()", skip_block_at)
    assert skip_block_at < restart_at


def test_backdrop_guard_requires_live_manager_method():
    """manager 缺失或没有回读方法时必须**不跳过**（照旧重应用）。"""
    source = _mica_js_source()
    assert "typeof manager.readBackdropType !== \"function\"" in source
    assert "return false" in source


def test_backdrop_guard_passes_window_directly():
    """回读必须直接传 window，不得写 window.window。

    2026-11-28 真实窗口验收抓到的回归：`window` 参数本身就是 Window 对象
    （与 apply() 里 setMicaEffect(window, ...) 同一个），而 Window 没有 `.window`
    属性 → 取到 undefined → QML 拒绝该调用 → 回读永远失败 → 跳过门禁形同不存在。
    单测只读源码是发现不了这条的，所以这里把它钉死在源码合同上。
    """
    source = _mica_js_source()
    assert "manager.readBackdropType(window)" in source
    assert "readBackdropType(window.window)" not in source


def test_navigation_window_core_passes_mica_token_not_literal():
    """调用点必须传 Enums.backdrop.mica，不得写死 2。"""
    core = (_qml_root() / "NavigationWindowCore.qml").read_text(encoding="utf-8")
    call_line = next(
        line for line in core.splitlines() if "_scheduleMicaReapply(reason)" in line
    )
    assert "Enums.backdrop.mica" in call_line
    assert "NavigationWindowMica.scheduleReapply(window, reason, MicaManager" in call_line
