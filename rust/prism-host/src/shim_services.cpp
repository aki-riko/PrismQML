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

// Installed store-facade entries: raw store address -> raw facade address,
// for the remove-on-drop path. GUI-thread only, like every store entry.
// 已安装的 store 门面条目：裸 store 地址 -> 裸门面地址，供 drop 时移除路径
// 使用。仅在 GUI 线程访问，与所有 store 条目相同。
std::unordered_map<std::uintptr_t, std::uintptr_t> g_storeFacadeEntries;
// Facade handle-table id -> facade address, for snapshot global resolution.
// 门面句柄表 id -> 门面地址，供快照全局函数解析。
std::unordered_map<std::uintptr_t, std::uintptr_t> g_storeFacadeHandles;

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

// ==================== Store QML facade Store 的 QML 门面 ====================
//
// Install path for Store::register_qml: connect this store's Qt changed
// signal to the facade QObject's QML changed signal (a direct
// QObject::connect, mirroring Python's StoreObject forwarding its
// StoreSignals.changed), stash the raw store address into the facade's Rust
// backing struct for its invokables, and register the facade as context
// property `name`. Returns whether registration succeeded.
// Store::register_qml 的安装路径：把本 store 的 Qt changed 信号连到门面
// QObject 的 QML changed 信号（直接的 QObject::connect，镜像 Python 中
// StoreObject 转发其 StoreSignals.changed），把裸 store 地址存入门面的 Rust
// 后备结构体供其 invokable 使用，并把门面注册为上下文属性 `name`。返回注册
// 是否成功。
// The generated QObject type and its Rust backing struct live in this bridge
// module's own cxx-qt headers; include them through the cxx-qt build's
// include path like every other shim TU.
// 生成的 QObject 类型与其 Rust 后备结构体位于本桥接模块自己的 cxx-qt 头文件
// 中；像其他 shim 翻译单元一样经 cxx-qt 构建的包含路径引入。
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include "prismqml/src/store_qml.cxxqt.h"

bool prism_store_facade_install(std::size_t appAddress, prism::Store *store,
                                const QString &name, std::size_t facadeHandle,
                                StoreQmlFacade *facade) {
    const auto *app =
        reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
    if (!engine || !store || !facade)
        return false;
    // The Rust backing struct lives inside the generated QObject; writing the
    // store address there is safe because the engine takes ownership of the
    // facade within this call and never moves the Rust struct afterwards.
    // The struct is opaque to this TU (cxx bridges it as rust::Opaque), so
    // the write goes through the bridge-owned setter that sees the real
    // definition (implemented in store_qml.rs).
    // Rust 后备结构体位于生成的 QObject 内部；在这里写入 store 地址是安全的，
    // 因为引擎在本次调用内接管门面对象，之后不再移动该 Rust 结构体。该结构体
    // 对本翻译单元不透明（cxx 将其桥接为 rust::Opaque），因此写入经由能看到
    // 真实定义的桥接侧 setter 完成（实现在 store_qml.rs）。
    prism_store_facade_set_ptr(*facade,
                               reinterpret_cast<std::uintptr_t>(store),
                               facadeHandle);
    // Forward the store's Qt changed signal to the facade QML signal. The
    // receiver-context connect keeps both alive until their owners go away,
    // mirroring Python's StoreObject._forward_changed.
    // 把 store 的 Qt changed 信号转发到门面的 QML 信号。带接收者上下文的
    // connect 让两者存活到各自所有者消失，镜像 Python 的
    // StoreObject._forward_changed。
    QObject::connect(store->qtSignals(), &prism::StoreSignals::changed, facade,
                     [facade](const QString &key, const QVariant &newValue,
                              const QVariant &oldValue) {
                         facade->changed(key, newValue, oldValue);
                     });
    engine->rootContext()->setContextProperty(name, facade);
    g_storeFacadeEntries.emplace(
        std::make_pair(reinterpret_cast<std::uintptr_t>(store),
                       reinterpret_cast<std::uintptr_t>(facade)));
    // Also key the entry by the facade's handle-table id so snapshot globals
    // can resolve it; both keys point at the same pair.
    // 同时以门面的句柄表 id 为键登记条目，使快照全局函数能解析它；两个键指向
    // 同一对对象。
    g_storeFacadeHandles.emplace(
        std::make_pair(facadeHandle, reinterpret_cast<std::uintptr_t>(facade)));
    return true;
}

// Construct one facade QObject; the caller (register_qml) pins it and hands
// it to install(), which reparents it into the engine context.
// 构造一个门面 QObject；调用方（register_qml）固定它并交给 install()，后者把
// 它重设父对象进引擎上下文。
StoreQmlFacade *prism_store_facade_create() { return new StoreQmlFacade(); }

bool prism_store_facade_remove(prism::Store *store) {
    if (!store)
        return false;
    return g_storeFacadeEntries.erase(
               reinterpret_cast<std::uintptr_t>(store)) > 0;
}

// QVariant-typed store access for the QML facade invokables: get returns an
// invalid QVariant for missing keys (Rust maps it to None/empty), set mirrors
// prism::Store::set, and snapshot copies values() into parallel lists.
// 供 QML 门面 invokable 使用的 QVariant 型 store 访问：get 对缺失键返回无效
// QVariant（Rust 侧映射为 None/空），set 镜像 prism::Store::set，snapshot 把
// values() 复制为平行列表。
QVariant prism_store_get_variant(prism::Store *store, const QString &key) {
    return store ? store->get(key) : QVariant();
}

void prism_store_set_variant(prism::Store *store, const QString &key,
                             const QVariant &value, bool force) {
    if (store)
        store->set(key, value, force);
}

// The two calls below read the same QHash twice; both run synchronously on
// the GUI thread, so the pairs stay consistent. Handles are keyed by the
// facade's handle-table id in g_storeFacadeHandles.
// 下方两个调用对同一 QHash 读两次；两者同步运行于 GUI 线程，因此键值对保持
// 一致。句柄以门面的句柄表 id 为键存于 g_storeFacadeHandles。
prism::Store *storeForFacadeHandle(std::size_t handle) {
    const auto entry = g_storeFacadeHandles.find(handle);
    if (entry == g_storeFacadeHandles.end())
        return nullptr;
    const auto storeEntry =
        g_storeFacadeEntries.find(entry->second);
    if (storeEntry == g_storeFacadeEntries.end())
        return nullptr;
    return reinterpret_cast<prism::Store *>(storeEntry->second);
}

QStringList prism_store_snapshot_keys(std::size_t handle) {
    QStringList result;
    prism::Store *store = storeForFacadeHandle(handle);
    if (!store)
        return result;
    const QHash<QString, QVariant> values = store->values();
    for (auto it = values.cbegin(); it != values.cend(); ++it)
        result.append(it.key());
    return result;
}

QList<QVariant> prism_store_snapshot_values(std::size_t handle) {
    QList<QVariant> result;
    prism::Store *store = storeForFacadeHandle(handle);
    if (!store)
        return result;
    const QHash<QString, QVariant> values = store->values();
    for (auto it = values.cbegin(); it != values.cend(); ++it)
        result.append(it.value());
    return result;
}
