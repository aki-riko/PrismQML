# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""QML image provider for the acrylic blur surface. 亚克力模糊面的 QML 图片提供器。

Split out of ``mica_window`` to keep that module inside its 500-line budget. The provider
is a self-contained ``QQuickImageProvider`` adapter: it reads the shared
``_AcrylicImageState`` and scales whatever the capture pipeline published, so it owns no
capture or DWM logic of its own.

从 ``mica_window`` 拆出，使该模块保持在其 500 行预算内。本提供器是一个自包含的
``QQuickImageProvider`` 适配器：只读取共享的 ``_AcrylicImageState`` 并缩放采集管线发布的
图片，自身不持有任何截取或 DWM 逻辑。
"""

from typing import Optional

from PySide6.QtCore import QSize, Qt
from PySide6.QtGui import QColor, QImage
from PySide6.QtQuick import QQuickImageProvider

from ._acrylic_image_state import _AcrylicImageState


class AcrylicImageProvider(QQuickImageProvider):
    """
    Image provider for acrylic blurred background
    亚克力模糊背景图片提供器

    Provides blurred screenshot for QML acrylic effect.
    为 QML 亚克力效果提供模糊截图。
    """

    def __init__(self, state: Optional[_AcrylicImageState] = None):
        super().__init__(QQuickImageProvider.ImageType.Image)
        self._state = state or _AcrylicImageState()

    def requestImage(self, id: str, size: QSize, requestedSize: QSize) -> QImage:
        """Provide the blurred image to QML 向 QML 提供模糊图片"""
        img = self._state.image()
        if img is None or img.isNull():
            placeholder = QImage(1, 1, QImage.Format.Format_ARGB32)
            placeholder.fill(QColor(0, 0, 0, 0))
            return placeholder
        if requestedSize.isValid() and requestedSize.width() > 0 and requestedSize.height() > 0:
            img = img.scaled(
                requestedSize,
                Qt.AspectRatioMode.IgnoreAspectRatio,
                Qt.TransformationMode.SmoothTransformation,
            )
        return img

    def setImage(self, image: QImage):
        """Set the current blurred image 设置当前模糊图片"""
        self._state.set_image(image)

    @property
    def currentImageId(self) -> int:
        """Get current image ID for cache busting 获取当前图片ID用于缓存刷新"""
        return self._state.image_id
