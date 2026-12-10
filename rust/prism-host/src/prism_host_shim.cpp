// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"

#include "prism-host/src/lib.cxxqt.h"

#include "prism/App.h"
#include "prism/Window.h"
#include "prism/Theme.h"
#include "prism/Logger.h"
#include "prism/Store.h"
#include "prism/SingleInstance.h"
#include "prism/SystemTray.h"
#include "prism/Updater.h"

#include <QCoreApplication>

#include <cstdint>
#include <functional>
#include <mutex>
#include <unordered_map>
#include <QDir>
#include <QEventLoop>
#include <QFile>
#include <QImage>
#include <QJSValue>
#include <QMetaObject>
#include <QPixmap>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QScreen>
#include <QSet>
#include <QSysInfo>
#include <QTimer>
#include <QtGlobal>

#include <cstdio>
#include <iterator>
#include <memory>
#include <optional>

#if defined(Q_OS_WIN)
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#endif

// ==================== Typed host facade 类型化宿主门面 ====================

std::unique_ptr<prism::App> prism_app_new(const QString &importPath,
                                          const QString &configPath,
                                          bool persist,
                                          bool hasPersist) {
    // prism::App takes argv by reference; the probe process name is enough.
    // prism::App 以引用接收 argv；使用进程名即可。
    static int argc = 1;
    static char appName[] = "prism-host";
    static char *argv[] = {appName, nullptr};
    const std::optional<bool> persistValue =
        hasPersist ? std::optional<bool>(persist) : std::nullopt;
    return std::make_unique<prism::App>(argc, argv, importPath, true,
                                        configPath, persistValue);
}

std::size_t prism_app_create_window(prism::App &app, int kind) {
    prism::Window &window =
        app.createWindow(static_cast<prism::WindowType>(kind));
    return reinterpret_cast<std::size_t>(&window);
}

int prism_app_exec(prism::App &app) { return app.exec(); }

bool prism_app_register_object(prism::App &app, const QString &name,
                               QObject &object) {
    auto *engine = app.engine();
    if (!engine)
        return false;

    // Ownership transfers to the engine; the caller must not delete the object
    // after registration (documented as `# Safety` on App::register_object).
    // 所有权交给引擎；注册后调用方不得删除对象（见 App::register_object 的
    // `# Safety` 契约）。
    object.setParent(engine);
    engine->rootContext()->setContextProperty(name, &object);
    return true;
}

void prism_window_set_title(prism::Window &window, const QString &title) {
    window.setWindowTitle(title);
}

void prism_window_resize(prism::Window &window, int width, int height) {
    window.resize(width, height);
}

void prism_window_set_splash(prism::Window &window, bool enabled,
                             const QString &icon, const QString &title,
                             const QString &subtitle) {
    window.setSplash(enabled, icon, title, subtitle);
}

int prism_window_add_page(prism::Window &window, const QString &url,
                          const QString &icon, const QString &text,
                          int position, bool selectable, bool visible,
                          const QString &parentText) {
    return window.addPage(url, icon, text,
                          static_cast<prism::NavPosition>(position),
                          selectable, visible, parentText);
}

void prism_window_navigate_to(prism::Window &window, int index) {
    window.navigateTo(index);
}

void prism_window_show(prism::Window &window) { window.show(); }

void prism_app_set_application_icon(prism::App &app, const QString &icon,
                                    bool colored) {
    app.setApplicationIcon(icon, colored);
}

void prism_window_set_translated_title(prism::Window &window,
                                       const QString &key) {
    window.setTranslatedWindowTitle(key);
}

void prism_window_set_icon(prism::Window &window, const QString &url,
                           bool colored) {
    window.setWindowIcon(url, colored);
}

void prism_window_set_caption_action(prism::Window &window,
                                     const QString &icon,
                                     const QString &tooltip, bool enabled,
                                     bool visible) {
    window.setCaptionAction(icon, tooltip, enabled, visible);
}

void prism_window_clear_caption_action(prism::Window &window) {
    window.clearCaptionAction();
}

int prism_window_add_translated_page(prism::Window &window, const QString &url,
                                     const QString &icon,
                                     const QString &translationKey,
                                     int position, bool selectable,
                                     bool visible, const QString &parentText) {
    return window.addTranslatedPage(
        url, icon, translationKey, static_cast<prism::NavPosition>(position),
        selectable, visible, parentText);
}

int prism_window_add_group(prism::Window &window, const QString &text,
                           const QString &icon, int position, bool visible) {
    return window.addGroup(text, icon,
                           static_cast<prism::NavPosition>(position), visible);
}

int prism_window_add_translated_group(prism::Window &window,
                                      const QString &translationKey,
                                      const QString &icon, bool visible) {
    return window.addTranslatedGroup(translationKey, icon, visible);
}

void prism_window_set_translated_splash(prism::Window &window, bool enabled,
                                        const QString &icon,
                                        const QString &titleKey,
                                        const QString &subtitleKey) {
    window.setTranslatedSplash(enabled, icon, titleKey, subtitleKey);
}

bool prism_window_go_back(prism::Window &window) { return window.goBack(); }

bool prism_window_can_go_back(prism::Window &window) {
    return window.canGoBack();
}

bool prism_window_has_previous_page(prism::Window &window) {
    return window.hasPreviousPage();
}

bool prism_window_is_valid(prism::Window &window) { return window.isValid(); }

void prism_close_event_ignore(prism::WindowCloseEvent &event) {
    event.ignore();
}

void prism_close_event_request_hide(prism::WindowCloseEvent &event) {
    event.requestHideOnClose();
}

bool prism_window_set_bottom_callback(
    prism::Window &window, rust::Box<BottomClickedCallback> callback) {
    // std::function requires a copyable callable; the shared_ptr keeps the
    // move-only rust::Box alive and drops it with the last copy.
    // std::function 要求可拷贝的 callable；shared_ptr 持有 move-only 的
    // rust::Box，并在最后一个副本析构时释放它。
    auto holder = std::make_shared<rust::Box<BottomClickedCallback>>(
        std::move(callback));
    window.onBottomItemClicked(
        [holder](int index) { (*holder)->call(index); });
    return true;
}

bool prism_window_set_caption_callback(
    prism::Window &window, rust::Box<CaptionActionCallback> callback) {
    auto holder = std::make_shared<rust::Box<CaptionActionCallback>>(
        std::move(callback));
    window.onCaptionActionTriggered([holder]() { (*holder)->call(); });
    return true;
}

bool prism_window_set_closing_callback(
    prism::Window &window, rust::Box<ClosingCallback> callback) {
    auto holder = std::make_shared<rust::Box<ClosingCallback>>(
        std::move(callback));
    window.onClosing([holder](prism::WindowCloseEvent &event) {
        (*holder)->call(event);
    });
    return true;
}

bool prism_app_set_pause_callback(prism::App &app,
                                 rust::Box<PauseCallback> callback) {
    auto holder =
        std::make_shared<rust::Box<PauseCallback>>(std::move(callback));
    app.onPause([holder]() { (*holder)->call(); });
    return true;
}

bool prism_app_set_resume_callback(prism::App &app,
                                  rust::Box<ResumeCallback> callback) {
    auto holder =
        std::make_shared<rust::Box<ResumeCallback>>(std::move(callback));
    app.onResume([holder]() { (*holder)->call(); });
    return true;
}

void prism_set_theme(int theme) {
    prism::setTheme(static_cast<prism::Theme>(theme));
}

int prism_get_theme() { return static_cast<int>(prism::getTheme()); }

void prism_set_skin(int skin) {
    prism::setSkin(static_cast<prism::Skin>(skin));
}

int prism_get_skin() { return static_cast<int>(prism::getSkin()); }

bool prism_is_dark() { return prism::isDark(); }

void prism_set_accent_color(const QString &color) {
    prism::setAccentColor(color);
}

QString prism_get_accent_color() { return prism::getAccentColor(); }

void prism_set_reduce_motion(bool enabled) {
    prism::setReduceMotion(enabled);
}

bool prism_is_reduce_motion() { return prism::isReduceMotion(); }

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

struct ValueParts {
    int kind = 0;
    bool boolValue = false;
    int intValue = 0;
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
            (*holder)->call(n.kind, n.boolValue, n.intValue, n.realValue,
                            n.stringValue, o.kind, o.boolValue, o.intValue,
                            o.realValue, o.stringValue);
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
            (*holder)->call(key, n.kind, n.boolValue, n.intValue, n.realValue,
                            n.stringValue, o.kind, o.boolValue, o.intValue,
                            o.realValue, o.stringValue);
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
