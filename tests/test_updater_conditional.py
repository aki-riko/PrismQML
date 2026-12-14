# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Conditional update checks: ETag cache and 403 fallback. 条件化更新检查单测。"""

import json
import time

import pytest
from PySide6.QtNetwork import QNetworkReply, QNetworkRequest

import prismqml.python.core.updater as updater_module
from prismqml.python.core import _updater_cache
from prismqml.python.core._updater_cache import ReleaseCache
from prismqml.python.core._updater_check import (
    _RATE_LIMIT_MESSAGE,
    build_check_request,
    handle_check_reply,
)
from prismqml.python.core.updater import Updater


_ASSET_DIGEST = "sha256:" + "a" * 64


def _release_payload(tag="v1.0.4"):
    return {
        "tag_name": tag,
        "body": "更新说明",
        "html_url": f"https://github.com/owner/repo/releases/tag/{tag}",
        "assets": [
            {
                "name": "App-Setup-1.0.4.exe",
                "browser_download_url": "https://example.com/App-Setup-1.0.4.exe",
                "digest": _ASSET_DIGEST,
            }
        ],
    }


class _FakeReply:
    def __init__(self, status=200, body=b"", etag="", message="", error=None):
        self._status = status
        self._body = body
        self._etag = etag
        self._message = message
        self._error = error or QNetworkReply.NetworkError.NoError
        self.deleted = False

    def attribute(self, _attribute):
        return self._status

    def error(self):
        return self._error

    def errorString(self):
        return self._message

    def readAll(self):
        return self._body

    def rawHeader(self, name):
        return self._etag.encode("utf-8") if str(name).lower() == "etag" else b""

    def deleteLater(self):
        self.deleted = True


@pytest.fixture(autouse=True)
def _select_windows_assets(monkeypatch):
    pick_asset = updater_module._pick_asset
    monkeypatch.setattr(
        updater_module,
        "_pick_asset",
        lambda assets, keyword: pick_asset(assets, keyword, "win32"),
    )


def _make_updater(tmp_path, current="v1.0.3"):
    return Updater(
        "owner/repo",
        current,
        asset_keyword="Setup",
        release_cache_path=str(tmp_path / "cache.json"),
    )


def _connected(updater):
    events = {"available": [], "up_to_date": [], "failed": []}
    updater.updateAvailable.connect(
        lambda *args: events["available"].append(args)
    )
    updater.upToDate.connect(lambda version: events["up_to_date"].append(version))
    updater.checkFailed.connect(lambda message: events["failed"].append(message))
    return events


class TestConditionalRequest:
    def test_request_carries_etag_and_accept_header(self, qapp, tmp_path):
        cache = ReleaseCache("owner/repo", "https://api.github.com", path=str(tmp_path / "c.json"))
        cache.save("W/\"etag-1\"", json.dumps(_release_payload()).encode("utf-8"))

        request = build_check_request(
            "https://api.github.com/repos/owner/repo/releases/latest",
            cache.load(),
        )

        assert bytes(request.rawHeader("If-None-Match")) == b"W/\"etag-1\""
        assert bytes(request.rawHeader("Accept")) == b"application/vnd.github+json"
        assert bytes(request.rawHeader("User-Agent")) == b"PrismQML-Updater"
        assert request.attribute(
            QNetworkRequest.Attribute.ConnectionCacheExpiryTimeoutSecondsAttribute
        ) == 0

    def test_request_without_cache_has_no_condition(self, qapp):
        request = build_check_request(
            "https://api.github.com/repos/owner/repo/releases/latest", None
        )

        assert bytes(request.rawHeader("If-None-Match")) == b""


class TestCheckReplyHandling:
    def test_successful_reply_updates_cache(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        events = _connected(updater)
        body = json.dumps(_release_payload()).encode("utf-8")

        handle_check_reply(
            updater, _FakeReply(status=200, body=body, etag="W/\"etag-2\"")
        )

        assert events["available"][0][0] == "v1.0.4"
        entry = updater._release_cache.load()
        assert entry is not None
        assert entry.etag == "W/\"etag-2\""
        assert entry.payload == body

    def test_not_modified_replays_cached_release(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        payload = json.dumps(_release_payload()).encode("utf-8")
        updater._release_cache.save("W/\"etag-3\"", payload)
        events = _connected(updater)

        handle_check_reply(updater, _FakeReply(status=304))

        assert events["failed"] == []
        assert events["available"][0][0] == "v1.0.4"

    def test_not_modified_without_cache_fails(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        events = _connected(updater)

        handle_check_reply(updater, _FakeReply(status=304))

        assert events["available"] == []
        assert events["failed"] == ["更新信息未变化但本地缓存缺失"]

    def test_rate_limited_replays_fresh_cache(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        payload = json.dumps(_release_payload()).encode("utf-8")
        updater._release_cache.save("W/\"etag-4\"", payload)
        events = _connected(updater)

        handle_check_reply(updater, _FakeReply(status=403))

        assert events["failed"] == []
        assert events["available"][0][0] == "v1.0.4"

    def test_rate_limited_without_cache_reports_limit(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        events = _connected(updater)

        handle_check_reply(updater, _FakeReply(status=403))

        assert events["failed"] == [_RATE_LIMIT_MESSAGE]

    def test_rate_limited_with_stale_cache_reports_limit(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        payload = json.dumps(_release_payload()).encode("utf-8")
        updater._release_cache.save("W/\"etag-5\"", payload)
        _backdate_cache(updater._release_cache.path, 8 * 24 * 60 * 60)
        events = _connected(updater)

        handle_check_reply(updater, _FakeReply(status=403))

        assert events["failed"] == [_RATE_LIMIT_MESSAGE]

    def test_network_error_keeps_original_message(self, qapp, tmp_path):
        updater = _make_updater(tmp_path)
        events = _connected(updater)

        handle_check_reply(
            updater,
            _FakeReply(
                status=0,
                error=QNetworkReply.NetworkError.HostNotFoundError,
                message="Host not found",
            ),
        )

        assert events["failed"] == ["Host not found"]

    def test_cached_up_to_date_release_emits_up_to_date(self, qapp, tmp_path):
        updater = _make_updater(tmp_path, current="v1.0.5")
        payload = json.dumps(_release_payload()).encode("utf-8")
        updater._release_cache.save("W/\"etag-6\"", payload)
        events = _connected(updater)

        handle_check_reply(updater, _FakeReply(status=304))

        assert events["up_to_date"] == ["v1.0.5"]


def _backdate_cache(path, age_seconds):
    data = json.loads(path.read_text(encoding="utf-8"))
    data["saved_at"] = time.time() - age_seconds
    path.write_text(json.dumps(data), encoding="utf-8")


class TestCacheStorage:
    def test_roundtrip_and_missing_file(self, qapp, tmp_path):
        cache = ReleaseCache("owner/repo", "https://api.github.com", path=str(tmp_path / "c.json"))
        assert cache.load() is None

        cache.save("etag", '{"tag_name": "v1.0.0"}'.encode("utf-8"))

        entry = cache.load()
        assert entry.etag == "etag"
        assert entry.payload == b'{"tag_name": "v1.0.0"}'
        assert entry.is_fresh(60)

    def test_corrupt_cache_returns_none(self, qapp, tmp_path):
        path = tmp_path / "c.json"
        path.write_text("not json", encoding="utf-8")

        cache = ReleaseCache("owner/repo", "https://api.github.com", path=str(path))

        assert cache.load() is None

    def test_empty_etag_is_not_saved(self, qapp, tmp_path):
        cache = ReleaseCache("owner/repo", "https://api.github.com", path=str(tmp_path / "c.json"))

        cache.save("", b"{}")

        assert cache.load() is None

    def test_default_path_is_per_repository(self, qapp, monkeypatch, tmp_path):
        monkeypatch.setattr(_updater_cache, "_cache_root", lambda: str(tmp_path))

        first = ReleaseCache("owner/repo", "https://api.github.com")
        second = ReleaseCache("owner/other", "https://api.github.com")

        assert first.path != second.path
        assert first.path.parent == tmp_path
