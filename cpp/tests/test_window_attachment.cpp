// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - WindowHelper 窗口外附着几何与注册验证
// 镜像 Python windowAttachmentGeometry / registerWindowAttachment 行为。
#include "prism/WindowHelper.h"
#include "TestProcess.h"

#include <QDebug>
#include <QGuiApplication>
#include <QQuickWindow>
#include <QRect>
#include <QVariant>

#ifdef Q_OS_WIN
#  include <windows.h>
#endif

static int g_failed = 0;
static constexpr int kSkipReturnCode = 77;

#define CHECK(cond, name) do { \
    if (cond) { qInfo() << "  PASS:" << name; } \
    else { qCritical() << "  FAIL:" << name; ++g_failed; } \
} while (0)

namespace {

// Independent mirror of the documented placement rules, used as the test spec.
// 独立复述文档化的放置规则, 作为测试基准。
QRect expectedAttachmentRect(const QRect &frame, int position, int width,
                             int height, int gap, int stackOffset,
                             int reservedExtent = 0) {
    const int hostWidth = frame.width();
    const int hostHeight = frame.height();
    const int hostLeft = frame.left();
    const int hostTop = frame.top();
    const int hostRight = frame.left() + hostWidth;
    const int hostBottom = frame.top() + hostHeight;
    const int outward = reservedExtent + gap;
    const bool leftEdge = position == 0 || position == 3 || position == 6;
    const bool rightEdge = position == 2 || position == 5 || position == 8;
    const bool topEdge = position == 1;
    const bool bottomEdge = position == 7;
    const auto halfFloor = [](int value) {
        return value >= 0 ? value / 2 : -((-value + 1) / 2);
    };

    int x;
    if (leftEdge)
        x = hostLeft - outward - width;
    else if (rightEdge)
        x = hostRight + outward;
    else
        x = hostLeft + halfFloor(hostWidth - width);

    int y;
    if (topEdge)
        y = hostTop - outward - height - stackOffset;
    else if (bottomEdge)
        y = hostBottom + outward + stackOffset;
    else if (position == 0 || position == 2)
        y = hostTop + stackOffset;
    else if (position == 6 || position == 8)
        y = hostBottom - height - stackOffset;
    else
        y = hostTop + halfFloor(hostHeight - height) + stackOffset;
    return QRect(x, y, width, height);
}

QVariantMap geometryAt(prism::WindowHelper *helper, QQuickWindow *host,
                       int position, int width, int height, int gap,
                       int stackOffset) {
    return helper->windowAttachmentGeometry(
        QVariant::fromValue(host), position, width, height, gap, stackOffset);
}

bool sameRect(const QVariantMap &map, const QRect &rect) {
    return map.value(QStringLiteral("x")).toInt() == rect.x()
        && map.value(QStringLiteral("y")).toInt() == rect.y()
        && map.value(QStringLiteral("width")).toInt() == rect.width()
        && map.value(QStringLiteral("height")).toInt() == rect.height();
}

}  // namespace

int main(int argc, char *argv[]) {
    if (!prism::test::configureNonInteractiveProcess())
        return 2;
    QGuiApplication app(argc, argv);
    using namespace prism;

    qInfo() << "=== WindowHelper 窗口外附着验证 ===";
#if !defined(Q_OS_WIN)
    qInfo() << "SKIP: 原生附着仅支持 Windows";
    return kSkipReturnCode;
#endif

    WindowHelper *helper = WindowHelper::instance();

    QQuickWindow host;
    host.setFlags(Qt::FramelessWindowHint);
    host.resize(400, 300);
    host.setPosition(100, 100);
    const QRect frame = host.frameGeometry();
    const QVariant hostVariant = QVariant::fromValue(&host);

    struct Case { int position; const char *name; };
    const Case cases[] = {
        {1, "top"}, {7, "bottom"}, {3, "left"}, {5, "right"},
        {0, "top-left"}, {2, "top-right"}, {6, "bottom-left"},
        {8, "bottom-right"},
    };
    for (const Case &item : cases) {
        const QRect expected = expectedAttachmentRect(
            frame, item.position, 200, 100, 8, 3);
        const QVariantMap map = geometryAt(
            helper, &host, item.position, 200, 100, 8, 3);
        CHECK(!map.isEmpty() && sameRect(map, expected),
              QStringLiteral("windowAttachmentGeometry %1 == (%2,%3,%4,%5)")
                  .arg(QLatin1String(item.name))
                  .arg(expected.x()).arg(expected.y())
                  .arg(expected.width()).arg(expected.height())
                  .toUtf8().constData());
    }

    CHECK(geometryAt(helper, &host, 4, 200, 100, 8, 0).isEmpty(),
          "posCenter 返回空映射");
    CHECK(geometryAt(helper, &host, 1, 0, 100, 8, 0).isEmpty(),
          "宽度为 0 返回空映射");
    CHECK(geometryAt(helper, &host, 1, 200, 100, -1, 0).isEmpty(),
          "负 gap 返回空映射");
    CHECK(geometryAt(helper, &host, 1, 200, 100, 8, -1).isEmpty(),
          "负 stackOffset 返回空映射");
    CHECK(helper->windowAttachmentGeometry(QVariant(), 1, 200, 100, 8, 0).isEmpty(),
          "空宿主返回空映射");
    CHECK(helper->devicePixelRatioAt(
              frame.center().x(), frame.center().y()) > 0,
          "devicePixelRatioAt 中心点 > 0");
    CHECK(helper->devicePixelRatioAt(-100000, -100000) > 0,
          "devicePixelRatioAt 远点回退 > 0");

    // Followers reserve outward space that attachments must skip.
    // 附属窗口占用的外侧空间必须被附着窗口让开。
    QQuickWindow drawer;
    drawer.setFlags(Qt::FramelessWindowHint);
    drawer.setTransientParent(nullptr);
    drawer.resize(90, 200);
    const QVariant drawerVariant = QVariant::fromValue(&drawer);
    // Reservation changes must notify QML, mirroring Python's signal.
    // 占位变化必须通知 QML, 镜像 Python 信号。
    int reservationSignals = 0;
    const QMetaObject::Connection reservationConnection = QObject::connect(
        helper, &WindowHelper::windowFollowerReservationsChanged,
        [&reservationSignals]() { ++reservationSignals; });
    CHECK(helper->registerWindowFollower(hostVariant, drawerVariant, 1, 90),
          "注册右侧附属窗口占位");
    const QRect reservedExpected = expectedAttachmentRect(
        frame, 5, 200, 100, 8, 0, 90);
    CHECK(sameRect(geometryAt(helper, &host, 5, 200, 100, 8, 0), reservedExpected),
          "右侧附着让开 90 逻辑占位");
    CHECK(reservationSignals == 1,
          "注册占位发出 windowFollowerReservationsChanged");
    CHECK(helper->registerWindowFollower(hostVariant, drawerVariant, 1, 90),
          "重复注册同一占位仍成功");
    CHECK(reservationSignals == 1, "占位未变化不重复发出信号");
    CHECK(helper->registerWindowFollower(hostVariant, drawerVariant, 1, 120),
          "放宽附属窗口占位");
    CHECK(reservationSignals == 2, "占位宽度变化发出信号");
    CHECK(sameRect(geometryAt(helper, &host, 5, 200, 100, 8, 0),
                   expectedAttachmentRect(frame, 5, 200, 100, 8, 0, 120)),
          "右侧附着让开 120 逻辑占位");
    CHECK(helper->unregisterWindowFollower(drawerVariant),
          "注销附属窗口占位");
    CHECK(reservationSignals == 3, "注销占位发出信号");
    CHECK(!helper->unregisterWindowFollower(drawerVariant),
          "重复注销占位返回 false");
    CHECK(reservationSignals == 3, "重复注销不发出信号");
    QObject::disconnect(reservationConnection);

    QQuickWindow follower;
    follower.setFlags(Qt::Tool | Qt::FramelessWindowHint);
    follower.setTransientParent(nullptr);
    follower.resize(200, 100);
    const QVariant followerVariant = QVariant::fromValue(&follower);
    CHECK(helper->registerWindowAttachment(hostVariant, followerVariant, 1, 200, 100, 8, 0),
          "注册顶部外侧附着");
    CHECK(helper->registerWindowAttachment(hostVariant, followerVariant, 1, 200, 100, 8, 0),
          "重复注册同一附着仍成功");
#ifdef Q_OS_WIN
    RECT nativeHost{};
    RECT nativeFollower{};
    CHECK(GetWindowRect(reinterpret_cast<HWND>(host.winId()), &nativeHost) != FALSE,
          "读取宿主原生矩形");
    CHECK(GetWindowRect(reinterpret_cast<HWND>(follower.winId()), &nativeFollower) != FALSE,
          "读取附着窗口原生矩形");
    const qreal scale = host.devicePixelRatio() > 0 ? host.devicePixelRatio() : 1.0;
    const int physicalGap = qRound(8 * scale);
    const int physicalWidth = qMax(1, qRound(200 * scale));
    const int physicalHeight = qMax(1, qRound(100 * scale));
    CHECK(nativeFollower.top
              == nativeHost.top - physicalGap - physicalHeight,
          "顶部附着原生 Y = 宿主顶边 - gap - 高度");
    CHECK(nativeFollower.left
              == nativeHost.left + (nativeHost.right - nativeHost.left - physicalWidth) / 2,
          "顶部附着原生 X 居中");
#endif
    CHECK(helper->unregisterWindowAttachment(followerVariant),
          "注销外侧附着");
    CHECK(!helper->unregisterWindowAttachment(followerVariant),
          "重复注销返回 false");

    if (g_failed == 0) {
        qInfo() << "WINDOW_ATTACHMENT_OK";
        return 0;
    }
    qCritical() << "WINDOW_ATTACHMENT_FAIL" << g_failed;
    return 1;
}
