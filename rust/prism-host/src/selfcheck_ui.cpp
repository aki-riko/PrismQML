// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
//
// R2-C UI checks: the dropdown popup must be an independent native QWindow,
// its first item click must take effect, Escape must close it, and a stable
// screen capture with a margin is saved for the Mica/DWM comparison.
// R2-C UI 检查：下拉弹层必须是独立原生 QWindow，首个菜单项点击生效，Escape 能
// 关闭；同时保存带外边距的稳定屏幕抓图，供 Mica/DWM 比较。

#include "selfcheck_ui.h"

#include <QCoreApplication>
#include <QDir>
#include <QEventLoop>
#include <QGuiApplication>
#include <QFont>
#include <QFontInfo>
#include <QImage>
#include <QKeyEvent>
#include <QMetaObject>
#include <QMouseEvent>
#include <QPixmap>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QSet>
#include <QThread>
#include <QWindow>

#include <cstdio>

#if defined(Q_OS_WIN)
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#  include <dwmapi.h>
#endif

namespace {

int g_uiFailures = 0;

void uiCheck(const char *name, bool ok, const QString &detail) {
    if (!ok)
        ++g_uiFailures;
    std::printf("CHECK %-28s %s  %s\n", name, ok ? "PASS" : "FAIL",
                detail.toLocal8Bit().constData());
    std::fflush(stdout);
}

void settle() { QCoreApplication::processEvents(QEventLoop::AllEvents, 50); }

QQuickItem *findItem(QQuickItem *root, const QString &name) {
    if (!root)
        return nullptr;
    if (root->objectName() == name)
        return root;
    const auto children = root->childItems();
    for (QQuickItem *child : children) {
        if (QQuickItem *hit = findItem(child, name))
            return hit;
    }
    return nullptr;
}

int distinctColors(const QImage &image) {
    QSet<QRgb> colors;
    for (int y = 0; y < image.height(); ++y) {
        for (int x = 0; x < image.width(); ++x)
            colors.insert(image.pixel(x, y));
    }
    return colors.size();
}

QQuickItem *findFirstMenuDelegate(QQuickItem *root) {
    if (!root)
        return nullptr;
    if (QString::fromLatin1(root->metaObject()->className())
            .contains(QLatin1String("MenuDelegate"))) {
        return root;
    }
    const auto children = root->childItems();
    for (QQuickItem *child : children) {
        if (QQuickItem *hit = findFirstMenuDelegate(child))
            return hit;
    }
    return nullptr;
}

void clickItem(QQuickWindow *window, QQuickItem *item) {
    if (!window || !item)
        return;
    const QPointF local =
        item->mapToScene(QPointF(item->width() / 2.0, item->height() / 2.0));
    const QPointF global = window->mapToGlobal(local.toPoint());
    QMouseEvent press(QEvent::MouseButtonPress, local, global, Qt::LeftButton,
                      Qt::LeftButton, Qt::NoModifier);
    QCoreApplication::sendEvent(window, &press);
    QMouseEvent release(QEvent::MouseButtonRelease, local, global,
                        Qt::LeftButton, Qt::NoButton, Qt::NoModifier);
    QCoreApplication::sendEvent(window, &release);
}

// The popup is either a Qt::ToolTip native surface (PopupNativeWindow) or a
// Qt::Popup Qt Controls window; both are independent top-level QWindows.
// 弹层要么是 Qt::ToolTip 原生表面（PopupNativeWindow），要么是 Qt::Popup 的
// Qt Controls 窗口；两者都是独立顶层 QWindow。
QWindow *findPopupWindow(QQuickWindow *main) {
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *candidate : windows) {
        if (!candidate || candidate == main || !candidate->isVisible())
            continue;
        if (candidate->type() != Qt::ToolTip &&
            candidate->type() != Qt::Popup)
            continue;
        if (!qobject_cast<QQuickWindow *>(candidate))
            continue;
        return candidate;
    }
    return nullptr;
}

QWindow *waitForPopup(QQuickWindow *main) {
    for (int i = 0; i < 40; ++i) {
        settle();
        if (QWindow *popup = findPopupWindow(main))
            return popup;
        QThread::msleep(20);
    }
    return nullptr;
}

void waitUntilHidden(QWindow *window) {
    for (int i = 0; i < 25 && window && window->isVisible(); ++i) {
        settle();
        QThread::msleep(20);
    }
}

void checkPopup(QQuickWindow *window) {
    QQuickItem *page = findItem(window->contentItem(),
                                QStringLiteral("probeHomePage"));
    QQuickItem *button = findItem(window->contentItem(),
                                  QStringLiteral("probeDropdownButton"));
    uiCheck("popup trigger button", page && button,
            page ? QStringLiteral("button found") : QStringLiteral("page missing"));
    if (!page || !button)
        return;

    clickItem(window, button);
    QWindow *popup = waitForPopup(window);
    uiCheck("popup is independent QWindow", popup != nullptr,
            popup ? QStringLiteral("type=%1").arg(int(popup->type()))
                  : QStringLiteral("no top-level popup"));
    if (!popup)
        return;

    auto *popupQuick = qobject_cast<QQuickWindow *>(popup);
    QQuickItem *delegate =
        popupQuick ? findFirstMenuDelegate(popupQuick->contentItem()) : nullptr;
    uiCheck("popup menu item present", delegate != nullptr,
            delegate ? QString::fromLatin1(delegate->metaObject()->className())
                     : QStringLiteral("no MenuDelegate"));
    if (delegate) {
        clickItem(popupQuick, delegate);
        settle();
    }
    uiCheck("first menu item click takes effect",
            page->property("menuClickCount").toInt() == 1,
            QStringLiteral("menuClickCount=%1")
                .arg(page->property("menuClickCount").toInt()));
    waitUntilHidden(popup);
    uiCheck("popup closed after item click", !popup->isVisible(),
            QStringLiteral("visible=%1").arg(popup->isVisible()));

    clickItem(window, button);
    popup = waitForPopup(window);
    uiCheck("popup reopens for Escape", popup != nullptr,
            popup ? QStringLiteral("visible=1") : QStringLiteral("missing"));
    if (!popup)
        return;

    auto *popupQuick2 = qobject_cast<QQuickWindow *>(popup);
    QQuickItem *focus = popupQuick2 ? popupQuick2->activeFocusItem() : nullptr;
    QKeyEvent escape(QEvent::KeyPress, Qt::Key_Escape, Qt::NoModifier);
    if (focus)
        QCoreApplication::sendEvent(focus, &escape);
    else
        QCoreApplication::sendEvent(popup, &escape);
    waitUntilHidden(popup);
    uiCheck("popup closes on Escape", !popup->isVisible(),
            QStringLiteral("visible=%1").arg(popup->isVisible()));
}

// Verify the three prism image providers through QML Images on the home page.
// 通过首页的 QML Image 验证 prism 的三个 image provider。
void checkProviders(QQuickWindow *window, const QString &artifactDir) {
    struct Provider {
        const char *name;
        const char *objectName;
    };
    const Provider providers[] = {
        {"svg", "probeSvgImage"},
        {"qrcode", "probeQrImage"},
        {"acrylic", "probeAcrylicImage"},
    };
    QQuickItem *content = window->contentItem();

    // Image.Ready == 1; give the providers a moment to finish loading.
    // Image.Ready == 1；给 provider 一点加载时间。
    for (int attempt = 0; attempt < 40; ++attempt) {
        bool allReady = true;
        for (const Provider &provider : providers) {
            QQuickItem *item =
                findItem(content, QString::fromLatin1(provider.objectName));
            if (!item || item->property("status").toInt() != 1)
                allReady = false;
        }
        if (allReady)
            break;
        settle();
        QThread::msleep(50);
    }

    const QImage scene = window->grabWindow();
    for (const Provider &provider : providers) {
        QQuickItem *item =
            findItem(content, QString::fromLatin1(provider.objectName));
        const QString name = QString::fromLatin1(provider.name);
        const int status = item ? item->property("status").toInt() : -1;
        const QSize sourceSize =
            item ? item->property("sourceSize").toSize() : QSize();

        const QByteArray readyName =
            QStringLiteral("%1 provider ready").arg(name).toUtf8();
        uiCheck(readyName.constData(), status == 1,
                QStringLiteral("status=%1").arg(status));

        const QByteArray sizeName =
            QStringLiteral("%1 provider sourceSize").arg(name).toUtf8();
        uiCheck(sizeName.constData(),
                sourceSize.width() > 0 && sourceSize.height() > 0,
                QStringLiteral("%1x%2")
                    .arg(sourceSize.width())
                    .arg(sourceSize.height()));

        int colors = 0;
        if (item && !scene.isNull()) {
            const QRectF sceneRect = item->mapRectToScene(
                QRectF(0, 0, item->width(), item->height()));
            // grabWindow() may be in physical pixels; scale the logical scene
            // rect to the captured image before cropping.
            // grabWindow() 可能是物理像素；先把逻辑场景矩形缩放到截图尺寸。
            const qreal scaleX =
                window->width() > 0 ? qreal(scene.width()) / window->width() : 1.0;
            const qreal scaleY =
                window->height() > 0 ? qreal(scene.height()) / window->height() : 1.0;
            const QRect rect =
                QRectF(sceneRect.x() * scaleX, sceneRect.y() * scaleY,
                       sceneRect.width() * scaleX, sceneRect.height() * scaleY)
                    .toRect()
                    .intersected(scene.rect());
            if (!rect.isEmpty())
                colors = distinctColors(scene.copy(rect));
        }
        const QByteArray pixelsName =
            QStringLiteral("%1 provider pixels not solid").arg(name).toUtf8();
        // A QR code is only black and white; on an integer device-pixel-ratio
        // display (macOS) downscaling adds no grey edge pixels, so two colors
        // are the correct non-solid result there. svg/acrylic keep 4.
        // QR 码只有黑白两色; 整数设备像素比(macOS)下缩放不产生灰色边缘像素,
        // 两种颜色就是该平台"非纯色"的正确结果; svg/acrylic 保持 4。
        const int minColors =
            name == QString::fromLatin1("qrcode") ? 2 : 4;
        uiCheck(pixelsName.constData(), colors >= minColors,
                QStringLiteral("colors=%1").arg(colors));

        if (item && !scene.isNull()) {
            const QRectF sceneRect = item->mapRectToScene(
                QRectF(0, 0, item->width(), item->height()));
            const qreal scaleX =
                window->width() > 0 ? qreal(scene.width()) / window->width() : 1.0;
            const qreal scaleY =
                window->height() > 0 ? qreal(scene.height()) / window->height() : 1.0;
            const QRect rect =
                QRectF(sceneRect.x() * scaleX, sceneRect.y() * scaleY,
                       sceneRect.width() * scaleX, sceneRect.height() * scaleY)
                    .toRect()
                    .intersected(scene.rect());
            if (!rect.isEmpty()) {
                const QImage crop = scene.copy(rect);
                const QString path = QDir(artifactDir).filePath(
                    QStringLiteral("provider-%1.png").arg(name));
                if (crop.save(path)) {
                    std::printf("PROVIDER_CAPTURE %s\n",
                                path.toLocal8Bit().constData());
                }
            }
        }
    }
}

// Move the window to a fixed position, keep it topmost, and save a screen grab
// with a margin so the DWM shadow is included.
// 把窗口移到固定位置并置顶，保存带外边距的屏幕抓图，包含 DWM 阴影。
void captureMicaMargin(QQuickWindow *window, const QString &artifactDir) {
    // CI has no guaranteed foreground desktop; skip pixel capture explicitly.
    // CI 没有可靠的前台桌面；显式跳过像素抓取。
    if (qEnvironmentVariableIsSet("PRISM_HOST_SELFCHECK_SKIP_PIXELS")) {
        std::printf("MICA_PIXEL_SKIPPED pixels_env\n");
        std::fflush(stdout);
        return;
    }
    window->setPosition(120, 120);
    for (int i = 0; i < 10; ++i) {
        settle();
        QThread::msleep(20);
    }
#if defined(Q_OS_WIN)
    ::SetWindowPos(reinterpret_cast<HWND>(window->winId()), HWND_TOPMOST, 0, 0,
                   0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
#endif
    for (int i = 0; i < 10; ++i) {
        settle();
        QThread::msleep(20);
    }

#if defined(Q_OS_WIN)
    const HWND hwnd = reinterpret_cast<HWND>(window->winId());
    // DWM attributes are independent of foreground activation; read them first.
    // DWM 属性与前台激活无关，先读取。
    std::printf("MICA_HWND %llu\n",
                static_cast<unsigned long long>(
                    reinterpret_cast<quintptr>(hwnd)));
    auto readAttribute = [hwnd](DWORD attribute) -> long {
        DWORD value = 0;
        const HRESULT result =
            ::DwmGetWindowAttribute(hwnd, attribute, &value, sizeof(value));
        return SUCCEEDED(result) ? static_cast<long>(value) : -1;
    };
    std::printf("MICA_ATTR backdrop %ld\n", readAttribute(38));
    std::printf("MICA_ATTR dark %ld\n", readAttribute(20));
    std::printf("MICA_ATTR corner %ld\n", readAttribute(33));
    std::printf("MICA_ATTR border %ld\n", readAttribute(34));

    const HWND foreground = ::GetForegroundWindow();
    if (foreground != hwnd) {
        std::printf(
            "MICA_PIXEL_SKIPPED foreground_unavailable foreground=%llu "
            "hwnd=%llu\n",
            static_cast<unsigned long long>(reinterpret_cast<quintptr>(foreground)),
            static_cast<unsigned long long>(reinterpret_cast<quintptr>(hwnd)));
        return;
    }
#endif

#ifndef Q_OS_WIN
    // DWM attributes, the HWND readback and the foreground check above are
    // Win32 only; state it explicitly instead of silently skipping them.
    // DWM 属性、HWND 读回与上方的前台检查仅在 Win32 存在；显式声明跳过，
    // 不做静默跳过。
    std::printf("MICA_HWND SKIPPED platform=non_windows\n");
    std::printf("MICA_ATTR backdrop SKIPPED platform=non_windows\n");
    std::printf("MICA_ATTR dark SKIPPED platform=non_windows\n");
    std::printf("MICA_ATTR corner SKIPPED platform=non_windows\n");
    std::printf("MICA_ATTR border SKIPPED platform=non_windows\n");
#endif

    QScreen *screen = window->screen();
    const QRect windowRect = window->geometry();
    const QRect screenRect = screen ? screen->geometry() : QRect();
    constexpr int kMargin = 48;
    const QPixmap shot =
        screen ? screen->grabWindow(0, windowRect.x() - kMargin - screenRect.x(),
                                    windowRect.y() - kMargin - screenRect.y(),
                                    windowRect.width() + 2 * kMargin,
                                    windowRect.height() + 2 * kMargin)
               : QPixmap();
    const QString path =
        QDir(artifactDir).filePath(QStringLiteral("mica-margin.png"));
    uiCheck("mica margin capture", !shot.isNull() && shot.save(path), path);
}

// Evidence only (no verdict): which font the platform actually resolves for
// the product's font-family fallback chain, and the Qt font warning that the
// alias population emits. 仅取证(不参与判定): 产品字体 fallback 链在本平台
// 实际解析到的字体, 以及别名填充发出的 Qt 字体告警。
void reportFontFamilyResolution() {
    // The chain matches cpp/src/ThemeManager.cpp kFontFamily. 链与
    // cpp/src/ThemeManager.cpp 的 kFontFamily 一致。
    const QString chain(QStringLiteral("Segoe UI Variable, Segoe UI, "
                                       "-apple-system, PingFang SC, "
                                       "Roboto, Noto Sans CJK SC, "
                                       "Microsoft YaHei UI, sans-serif"));
    // Path A — what QML actually takes: `font.family: <chain>` goes through
    // QQuickFontValueType::setFamily -> QFont::setFamily -> setFamilies, which
    // treats the WHOLE string as ONE family name (qfont.cpp:848).
    // 路径 A —— QML 实际走的路径: font.family 经 setFamily/setFamilies
    // (qfont.cpp:848), 整串被当成一个字体族名。
    QFont qmlPath;
    qmlPath.setFamily(chain);
    const QFontInfo qmlResolved(qmlPath);
    std::printf("FONT_FAMILY_QML_PATH setFamily whole-string=%s\n",
                qmlPath.family().toUtf8().constData());
    std::printf("FONT_FAMILY_QML_RESOLVED family=%s style=%s\n",
                qmlResolved.family().toUtf8().constData(),
                qmlResolved.styleName().toUtf8().constData());
    // Path B — comparison only: QFont(const QString&) splits on commas
    // (qfont.cpp:745 splitIntoFamilies), a path QML never takes.
    // 路径 B —— 仅对照: QFont(QString) 按逗号拆分(qfont.cpp:745),
    // QML 不走这条路径。
    const QFont splitPath(chain);
    const QFontInfo splitResolved(splitPath);
    std::printf("FONT_FAMILY_SPLIT_PATH requested=%s\n",
                splitPath.family().toUtf8().constData());
    std::printf("FONT_FAMILY_SPLIT_RESOLVED family=%s style=%s\n",
                splitResolved.family().toUtf8().constData(),
                splitResolved.styleName().toUtf8().constData());
    std::fflush(stdout);
}

}  // namespace

int run_ui_checks(QQuickWindow *window, const QString &artifactDir) {
    g_uiFailures = 0;
    if (!window) {
        uiCheck("ui window", false, QStringLiteral("window is null"));
        return g_uiFailures;
    }
    reportFontFamilyResolution();
    checkPopup(window);
    checkProviders(window, artifactDir);
    captureMicaMargin(window, artifactDir);
    return g_uiFailures;
}
