# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Latest-release cache for conditional update checks. 更新检查的本地缓存。

GitHub 未认证接口按 IP 限流(60 次/小时)。带 If-None-Match 的条件请求命中
304 时不计入配额；请求被限流(403)时，用最近一次成功结果继续判断版本，
避免检查更新直接失败。
"""

from __future__ import annotations

import hashlib
import json
import os
import tempfile
import time
from pathlib import Path
from typing import NamedTuple, Optional

from PySide6.QtCore import QStandardPaths

from .logger import getLogger


logger = getLogger()

_CACHE_FORMAT_VERSION = 1
_FILENAME_PREFIX = "updater-release-cache-"


class ReleaseCacheEntry(NamedTuple):
    """One cached latest-release payload. 一条缓存的最新 release 结果。"""

    etag: str
    payload: bytes
    saved_at: float

    def is_fresh(self, max_age_seconds: float) -> bool:
        """Whether the entry is still within max_age_seconds. 缓存是否仍在有效期内。"""
        return (time.time() - self.saved_at) <= max_age_seconds


def _cache_root() -> str:
    """Resolve the writable directory for cache files. 解析缓存目录。"""
    for location in (
        QStandardPaths.StandardLocation.AppDataLocation,
        QStandardPaths.StandardLocation.GenericCacheLocation,
        QStandardPaths.StandardLocation.TempLocation,
    ):
        path = QStandardPaths.writableLocation(location)
        if path:
            return path
    return tempfile.gettempdir()


def _cache_digest(repo: str, api_base_url: str) -> str:
    """Build a stable per-repository cache key. 生成按仓库区分的缓存键。"""
    material = f"{api_base_url.strip()}\n{repo.strip()}".encode("utf-8")
    return hashlib.sha256(material).hexdigest()[:16]


class ReleaseCache:
    """Persist the last successful latest-release reply. 持久化最近一次成功应答。"""

    def __init__(self, repo: str, api_base_url: str, path: Optional[str] = None):
        if path:
            self._path = Path(path)
        else:
            self._path = (
                Path(_cache_root())
                / f"{_FILENAME_PREFIX}{_cache_digest(repo, api_base_url)}.json"
            )
        self._write_warned = False

    @property
    def path(self) -> Path:
        """Cache file path. 缓存文件路径。"""
        return self._path

    def load(self) -> Optional[ReleaseCacheEntry]:
        """Load the cached entry, or None when absent/invalid. 读取缓存。"""
        try:
            text = self._path.read_text(encoding="utf-8")
        except FileNotFoundError:
            return None
        except OSError as exc:
            logger.debug(f"[Updater] 读取更新缓存失败: {exc}")
            return None
        return _decode_entry(text)

    def save(self, etag: str, payload: bytes) -> None:
        """Store one successful reply atomically. 原子写入一次成功应答。"""
        if not etag or not payload:
            return
        try:
            text = payload.decode("utf-8")
        except UnicodeDecodeError as exc:
            logger.debug(f"[Updater] 更新缓存编码失败: {exc}")
            return
        document = {
            "format": _CACHE_FORMAT_VERSION,
            "etag": etag,
            "saved_at": time.time(),
            "payload": text,
        }
        try:
            self._path.parent.mkdir(parents=True, exist_ok=True)
            self._write_atomically(json.dumps(document, ensure_ascii=False))
        except OSError as exc:
            self._warn_write_failure(exc)

    def _write_atomically(self, text: str) -> None:
        """Write through a temporary sibling file. 先写临时文件再替换。"""
        temp_path = self._path.with_name(self._path.name + ".tmp")
        try:
            temp_path.write_text(text, encoding="utf-8")
            os.replace(temp_path, self._path)
        finally:
            if temp_path.exists():
                try:
                    temp_path.unlink()
                except OSError as exc:
                    logger.debug(f"[Updater] 清理更新缓存临时文件失败: {exc}")

    def _warn_write_failure(self, exc: OSError) -> None:
        """Warn about cache write failures once per instance. 写失败只告警一次。"""
        if self._write_warned:
            return
        self._write_warned = True
        logger.warning(f"[Updater] 写入更新缓存失败(后续静默): {exc}")


def _decode_entry(text: str) -> Optional[ReleaseCacheEntry]:
    """Decode one cache document. 解码缓存文档。"""
    try:
        data = json.loads(text)
        if data.get("format") != _CACHE_FORMAT_VERSION:
            return None
        return ReleaseCacheEntry(
            etag=str(data.get("etag") or ""),
            payload=str(data["payload"]).encode("utf-8"),
            saved_at=float(data.get("saved_at") or 0.0),
        )
    except (ValueError, KeyError, TypeError) as exc:
        logger.debug(f"[Updater] 更新缓存内容无效: {exc}")
        return None
