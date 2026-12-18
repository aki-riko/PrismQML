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

#include "prism/App.h"
#include "prism/Logger.h"
#include "prism/QmlObserver.h"
#include "prism/SingleInstance.h"
#include "prism/Store.h"
#include "prism/SystemTray.h"
#include "prism/Updater.h"

#include <QCoreApplication>
#include <QObject>
#include <QString>
#include <QVariant>

#include <cstdint>
#include <cstdio>
#include <functional>
#include <memory>
#include <mutex>
#include <unordered_map>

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

// ==================== Store ====================

namespace {

// Kind codes shared with Rust `StoreValue::from_parts`:
// 0 Null, 1 bool, 2 int, 3 double, 4 QString, 5 qlonglong.
// 与 Rust `StoreValue::from_parts` 共用的 kind 编码：
// 0 Null、1 bool、2 int、3 double、4 QString、5 qlonglong。
struct ValueParts {
    int kind = 0;
    bool boolValue = false;
    int intValue = 0;
    std::int64_t int64Value = 0;
    double realValue = 0.0;
    QString stringValue;
};

ValueParts partsOf(const QVariant &value) {
    ValueParts parts;
    switch (value.typeId()) {
    case QMetaType::Bool:
        parts.kind = 1;
        parts.boolValue = value.toBool();
        break;
    case QMetaType::Int:
        parts.kind = 2;
        parts.intValue = value.toInt();
        break;
    case QMetaType::Double:
        parts.kind = 3;
        parts.realValue = value.toDouble();
        break;
    case QMetaType::QString:
        parts.kind = 4;
        parts.stringValue = value.toString();
        break;
    case QMetaType::LongLong:
        parts.kind = 5;
        parts.int64Value = value.toLongLong();
        break;
    default:
        break;
    }
    return parts;
}

std::mutex g_storeUnwatchMutex;
std::uint64_t g_storeNextToken = 1;
std::unordered_map<std::uint64_t, std::function<void()>> g_storeUnwatch;

}  // namespace

std::unique_ptr<prism::Store> prism_store_new(const QString &name) {
    return std::make_unique<prism::Store>(name);
}

void prism_store_define(prism::Store *store, const QString &key) {
    store->define(key);
}

void prism_store_define_bool(prism::Store *store, const QString &key,
                             bool value) {
    store->define(key, QVariant(value));
}

void prism_store_define_i32(prism::Store *store, const QString &key, int value) {
    store->define(key, QVariant(value));
}

void prism_store_define_i64(prism::Store *store, const QString &key,
                            std::int64_t value) {
    store->define(key, QVariant(static_cast<qlonglong>(value)));
}

void prism_store_define_f64(prism::Store *store, const QString &key,
                            double value) {
    store->define(key, QVariant(value));
}

void prism_store_define_string(prism::Store *store, const QString &key,
                               const QString &value) {
    store->define(key, QVariant(value));
}

void prism_store_set_bool(prism::Store *store, const QString &key, bool value,
                          bool force) {
    store->set(key, QVariant(value), force);
}

void prism_store_set_i32(prism::Store *store, const QString &key, int value,
                         bool force) {
    store->set(key, QVariant(value), force);
}

void prism_store_set_i64(prism::Store *store, const QString &key,
                         std::int64_t value, bool force) {
    store->set(key, QVariant(static_cast<qlonglong>(value)), force);
}

void prism_store_set_f64(prism::Store *store, const QString &key, double value,
                         bool force) {
    store->set(key, QVariant(value), force);
}

void prism_store_set_string(prism::Store *store, const QString &key,
                            const QString &value, bool force) {
    store->set(key, QVariant(value), force);
}

void prism_store_set_null(prism::Store *store, const QString &key, bool force) {
    store->set(key, QVariant(), force);
}

int prism_store_get_kind(const prism::Store *store, const QString &key) {
    return partsOf(store->get(key)).kind;
}

bool prism_store_get_bool(const prism::Store *store, const QString &key) {
    return store->get(key).toBool();
}

int prism_store_get_i32(const prism::Store *store, const QString &key) {
    return store->get(key).toInt();
}

std::int64_t prism_store_get_i64(const prism::Store *store,
                                 const QString &key) {
    return store->get(key).toLongLong();
}

double prism_store_get_f64(const prism::Store *store, const QString &key) {
    return store->get(key).toDouble();
}

QString prism_store_get_string(const prism::Store *store, const QString &key) {
    return store->get(key).toString();
}

void prism_store_reset(prism::Store *store, const QString &key) {
    store->reset(key);
}

std::unique_ptr<prism::BatchGuard> prism_store_batch(prism::Store *store) {
    return std::make_unique<prism::BatchGuard>(store);
}

std::uint64_t prism_store_watch(prism::Store *store, const QString &key,
                                rust::Box<WatchCallback> callback) {
    auto holder =
        std::make_shared<rust::Box<WatchCallback>>(std::move(callback));
    auto unwatch = store->watch(
        key, [holder](const QVariant &newValue, const QVariant &oldValue) {
            const ValueParts n = partsOf(newValue);
            const ValueParts o = partsOf(oldValue);
            (*holder)->call(n.kind, n.boolValue, n.intValue, n.int64Value,
                            n.realValue, n.stringValue, o.kind, o.boolValue,
                            o.intValue, o.int64Value, o.realValue,
                            o.stringValue);
        });
    std::lock_guard<std::mutex> lock(g_storeUnwatchMutex);
    const std::uint64_t token = g_storeNextToken++;
    g_storeUnwatch.emplace(token, std::move(unwatch));
    return token;
}

std::uint64_t prism_store_watch_all(
    prism::Store *store, rust::Box<GlobalWatchCallback> callback) {
    auto holder = std::make_shared<rust::Box<GlobalWatchCallback>>(
        std::move(callback));
    auto unwatch = store->watchAll(
        [holder](const QString &key, const QVariant &newValue,
                 const QVariant &oldValue) {
            const ValueParts n = partsOf(newValue);
            const ValueParts o = partsOf(oldValue);
            (*holder)->call(key, n.kind, n.boolValue, n.intValue,
                            n.int64Value, n.realValue, n.stringValue, o.kind,
                            o.boolValue, o.intValue, o.int64Value, o.realValue,
                            o.stringValue);
        });
    std::lock_guard<std::mutex> lock(g_storeUnwatchMutex);
    const std::uint64_t token = g_storeNextToken++;
    g_storeUnwatch.emplace(token, std::move(unwatch));
    return token;
}

void prism_store_unwatch(std::uint64_t token) {
    std::function<void()> unwatch;
    {
        std::lock_guard<std::mutex> lock(g_storeUnwatchMutex);
        auto it = g_storeUnwatch.find(token);
        if (it == g_storeUnwatch.end())
            return;
        unwatch = std::move(it->second);
        g_storeUnwatch.erase(it);
    }
    if (unwatch)
        unwatch();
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

prism::Updater *prism_app_enable_auto_update(prism::App &app,
                                             const QString &repo,
                                             const QString &currentVersion,
                                             const QString &assetKeyword) {
    return app.enableAutoUpdate(repo, currentVersion, assetKeyword);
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
