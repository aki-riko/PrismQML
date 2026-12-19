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
// The tray callbacks are declared in the fourth bridge module (split out to
// keep every file under the line limit), so its generated header carries their
// definitions here as well.
// 托盘回调声明在第四个桥接模块中（为守住行数上限而拆出），因此其生成头文件
// 在此同样携带它们的定义。
#include "prismqml/src/bridge_services.cxxqt.h"
// The Updater callbacks are declared in the third bridge module (split out to
// keep every file under the line limit), so its generated header carries their
// definitions here as well.
// Updater 回调声明在第三个桥接模块中（为守住行数上限而拆出），因此其生成头
// 文件在此同样携带它们的定义。
#include "prismqml/src/bridge_updater.cxx.h"

#include "prism/App.h"
#include "prism/Logger.h"
#include "prism/QmlObserver.h"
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
#include <QtGlobal>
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

// Resolve the effective log level from PRISM_LOG_LEVEL (mirror of Python's
// resolve_log_level); see cpp/include/prism/Logger.h. The prism_host_ prefix
// keeps this facade out of prism's own headers, matching every other
// crate-owned entry point declared in prism_host_shim.h.
// 从 PRISM_LOG_LEVEL 解析生效日志级别（镜像 Python 的 resolve_log_level）；
// 见 cpp/include/prism/Logger.h。prism_host_ 前缀使它不进入 prism 自己的头
// 文件，与 prism_host_shim.h 声明的其他 crate 自有入口一致。
int prism_host_log_resolve_level() {
    return static_cast<int>(prism::log::resolveLevel());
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
// The semantic mutators below live in prism::SystemTrayIcon itself (C++ side)
// so that both hosts drive the same menu-synchronization rules; this file
// only forwards to them. The native QMenu fallback path keeps its existing
// behavior untouched.
// 下方语义变更方法本体在 prism::SystemTrayIcon（C++ 侧），两个宿主共用同一套
// 菜单同步规则；本文件只负责转发。原生 QMenu 回退路径保持既有行为不变。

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
    tray.setActionText(actionId, text);
}

bool prism_tray_remove_action(prism::SystemTrayIcon &tray,
                              const QString &actionId) {
    return tray.removeAction(actionId);
}

void prism_tray_clear_actions(prism::SystemTrayIcon &tray) {
    tray.clearActions();
}

bool prism_tray_update_action_property(prism::SystemTrayIcon &tray,
                                       const QString &actionId,
                                       const QString &prop,
                                       const QVariant &value) {
    return tray.updateAction(actionId, prop, value);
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
    tray.addMenu(text, icon, childIds, childTexts, childIcons);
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

bool prism_updater_install_strategy(const QString &strategy) {
    // 校验规则是共享自由函数，不读更新器实例 (the rule is a shared free function).
    return prism::validateInstallStrategy(strategy);
}

QString prism_updater_get_install_strategy(const prism::Updater &updater) {
    return updater.installStrategy();
}

void prism_updater_set_install_strategy(const prism::Updater &updater,
                                        const QString &strategy) {
    // setInstallStrategy is a plain member function, not a Qt slot; the
    // bridge passes a shared reference, so const_cast mirrors the stage path.
    // setInstallStrategy 是普通成员函数而非 Qt 槽；桥接传入共享引用，
    // const_cast 与暂存路径同理。
    const_cast<prism::Updater &>(updater).setInstallStrategy(strategy);
}

bool prism_updater_stage_installer_for_next_launch(
    const prism::Updater &updater, const QString &installerPath,
    const QString &silentArgs) {
    // The C++ slot is a public slot (Qt meta-object invocation), not a
    // const member function; the bridge passes a shared reference.
    // C++ 槽是公开槽（经元对象调用），不是 const 成员函数；桥接传入共享引用。
    return const_cast<prism::Updater &>(updater).stageInstallerForNextLaunch(
        installerPath, silentArgs);
}

bool prism_updater_set_preparation_finished_callback(
    const prism::Updater &updater,
    rust::Box<PreparationFinishedCallback> callback) {
    auto holder = std::make_shared<rust::Box<PreparationFinishedCallback>>(
        std::move(callback));
    QObject::connect(&updater, &prism::Updater::installPreparationFinished,
                     &updater, [holder]() { (*holder)->call(); });
    return true;
}

bool prism_updater_set_preparation_failed_callback(
    const prism::Updater &updater,
    rust::Box<PreparationFailedCallback> callback) {
    auto holder = std::make_shared<rust::Box<PreparationFailedCallback>>(
        std::move(callback));
    QObject::connect(&updater, &prism::Updater::installPreparationFailed,
                     &updater, [holder](const QString &reason) {
                         (*holder)->call(reason);
                     });
    return true;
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
