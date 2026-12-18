// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Service facades over prism::Logger / Store / SingleInstance / SystemTray /
// Updater. Split from prism_host_shim.cpp to keep each file under 700 lines.
// prism::Logger / Store / SingleInstance / SystemTray / Updater 的门面。
// 从 prism_host_shim.cpp 拆出，保证单文件不超过 700 行。

#include "prism_host_shim.h"

#include "prismqml/src/bridge.cxxqt.h"
// The Updater callbacks are declared in the third bridge module (split out to
// keep every file under the line limit), so its generated header carries their
// definitions here as well.
// Updater 回调声明在第三个桥接模块中（为守住行数上限而拆出），因此其生成头
// 文件在此同样携带它们的定义。
#include "prismqml/src/bridge_updater.cxx.h"

#include "prism/App.h"
#include "prism/Logger.h"
#include "prism/SingleInstance.h"
#include "prism/Store.h"
#include "prism/SystemTray.h"
#include "prism/Updater.h"

#include <QCoreApplication>
#include <QHash>
#include <QList>
#include <QMetaObject>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariant>
#include <QVariantMap>

#include <cstdint>
#include <cstdio>
#include <functional>
#include <memory>
#include <mutex>
#include <unordered_map>
#include <vector>

// ==================== Logger ====================

void prism_log_debug(const QString &message, const QString &tag) {
    prism::log::debug(message, tag);
}

void prism_log_info(const QString &message, const QString &tag) {
    prism::log::info(message, tag);
}

void prism_log_warning(const QString &message, const QString &tag) {
    prism::log::warning(message, tag);
}

void prism_log_error(const QString &message, const QString &tag) {
    prism::log::error(message, tag);
}

void prism_log_set_level(int level) {
    prism::log::setLevel(static_cast<prism::log::Level>(level));
}

// ==================== SingleInstance ====================

std::unique_ptr<prism::SingleInstance> prism_single_instance_new(
    const QString &appId, rust::Box<SecondInstanceCallback> callback) {
    auto holder = std::make_shared<rust::Box<SecondInstanceCallback>>(
        std::move(callback));
    return std::make_unique<prism::SingleInstance>(
        appId, [holder]() { (*holder)->call(); });
}

bool prism_single_instance_is_running(const prism::SingleInstance &single) {
    return single.isRunning();
}

bool prism_single_instance_set_activate_callback(
    const prism::SingleInstance &single,
    rust::Box<ActivateRequestedCallback> callback) {
    auto holder = std::make_shared<rust::Box<ActivateRequestedCallback>>(
        std::move(callback));
    QObject::connect(&single, &prism::SingleInstance::secondInstanceStarted,
                     &single, [holder]() { (*holder)->call(); });
    return true;
}

QString prism_single_instance_app_id(const prism::SingleInstance &single) {
    return single.appId();
}

void prism_quit() {
    // QCoreApplication::quit() needs a live instance; keep the check here so
    // the Rust facade is safe to call from a 'static callback.
    // QCoreApplication::quit() 需要活动实例；在这里检查，使 Rust 门面可从
    // 'static 回调安全调用。
    if (QCoreApplication *app = QCoreApplication::instance()) {
        app->quit();
    }
}

// ==================== SystemTray ====================

std::size_t prism_app_create_system_tray(prism::App &app, const QString &icon,
                                         const QString &tooltip,
                                         bool menuOnLeftClick) {
    prism::SystemTrayIcon &tray =
        app.createSystemTrayIcon(icon, tooltip, menuOnLeftClick);
    return reinterpret_cast<std::size_t>(&tray);
}

void prism_tray_set_icon(prism::SystemTrayIcon &tray, const QString &icon) {
    tray.setIcon(icon);
}

void prism_tray_set_tool_tip(prism::SystemTrayIcon &tray,
                             const QString &tooltip) {
    tray.setToolTip(tooltip);
}

void prism_tray_add_action(prism::SystemTrayIcon &tray, const QString &text,
                           rust::Box<ActionTriggeredCallback> callback,
                           const QString &actionId, const QString &icon,
                           const QString &shortcut, bool checkable,
                           bool checked, bool enabled, const QString &tooltip) {
    auto holder = std::make_shared<rust::Box<ActionTriggeredCallback>>(
        std::move(callback));
    prism::TrayActionOptions options;
    options.actionId = actionId;
    options.icon = icon;
    options.shortcut = shortcut;
    options.checkable = checkable;
    options.checked = checked;
    options.enabled = enabled;
    options.toolTip = tooltip;
    // The std::function copies the shared_ptr; the Box drops with the tray.
    // std::function 复制 shared_ptr；Box 随托盘销毁而释放。
    tray.addAction(text, [holder]() { (*holder)->call(); }, options);
}

bool prism_tray_set_action_checked(prism::SystemTrayIcon &tray,
                                   const QString &actionId, bool checked) {
    return tray.setActionChecked(actionId, checked);
}

bool prism_tray_set_action_enabled(prism::SystemTrayIcon &tray,
                                   const QString &actionId, bool enabled) {
    return tray.setActionEnabled(actionId, enabled);
}

// ==================== Tray additions (Python parity) 托盘增补（Python 对齐） ====================
//
// The mutations below drive the PrismQML QML menu directly through the
// meta-object system, exactly like Python's SystemTrayMenuMixin drives
// MenuCore methods; prism::SystemTrayIcon does not export them, and the C++
// native QMenu fallback keeps its existing behavior untouched.
// 下方变更经元对象系统直接驱动 PrismQML 的 QML 菜单，与 Python 的
// SystemTrayMenuMixin 驱动 MenuCore 方法的方式一致；prism::SystemTrayIcon
// 未导出它们，C++ 原生 QMenu 回退路径保持既有行为不变。
namespace {

// The QML menu object handle exposed by prism::SystemTrayIcon::qmlMenuObject;
// null on the native QMenu fallback path, where these calls are no-ops — the
// same degraded mode Python already has when no engine is attached.
// prism::SystemTrayIcon::qmlMenuObject 暴露的 QML 菜单对象句柄；原生 QMenu
// 回退路径上为空，此时这些调用是空操作——与 Python 在没有引擎时的既有降级
// 模式相同。
QObject *trayQmlMenu(const prism::SystemTrayIcon &tray) {
    return tray.qmlMenuObject();
}

QVariantMap singleProp(const QString &prop, const QVariant &value) {
    return QVariantMap{{prop, value}};
}

} // namespace

QString prism_tray_tool_tip(const prism::SystemTrayIcon &tray) {
    return tray.toolTip();
}

bool prism_tray_is_visible(const prism::SystemTrayIcon &tray) {
    return tray.isVisible();
}

void prism_tray_set_visible(prism::SystemTrayIcon &tray, bool visible) {
    tray.setVisible(visible);
}

bool prism_tray_supports_messages() {
    return prism::SystemTrayIcon::supportsMessages();
}

void prism_tray_set_action_text(prism::SystemTrayIcon &tray,
                                const QString &actionId, const QString &text) {
    if (QObject *menu = trayQmlMenu(tray)) {
        QMetaObject::invokeMethod(menu, "updateAction", Qt::DirectConnection,
                                  Q_ARG(QVariant, QVariant(actionId)),
                                  Q_ARG(QVariant,
                                        QVariant(singleProp(QStringLiteral("text"),
                                                             QVariant(text)))));
    }
}

void prism_tray_remove_action(prism::SystemTrayIcon &tray,
                              const QString &actionId) {
    if (QObject *menu = trayQmlMenu(tray)) {
        QMetaObject::invokeMethod(menu, "removeAction", Qt::DirectConnection,
                                  Q_ARG(QVariant, QVariant(actionId)));
    }
}

void prism_tray_clear_actions(prism::SystemTrayIcon &tray) {
    if (QObject *menu = trayQmlMenu(tray)) {
        QMetaObject::invokeMethod(menu, "clear", Qt::DirectConnection);
    }
}

void prism_tray_update_action_property(prism::SystemTrayIcon &tray,
                                       const QString &actionId,
                                       const QString &prop,
                                       const QVariant &value) {
    if (QObject *menu = trayQmlMenu(tray)) {
        QMetaObject::invokeMethod(menu, "updateAction", Qt::DirectConnection,
                                  Q_ARG(QVariant, QVariant(actionId)),
                                  Q_ARG(QVariant, QVariant(singleProp(prop, value))));
    }
}

// Data-backed submenu with one level of children, mirroring Python's
// addMenu: child options carry actionId/hasSubmenu flags the way
// _addActionToQml builds them. Children deeper than one level are out of
// scope for this facade method.
// 数据驱动的子菜单，支持一层子项，镜像 Python 的 addMenu：子项选项按
// _addActionToQml 的构造方式携带 actionId/hasSubmenu 标志。比一层更深的
// 子级不在本门面方法的范围内。
void prism_tray_add_submenu(prism::SystemTrayIcon &tray, const QString &text,
                            const QString &icon, const QStringList &childIds,
                            const QStringList &childTexts,
                            const QStringList &childIcons) {
    QObject *menu = trayQmlMenu(tray);
    if (!menu)
        return;
    QList<QVariant> children;
    for (int i = 0; i < childIds.size(); ++i) {
        QVariantMap props;
        if (i < childTexts.size() && !childTexts.at(i).isEmpty())
            props.insert(QStringLiteral("text"), childTexts.at(i));
        if (i < childIcons.size() && !childIcons.at(i).isEmpty())
            props.insert(QStringLiteral("icon"), childIcons.at(i));
        if (!childIds.at(i).isEmpty())
            props.insert(QStringLiteral("actionId"), childIds.at(i));
        children.append(QVariant(props));
    }
    QVariantMap parentProps;
    if (!icon.isEmpty())
        parentProps.insert(QStringLiteral("icon"), icon);
    parentProps.insert(QStringLiteral("text"), text);
    parentProps.insert(QStringLiteral("hasSubmenu"), true);
    QMetaObject::invokeMethod(menu, "addSubmenuActions", Qt::DirectConnection,
                              Q_ARG(QVariant, QVariant(parentProps)),
                              Q_ARG(QVariant, QVariant(icon)),
                              Q_ARG(QVariant, QVariant(children)));
}

bool prism_tray_set_about_to_show_callback(
    const prism::SystemTrayIcon &tray, rust::Box<AboutToShowCallback> callback) {
    auto holder = std::make_shared<rust::Box<AboutToShowCallback>>(
        std::move(callback));
    QObject::connect(&tray, &prism::SystemTrayIcon::aboutToShow, &tray,
                     [holder]() { (*holder)->call(); });
    return true;
}

void prism_tray_add_separator(prism::SystemTrayIcon &tray) {
    tray.addSeparator();
}

void prism_tray_show_message(prism::SystemTrayIcon &tray, const QString &title,
                             const QString &message, int icon, int msecs) {
    tray.showMessage(title, message, static_cast<prism::MessageIcon>(icon),
                     msecs);
}

void prism_tray_show(prism::SystemTrayIcon &tray) { tray.show(); }

void prism_tray_hide(prism::SystemTrayIcon &tray) { tray.hide(); }

bool prism_tray_is_available() { return prism::SystemTrayIcon::isAvailable(); }

bool prism_tray_uses_prism_menu(const prism::SystemTrayIcon &tray) {
    return tray.usesPrismMenu();
}

bool prism_tray_set_activated_callback(
    const prism::SystemTrayIcon &tray, rust::Box<TrayActivatedCallback> callback) {
    auto holder = std::make_shared<rust::Box<TrayActivatedCallback>>(
        std::move(callback));
    QObject::connect(&tray, &prism::SystemTrayIcon::activated, &tray,
                     [holder](int reason) { (*holder)->call(reason); });
    return true;
}

bool prism_tray_set_message_clicked_callback(
    const prism::SystemTrayIcon &tray, rust::Box<MessageClickedCallback> callback) {
    auto holder = std::make_shared<rust::Box<MessageClickedCallback>>(
        std::move(callback));
    QObject::connect(&tray, &prism::SystemTrayIcon::messageClicked, &tray,
                     [holder]() { (*holder)->call(); });
    return true;
}

// ==================== Updater ====================

// The App arrives as the address of the caller's unique_ptr (see
// bridge_updater.rs for why an address rather than a reference crosses here).
// App 以调用方 unique_ptr 的地址过界（原因见 bridge_updater.rs：此处以地址而
// 非引用过界）。
prism::Updater *prism_app_enable_auto_update(std::size_t appAddress,
                                             const QString &repo,
                                             const QString &currentVersion,
                                             const QString &assetKeyword) {
    const auto *app =
        reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    if (!app || !*app)
        return nullptr;
    return (*app)->enableAutoUpdate(repo, currentVersion, assetKeyword);
}

void prism_updater_set_api_base_url(prism::Updater &updater,
                                    const QString &url) {
    updater.setApiBaseUrl(url);
}

QString prism_updater_api_base_url(const prism::Updater &updater) {
    return updater.apiBaseUrl();
}

QString prism_updater_repository(const prism::Updater &updater) {
    return updater.repository();
}

QString prism_updater_current_version(const prism::Updater &updater) {
    return updater.currentVersion();
}

bool prism_updater_require_artifact_digest(const prism::Updater &updater) {
    return updater.requireArtifactDigest();
}

void prism_updater_set_require_artifact_digest(prism::Updater &updater,
                                               bool required) {
    updater.setRequireArtifactDigest(required);
}

void prism_updater_check_for_update(prism::Updater &updater) {
    updater.checkForUpdate();
}

void prism_updater_download_update(prism::Updater &updater,
                                   const QString &url) {
    updater.downloadUpdate(url);
}

bool prism_updater_open_in_browser(prism::Updater &updater,
                                   const QString &url) {
    return updater.openInBrowser(url);
}

bool prism_updater_run_installer_and_quit(prism::Updater &updater,
                                          const QString &installerPath,
                                          const QString &silentArgs) {
    return updater.runInstallerAndQuit(installerPath, silentArgs);
}

bool prism_updater_set_update_available_callback(
    const prism::Updater &updater, rust::Box<UpdateAvailableCallback> callback) {
    auto holder = std::make_shared<rust::Box<UpdateAvailableCallback>>(
        std::move(callback));
    QObject::connect(
        &updater, &prism::Updater::updateAvailable, &updater,
        [holder](const QString &version, const QString &notes,
                 const QString &downloadUrl, const QString &htmlUrl) {
            (*holder)->call(version, notes, downloadUrl, htmlUrl);
        });
    return true;
}

bool prism_updater_set_up_to_date_callback(
    const prism::Updater &updater, rust::Box<UpToDateCallback> callback) {
    auto holder =
        std::make_shared<rust::Box<UpToDateCallback>>(std::move(callback));
    QObject::connect(&updater, &prism::Updater::upToDate, &updater,
                     [holder](const QString &currentVersion) {
                         (*holder)->call(currentVersion);
                     });
    return true;
}

bool prism_updater_set_check_failed_callback(
    const prism::Updater &updater, rust::Box<CheckFailedCallback> callback) {
    auto holder =
        std::make_shared<rust::Box<CheckFailedCallback>>(std::move(callback));
    QObject::connect(&updater, &prism::Updater::checkFailed, &updater,
                     [holder](const QString &error) { (*holder)->call(error); });
    return true;
}

bool prism_updater_set_download_progress_callback(
    const prism::Updater &updater, rust::Box<DownloadProgressCallback> callback) {
    auto holder = std::make_shared<rust::Box<DownloadProgressCallback>>(
        std::move(callback));
    QObject::connect(&updater, &prism::Updater::downloadProgress, &updater,
                     [holder](qint64 received, qint64 total) {
                         (*holder)->call(received, total);
                     });
    return true;
}

bool prism_updater_set_download_finished_callback(
    const prism::Updater &updater, rust::Box<DownloadFinishedCallback> callback) {
    auto holder = std::make_shared<rust::Box<DownloadFinishedCallback>>(
        std::move(callback));
    QObject::connect(&updater, &prism::Updater::downloadFinished, &updater,
                     [holder](const QString &localPath) {
                         (*holder)->call(localPath);
                     });
    return true;
}

bool prism_updater_set_download_failed_callback(
    const prism::Updater &updater, rust::Box<DownloadFailedCallback> callback) {
    auto holder = std::make_shared<rust::Box<DownloadFailedCallback>>(
        std::move(callback));
    QObject::connect(&updater, &prism::Updater::downloadFailed, &updater,
                     [holder](const QString &error) { (*holder)->call(error); });
    return true;
}
