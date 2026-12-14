// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "probe_margin.h"

#include <QMouseEvent>
#include <QPointF>
#include <QPointer>
#include <QRect>
#include <QQuickItem>
#include <QQuickWindow>
#include <QString>

#include <functional>
#include <utility>

namespace {

// MarginCanary - plain item that proves the delivery agent reached items
// 证明投递代理已到达 item 层的纯 item
//
// It covers the popup window, is appended after the margin MouseArea (same z,
// later insertion => earlier delivery), and ignores every mouse event, so a
// press that reaches it still continues to the real margin area.
// 它铺满弹层窗口, 追加在边距 MouseArea 之后(同 z 下插入更晚 => 更早投递),
// 并忽略所有鼠标事件, 因此到达它的按下仍会继续投递给真正的边距区域。
// No Q_OBJECT: the probe target does not enable AUTOMOC, and this class needs
// neither signals nor properties.
// 不使用 Q_OBJECT: 探针目标没有开启 AUTOMOC, 且本类不需要信号或属性。
class MarginCanary : public QQuickItem
{
public:
    explicit MarginCanary(std::function<void(const QString &)> log)
        : m_log(std::move(log))
    {
        // Only items that accept a mouse button become delivery targets.
        // 只有声明接受鼠标键的 item 才会成为投递目标。
        setAcceptedMouseButtons(Qt::LeftButton);
        setEnabled(true);
        setVisible(true);
    }

protected:
    void mousePressEvent(QMouseEvent *event) override
    {
        if (m_log) {
            m_log(QStringLiteral(
                      "check=margin_canary type=press local=%1,%2 accepted=%3")
                      .arg(event->position().x(), 0, 'f', 1)
                      .arg(event->position().y(), 0, 'f', 1)
                      .arg(event->isAccepted() ? 1 : 0));
        }
        event->ignore();
    }
    void mouseReleaseEvent(QMouseEvent *event) override { event->ignore(); }
    void mouseMoveEvent(QMouseEvent *event) override { event->ignore(); }
    void mouseDoubleClickEvent(QMouseEvent *event) override
    {
        event->ignore();
    }

private:
    std::function<void(const QString &)> m_log;
};

QPointer<QQuickWindow> g_window;
QPointer<QQuickItem> g_area;
QPointer<MarginCanary> g_canary;

// Mirrors Enums.popupMetrics.edgeHitSlop: the probe canary must overhang the
// window exactly like the product's margin close area, otherwise it reports
// canaryHit=0 for the very presses the area now catches.
// 与 Enums.popupMetrics.edgeHitSlop 保持一致: 探针 canary 必须和产品的边距
// 关闭区域一样外扩窗口, 否则会对着被产品捕获的按下报 canaryHit=0。
constexpr int kEdgeHitSlop = 1;

// Source of the mouse event: only SynthesizedBySystem is silently accepted and
// dropped by QQuickDeliveryAgentPrivate::handleMouseEvent.
// 鼠标事件来源: 只有 BySystem 会被 Quick 的 handleMouseEvent 静默接受并丢弃。
QString sourceName(Qt::MouseEventSource source)
{
    switch (source) {
    case Qt::MouseEventNotSynthesized:
        return QStringLiteral("NotSynthesized");
    case Qt::MouseEventSynthesizedBySystem:
        return QStringLiteral("BySystem");
    case Qt::MouseEventSynthesizedByQt:
        return QStringLiteral("ByQt");
    case Qt::MouseEventSynthesizedByApplication:
        return QStringLiteral("ByApplication");
    }
    return QStringLiteral("Unknown");
}

QString className(const QObject *object)
{
    return object ? QString::fromLatin1(object->metaObject()->className())
                  : QStringLiteral("<none>");
}

} // namespace

void probeMarginAttach(QObject *popupObject,
                       std::function<void(const QString &)> pushLine)
{
    auto *window = qobject_cast<QQuickWindow *>(popupObject);
    QQuickItem *content = window ? window->contentItem() : nullptr;
    if (!content) {
        if (pushLine) {
            pushLine(QStringLiteral(
                "check=margin_canary type=attach result=no_window cls=%1")
                         .arg(className(popupObject)));
        }
        return;
    }
    g_window = window;
    g_area = window->findChild<QQuickItem *>(QStringLiteral("marginCloseArea"));
    if (g_canary)
        delete g_canary.data();
    g_canary = new MarginCanary(pushLine);
    g_canary->setParentItem(content);
    g_canary->setPosition(QPointF(-kEdgeHitSlop, -kEdgeHitSlop));
    g_canary->setWidth(content->width() + 2 * kEdgeHitSlop);
    g_canary->setHeight(content->height() + 2 * kEdgeHitSlop);
    if (pushLine) {
        pushLine(QStringLiteral(
                     "check=margin_canary type=attach result=ok content=%1x%2"
                     " area=%3 children=%4 slop=%5")
                     .arg(content->width(), 0, 'f', 0)
                     .arg(content->height(), 0, 'f', 0)
                     .arg(g_area ? 1 : 0)
                     .arg(content->childItems().size())
                     .arg(kEdgeHitSlop));
    }
}

QString probeMarginDetail(QObject *watched, QEvent *event)
{
    if (!event)
        return QString();
    if (event->type() != QEvent::MouseButtonPress
        && event->type() != QEvent::MouseButtonRelease)
        return QString();

    auto *mouse = static_cast<QMouseEvent *>(event);
    auto *watchedWindow = qobject_cast<QQuickWindow *>(watched);

    // Prefer the margin area of the window that got the press; fall back to the
    // popup attached earlier when the press landed on another window.
    // 优先取收到按下的那个窗口的边距区域; 按下落在别的窗口时退回先前挂接的弹层。
    QQuickWindow *popupWindow = watchedWindow;
    QQuickItem *area = nullptr;
    if (watchedWindow && watchedWindow->contentItem()) {
        area = watchedWindow->findChild<QQuickItem *>(
            QStringLiteral("marginCloseArea"));
    }
    if (!area) {
        area = g_area.data();
        popupWindow = g_window.data();
    }

    // A press that landed on the owner window carries owner-local coordinates;
    // map it back into the popup so the hit fields stay comparable.
    // 落在宿主窗口上的按下带的是宿主局部坐标, 这里映射回弹层以保持命中字段可比。
    QPointF popupLocal = mouse->position();
    if (watchedWindow && popupWindow && watchedWindow != popupWindow)
        popupLocal = popupWindow->mapFromGlobal(mouse->globalPosition());

    // Keep the canary exactly over the (overhung) content item even if the popup
    // resized after the attach.
    // 弹层在挂接后改变尺寸时, 让 canary 仍然精确覆盖外扩后的 content item。
    if (g_canary) {
        if (QQuickItem *content = g_canary->parentItem()) {
            g_canary->setWidth(content->width() + 2 * kEdgeHitSlop);
            g_canary->setHeight(content->height() + 2 * kEdgeHitSlop);
        }
    }

    const int areaWidth = area ? int(area->width()) : 0;
    const int areaHeight = area ? int(area->height()) : 0;
    const bool areaContains = popupLocal.x() >= 0 && popupLocal.y() >= 0
                              && popupLocal.x() < areaWidth
                              && popupLocal.y() < areaHeight;

    // Float positions: the printed integer local rounds toward the nearest
    // pixel, so a hit test that actually saw a small negative x still prints 0.
    // 浮点位置: 打印的整数局部坐标四舍五入到最近像素, 因此实际看到略负 x 的
    // 命中测试仍会打印 0。
    const QRect windowGeometry = popupWindow ? popupWindow->geometry() : QRect();
    const qreal windowDpr = popupWindow ? popupWindow->devicePixelRatio() : 0.0;

    QString detail;
    detail += QStringLiteral(
                  " localF=%1,%2 globalF=%3,%4 popupLocalF=%5,%6"
                  " winGeom=%7,%8,%9,%10 dpr=%11")
                  .arg(mouse->position().x(), 0, 'f', 3)
                  .arg(mouse->position().y(), 0, 'f', 3)
                  .arg(mouse->globalPosition().x(), 0, 'f', 3)
                  .arg(mouse->globalPosition().y(), 0, 'f', 3)
                  .arg(popupLocal.x(), 0, 'f', 3)
                  .arg(popupLocal.y(), 0, 'f', 3)
                  .arg(windowGeometry.x())
                  .arg(windowGeometry.y())
                  .arg(windowGeometry.width())
                  .arg(windowGeometry.height())
                  .arg(windowDpr, 0, 'f', 3);
    detail += QStringLiteral(
                  " src=%1 areaEnabled=%2 areaSize=%3x%4 areaContains=%5"
                  " areaVisible=%6 areaEffEnabled=%7 areaHit=%8"
                  " areaContainsMouse=%9 areaWindowMatch=%10")
                  .arg(sourceName(mouse->source()))
                  .arg(area && area->property("enabled").toBool() ? 1 : 0)
                  .arg(areaWidth)
                  .arg(areaHeight)
                  .arg(areaContains ? 1 : 0)
                  .arg(area && area->isVisible() ? 1 : 0)
                  .arg(area && area->isEnabled() ? 1 : 0)
                  .arg(area && area->contains(popupLocal) ? 1 : 0)
                  .arg(area && area->property("containsMouse").toBool() ? 1 : 0)
                  .arg(area && popupWindow && area->window() == popupWindow ? 1
                                                                            : 0);
    detail += QStringLiteral(
                  " canaryVisible=%1 canaryEnabled=%2 canaryHit=%3"
                  " canaryWindowMatch=%4")
                  .arg(g_canary && g_canary->isVisible() ? 1 : 0)
                  .arg(g_canary && g_canary->isEnabled() ? 1 : 0)
                  .arg(g_canary && g_canary->contains(popupLocal) ? 1 : 0)
                  .arg(g_canary && popupWindow && g_canary->window() == popupWindow
                           ? 1
                           : 0);
    if (watchedWindow) {
        detail += QStringLiteral(" grabber=%1 winActive=%2 winVisible=%3")
                      .arg(className(watchedWindow->mouseGrabberItem()))
                      .arg(watchedWindow->isActive() ? 1 : 0)
                      .arg(watchedWindow->isVisible() ? 1 : 0);
    }
    return detail;
}
