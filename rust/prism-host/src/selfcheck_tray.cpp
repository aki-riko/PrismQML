// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// R4-B system tray checks: real tray icon, signal callbacks, menu action,
// action state readback and notification call. No balloon is asserted and the
// icon is hidden before returning.
// R4-B 系统托盘检查：真实托盘图标、信号回调、菜单项、状态读回与通知调用。
// 不断言气泡显示，返回前隐藏图标。

#include "prism_host_shim.h"

#include "prism/SystemTray.h"

#include <QCoreApplication>
#include <QJSValue>
#include <QMetaObject>
#include <QObject>
#include <QVariant>

#include <cstdio>

namespace {

int g_trayFailures = 0;

void trayCheck(const char *name, bool ok, const QString &detail) {
    std::printf("CHECK %-32s %s  %s\n", name, ok ? "PASS" : "FAIL",
                detail.toLocal8Bit().constData());
    std::fflush(stdout);
    if (!ok)
        ++g_trayFailures;
}

QObject *findPrismMenu(prism::SystemTrayIcon &tray) {
    return tray.findChild<QObject *>(QStringLiteral("prismSystemTrayMenu"));
}

struct QmlActionState {
    bool invoked = false;
    bool found = false;
    bool value = false;
};

QmlActionState readQmlActionBool(QObject *menu, const QString &actionId,
                                 const char *propertyName) {
    QmlActionState state;
    if (!menu)
        return state;
    QVariant result;
    // QML functions are registered as taking QVariant, so pass QVariant.
    // QML 函数在元对象里按 QVariant 注册，因此传 QVariant。
    state.invoked = QMetaObject::invokeMethod(
        menu, "getAction", Q_RETURN_ARG(QVariant, result),
        Q_ARG(QVariant, QVariant(actionId)));
    if (!state.invoked)
        return state;
    QObject *action = result.value<QObject *>();
    if (!action && result.canConvert<QJSValue>())
        action = result.value<QJSValue>().toQObject();
    state.found = action != nullptr;
    if (action)
        state.value = action->property(propertyName).toBool();
    return state;
}

}  // namespace

int prism_host_run_tray_checks(prism::SystemTrayIcon &tray) {
    g_trayFailures = 0;

    const bool available = prism::SystemTrayIcon::isAvailable();
    trayCheck("tray available", available,
              QStringLiteral("isAvailable=%1").arg(available));

    // Menu path depends on whether the QML menu was created.
    // 菜单路径取决于 QML 菜单是否创建成功。
    const bool prismMenu = tray.usesPrismMenu();
    std::printf("TRAY_MENU_PATH usesPrismMenu=%d\n", prismMenu ? 1 : 0);

    tray.show();
    QCoreApplication::processEvents();
    std::printf("TRAY_SHOWN show=1\n");

    // Signals are invoked through the meta-object so the whole chain
    // (signal -> Rust callback -> counter) is exercised without a real click.
    // 通过元对象触发信号，完整走通“信号 -> Rust 回调 -> 计数器”链路。
    const QString actionId = QStringLiteral("probe-action");

    const bool activatedInvoked = QMetaObject::invokeMethod(
        &tray, "activated", Qt::DirectConnection, Q_ARG(int, 3));
    const int activatedHits = prism_host_callback_count(6);
    trayCheck("tray activated callback", activatedInvoked && activatedHits == 1,
              QStringLiteral("invoked=%1 hits=%2")
                  .arg(activatedInvoked)
                  .arg(activatedHits));

    const bool messageInvoked = QMetaObject::invokeMethod(
        &tray, "messageClicked", Qt::DirectConnection);
    const int messageHits = prism_host_callback_count(7);
    trayCheck("tray messageClicked callback", messageInvoked && messageHits == 1,
              QStringLiteral("invoked=%1 hits=%2")
                  .arg(messageInvoked)
                  .arg(messageHits));

    const bool actionInvoked = QMetaObject::invokeMethod(
        &tray, "onQmlActionTriggered", Qt::DirectConnection,
        Q_ARG(QString, actionId));
    const int actionHits = prism_host_callback_count(8);
    trayCheck("tray menu action callback", actionInvoked && actionHits == 1,
              QStringLiteral("invoked=%1 hits=%2")
                  .arg(actionInvoked)
                  .arg(actionHits));

    const bool checkedSet = tray.setActionChecked(actionId, true);
    const bool enabledSet = tray.setActionEnabled(actionId, false);
    QObject *menu = findPrismMenu(tray);
    if (prismMenu && menu) {
        const QmlActionState checked = readQmlActionBool(menu, actionId, "checked");
        const QmlActionState enabled = readQmlActionBool(menu, actionId, "enabled");
        trayCheck("tray action checked state", checkedSet && checked.value,
                  QStringLiteral("set=%1 invoked=%2 found=%3 read=%4")
                      .arg(checkedSet)
                      .arg(checked.invoked)
                      .arg(checked.found)
                      .arg(checked.value));
        trayCheck("tray action enabled state", enabledSet && !enabled.value,
                  QStringLiteral("set=%1 invoked=%2 found=%3 read=%4")
                      .arg(enabledSet)
                      .arg(enabled.invoked)
                      .arg(enabled.found)
                      .arg(enabled.value));
    } else {
        std::printf(
            "CHECK tray action state SKIP  native QMenu path has no readback\n");
    }
    // Restore the initial state before hiding.
    // 隐藏前恢复初始状态。
    tray.setActionChecked(actionId, false);
    tray.setActionEnabled(actionId, true);

    // The balloon itself is not asserted; only "no new warnings".
    // 不断言气泡显示，只验证没有新增告警。
    const int warningsBefore = prism_host_warning_count();
    tray.showMessage(QStringLiteral("PrismQML Rust probe"),
                     QStringLiteral("Tray probe message"),
                     prism::MessageIcon::Information, 1200);
    QCoreApplication::processEvents();
    const int warningsAfter = prism_host_warning_count();
    trayCheck("tray show_message no warning", warningsAfter == warningsBefore,
              QStringLiteral("warnings %1->%2")
                  .arg(warningsBefore)
                  .arg(warningsAfter));

    tray.hide();
    QCoreApplication::processEvents();
    std::printf("TRAY_HIDE called=1\n");

    std::printf("%s failures=%d\n",
                g_trayFailures == 0 ? "TRAY_SELFCHECK_OK" : "TRAY_SELFCHECK_FAIL",
                g_trayFailures);
    std::fflush(stdout);
    return g_trayFailures;
}
