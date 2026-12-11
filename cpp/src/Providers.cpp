// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 工具类实现: Clipboard / WindowHelper / Acrylic
// 镜像 Python providers/clipboard.py + core/window_helper.py + mica_window.py(Acrylic)
#include "prism/ClipboardHelper.h"
#include "prism/WindowHelper.h"
#include "prism/AcrylicHelper.h"
#include "IconPath_p.h"
#include "WindowFollower_p.h"

#include <QCoreApplication>
#include <QGuiApplication>
#include <QClipboard>
#include <QDir>
#include <QEasingCurve>
#include <QIcon>
#include <QImage>
#include <QList>
#include <QMutexLocker>
#include <QPixmap>
#include <QPainter>
#include <QPoint>
#include <QSvgRenderer>
#include <QScreen>
#include <QUrl>
#include <QWindow>
#include <QFileInfo>
#include <QDebug>
#include <utility>

#ifdef Q_OS_WIN
#  include <windows.h>
#endif

namespace prism {

// ==================== ClipboardHelper (镜像 clipboard.py) ====================
ClipboardHelper *ClipboardHelper::instance() {
    static ClipboardHelper *s = new ClipboardHelper();
    return s;
}
void ClipboardHelper::copy(const QString &text) {
    if (QClipboard *cb = QGuiApplication::clipboard())
        cb->setText(text);
}
QString ClipboardHelper::paste() {
    if (QClipboard *cb = QGuiApplication::clipboard())
        return cb->text();
    return QString();
}

// ==================== AcrylicImageProvider + AcrylicHelper ====================
QImage AcrylicImageState::image() const {
    QMutexLocker locker(&m_mutex);
    return m_image;
}

void AcrylicImageState::setImage(const QImage &image) {
    QMutexLocker locker(&m_mutex);
    m_image = image;
    ++m_imageId;
}

int AcrylicImageState::imageId() const {
    QMutexLocker locker(&m_mutex);
    return m_imageId;
}

AcrylicImageProvider::AcrylicImageProvider()
    : AcrylicImageProvider(std::make_shared<AcrylicImageState>()) {}

AcrylicImageProvider::AcrylicImageProvider(std::shared_ptr<AcrylicImageState> state)
    : QQuickImageProvider(QQuickImageProvider::Image), m_state(std::move(state)) {}

QImage AcrylicImageProvider::requestImage(const QString & /*id*/, QSize *size,
                                          const QSize & /*requestedSize*/) {
    const QImage image = m_state->image();
    if (size)
        *size = image.size();
    return image;
}

void AcrylicImageProvider::setImage(const QImage &image) {
    m_state->setImage(image);
}

int AcrylicImageProvider::currentImageId() const {
    return m_state->imageId();
}

AcrylicHelper *AcrylicHelper::instance() {
    static AcrylicHelper *s = new AcrylicHelper();
    return s;
}
AcrylicHelper::AcrylicHelper(QObject *parent)
    : QObject(parent), m_state(std::make_shared<AcrylicImageState>()) {}

AcrylicImageProvider *AcrylicHelper::createImageProvider() const {
    return new AcrylicImageProvider(m_state);
}

void AcrylicHelper::setBlurRadius(int value) {
    m_blurRadius = qMax(1, qMin(100, value));
}

// 简易高斯模糊: 缩小再放大 (镜像 Python 注释 "Qt 内置缩放实现模糊, 无外部依赖")
static QImage scaleBlur(const QImage &src, int radius) {
    if (src.isNull())
        return src;
    const int factor = qMax(2, radius / 4);
    QSize smallSize = src.size() / factor;
    if (smallSize.width() < 1 || smallSize.height() < 1)
        return src;
    QImage down = src.scaled(smallSize, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    return down.scaled(src.size(), Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
}

QString AcrylicHelper::grabAndBlur(const QVariant &window, int x, int y, int width, int height) {
    if (width <= 0 || height <= 0)
        return QString();
    QObject *obj = qvariant_cast<QObject *>(window);
    QWindow *w = qobject_cast<QWindow *>(obj);
    QScreen *screen = w ? w->screen() : QGuiApplication::primaryScreen();
    if (!screen)
        return QString();

    const int winX = w ? w->x() : 0;
    const int winY = w ? w->y() : 0;
    const QRect sg = screen->geometry();
    const int grabX = winX + x - sg.x();
    const int grabY = winY + y - sg.y();

    QPixmap pix = screen->grabWindow(0, grabX, grabY, width, height);
    if (pix.isNull())
        return QString();

    QImage blurred = scaleBlur(pix.toImage(), m_blurRadius);
    m_state->setImage(blurred);
    const QString url = QStringLiteral("image://acrylic/%1").arg(m_state->imageId());
    emit imageReady(url);
    return url;
}

QString AcrylicHelper::grabWindowFrame(
    const QVariant &window, int x, int y, int width, int height) {
    if (width <= 0 || height <= 0)
        return QString();
    QObject *obj = qvariant_cast<QObject *>(window);
    QWindow *w = qobject_cast<QWindow *>(obj);
    QScreen *screen = w ? w->screen() : nullptr;
    if (!w || !screen)
        return QString();

    const QRect screenGeometry = screen->geometry();
    const int grabX = w->x() + x - screenGeometry.x();
    const int grabY = w->y() + y - screenGeometry.y();
    const QPixmap pixmap = screen->grabWindow(0, grabX, grabY, width, height);
    if (pixmap.isNull())
        return QString();

    m_state->setImage(pixmap.toImage());
    const QString url = QStringLiteral("image://acrylic/%1").arg(m_state->imageId());
    emit imageReady(url);
    return url;
}

QString AcrylicHelper::getImageUrl() const {
    return QStringLiteral("image://acrylic/%1").arg(m_state->imageId());
}

}  // namespace prism
