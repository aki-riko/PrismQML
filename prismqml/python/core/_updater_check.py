# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Conditional update-check requests and replies. 条件化更新检查请求与应答。

检查请求携带 If-None-Match，GitHub 命中缓存时返回 304（不计入限流配额）；
请求被限流(403)时回退到本地缓存，继续按最近一次成功的 release 结果判断版本。
"""

from __future__ import annotations

import os
from typing import Optional

from PySide6.QtCore import QUrl
from PySide6.QtNetwork import QNetworkReply, QNetworkRequest

from ._updater_cache import ReleaseCacheEntry
from ._updater_release import decode_release_payload
from .logger import getLogger


logger = getLogger()

_USER_AGENT = b"PrismQML-Updater"
_UPDATER_API_BASE_ENV = "PRISMQML_UPDATER_API_BASE_URL"
_DEFAULT_API_BASE_URL = "https://api.github.com"
_CONNECTION_CACHE_EXPIRY_SECONDS = 0
_NOT_MODIFIED_STATUS = 304
_RATE_LIMITED_STATUS = 403
_FALLBACK_MAX_AGE_SECONDS = 7 * 24 * 60 * 60
_RATE_LIMIT_MESSAGE = "GitHub 接口限流（403），请稍后重试"
_CACHE_MISS_MESSAGE = "更新信息未变化但本地缓存缺失"


def _normalize_api_base_url(value: Optional[str]) -> str:
    """Normalize one API base candidate. 归一化单个 API 根地址候选值。"""
    return str(value or "").strip().rstrip("/")


def _resolve_api_base_url(api_base_url: Optional[str]) -> str:
    """Resolve explicit, environment, then default API base. 解析更新 API 根地址。"""
    for candidate in (
        api_base_url,
        os.environ.get(_UPDATER_API_BASE_ENV),
        _DEFAULT_API_BASE_URL,
    ):
        normalized = _normalize_api_base_url(candidate)
        if normalized:
            return normalized
    return _DEFAULT_API_BASE_URL


def _latest_release_url(repo: str, api_base_url: Optional[str] = None) -> str:
    """Build the latest-release endpoint. 构造 latest release 端点。"""
    normalized_repo = repo.strip().strip("/")
    base = _resolve_api_base_url(api_base_url)
    return f"{base}/repos/{normalized_repo}/releases/latest"


def _network_request(url: str) -> QNetworkRequest:
    """Build one updater request with bounded connection lifetime. 构造连接寿命受控的更新请求。"""
    request = QNetworkRequest(QUrl(url))
    request.setRawHeader(b"User-Agent", _USER_AGENT)
    request.setAttribute(
        QNetworkRequest.Attribute.RedirectPolicyAttribute,
        QNetworkRequest.RedirectPolicy.NoLessSafeRedirectPolicy,
    )
    # GitHub 关闭空闲 HTTP/2 连接时，Qt 可能在关闭回调中读取已关闭的
    # QSslSocket；不缓存更新器连接可避免该 Qt 生命周期竞态。
    request.setAttribute(
        QNetworkRequest.Attribute.ConnectionCacheExpiryTimeoutSecondsAttribute,
        _CONNECTION_CACHE_EXPIRY_SECONDS,
    )
    return request


def build_check_request(
    url: str, cached_entry: Optional[ReleaseCacheEntry]
) -> QNetworkRequest:
    """Build a conditional latest-release request. 构造条件化检查请求。"""
    request = _network_request(url)
    request.setRawHeader(b"Accept", b"application/vnd.github+json")
    if cached_entry is not None and cached_entry.etag:
        request.setRawHeader(b"If-None-Match", cached_entry.etag.encode("utf-8"))
    return request


def _read_reply(reply) -> tuple:
    """Extract status, error, payload and ETag from one reply. 读取应答要素。"""
    status = int(
        reply.attribute(QNetworkRequest.Attribute.HttpStatusCodeAttribute) or 0
    )
    error = reply.error()
    payload = b""
    if error == QNetworkReply.NetworkError.NoError and status != _NOT_MODIFIED_STATUS:
        payload = bytes(reply.readAll())
    etag = bytes(reply.rawHeader("ETag")).decode("utf-8", "ignore").strip()
    return status, error, reply.errorString(), payload, etag


def process_release_data(updater, raw: bytes) -> bool:
    """Parse and emit one release payload. 解析并发出 release 结果。"""
    try:
        data = decode_release_payload(raw)
    except (ValueError, UnicodeDecodeError) as exc:
        logger.warning(f"[Updater] 解析 release JSON 失败: {exc}")
        updater.checkFailed.emit("解析更新信息失败")
        return False
    updater._handle_release_data(data)
    return True


def _replay_cached_release(updater, status: int) -> None:
    """Replay the cached release for 304/403 replies. 用缓存回放 304/403 应答。"""
    entry = updater._release_cache.load() if updater._release_cache else None
    if entry is None or not entry.payload:
        message = _CACHE_MISS_MESSAGE if status == _NOT_MODIFIED_STATUS else _RATE_LIMIT_MESSAGE
        updater.checkFailed.emit(message)
        return
    if status == _RATE_LIMITED_STATUS and not entry.is_fresh(_FALLBACK_MAX_AGE_SECONDS):
        logger.warning("[Updater] 接口限流且缓存已过期，放弃兜底")
        updater.checkFailed.emit(_RATE_LIMIT_MESSAGE)
        return
    if status == _RATE_LIMITED_STATUS:
        logger.warning("[Updater] 接口限流，改用本地缓存判断版本")
    else:
        logger.debug("[Updater] 检查命中 304，使用本地缓存")
    process_release_data(updater, entry.payload)


def _handle_successful_reply(updater, etag: str, payload: bytes) -> None:
    """Process a 2xx reply and refresh the cache. 处理 2xx 应答并刷新缓存。"""
    if not process_release_data(updater, payload):
        return
    if etag and updater._release_cache is not None:
        updater._release_cache.save(etag, payload)


def handle_check_reply(updater, reply) -> None:
    """Dispatch one finished check reply. 分派一次检查应答。"""
    try:
        status, error, message, payload, etag = _read_reply(reply)
    finally:
        reply.deleteLater()
    if status in (_NOT_MODIFIED_STATUS, _RATE_LIMITED_STATUS):
        _replay_cached_release(updater, status)
        return
    if error != QNetworkReply.NetworkError.NoError:
        logger.warning(f"[Updater] 检测更新网络错误: {message}")
        updater.checkFailed.emit(message)
        return
    _handle_successful_reply(updater, etag, payload)
