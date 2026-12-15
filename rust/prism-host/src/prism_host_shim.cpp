// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"

#include "prism-host/src/bridge.cxxqt.h"

#include "prism/App.h"
#include "prism/Window.h"
#include "prism/Theme.h"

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

void prism_app_pump_events(const std::unique_ptr<prism::App> &app, int timeoutMs) {
    // The wasm demo polls for lazily created pages between ticks; pumping here
    // keeps that polling on the typed facade instead of a demo-local shim.
    // wasm 示例要在 tick 之间轮询懒加载页面；把轮询放在类型化门面上，避免
    // 示例私带 shim。
    QCoreApplication::processEvents(QEventLoop::AllEvents, timeoutMs);
    // The App handle only keeps the singleton alive; pumping is global.
    // App 句柄仅用于保住单例；泵送本身是进程级的。
    Q_UNUSED(app);
}

namespace {

// Recursively locate a QQuickItem by objectName below the window content root.
// Mirrors the self-check helper so demo and checks share one search.
// 在窗口 content 根之下按 objectName 递归查找 QQuickItem。
// 与自检助手保持一致，使演示与检查共用同一套查找。
QQuickItem *findItemByName(QQuickItem *root, const QString &name) {
    if (!root)
        return nullptr;
    if (root->objectName() == name)
        return root;
    const auto children = root->childItems();
    for (QQuickItem *child : children) {
        if (QQuickItem *hit = findItemByName(child, name))
            return hit;
    }
    return nullptr;
}

} // namespace

// Locate the first created window's QML root, cast to QQuickWindow when it is
// one. The engine's rootObjects() is useless here: QQmlApplicationEngine's
// documented contract (qtdeclarative v6.10.3 qqmlapplicationengine.cpp doc
// comment) is "This will only contain objects loaded via load() or a
// convenience constructor", while prism::Window builds its root with
// QQmlComponent::create() (cpp/src/Window.cpp), which never enters that list.
// Window::rootObject() (cpp/include/prism/Window.h) is the documented accessor.
// The new App::windows() accessor (cpp/include/prism/App.h) hands out the
// window list without touching the private m_windows.
// 定位首个已创建窗口的 QML 根对象，是 QQuickWindow 时转型。引擎 rootObjects()
// 在这里无用：QQmlApplicationEngine 的文档契约（qtdeclarative v6.10.3
// qqmlapplicationengine.cpp 注释原文）是「只包含经 load() 或便捷构造器加载的
// 对象」，而 prism::Window 用 QQmlComponent::create() 建根（cpp/src/Window.cpp），
// 从不进那个列表。Window::rootObject()（cpp/include/prism/Window.h）是文档化的
// 访问器。新增的 App::windows() 访问器（cpp/include/prism/App.h）提供窗口列表
// 而不触碰私有的 m_windows。
QQuickWindow *windowRootOf(const std::unique_ptr<prism::App> &app) {
    Q_UNUSED(app);
    prism::App *instance = prism::App::instance();
    if (!instance)
        return nullptr;
    for (const auto &window : instance->windows()) {
        QObject *root = window ? window->rootObject() : nullptr;
        if (auto *quickWindow = qobject_cast<QQuickWindow *>(root))
            return quickWindow;
    }
    return nullptr;
}

std::size_t prism_app_find_item(const std::unique_ptr<prism::App> &app, const QString &name) {
    QQuickWindow *window = windowRootOf(app);
    QQuickItem *item = window ? findItemByName(window->contentItem(), name)
                              : nullptr;
    return reinterpret_cast<std::size_t>(item);
}

bool prism_app_item_property_bool(const std::unique_ptr<prism::App> &app, std::size_t item,
                                  const QString &prop) {
    QQuickItem *quickItem = reinterpret_cast<QQuickItem *>(item);
    if (!quickItem)
        return false;
    return quickItem->property(prop.toUtf8().constData()).toBool();
}

// The QQuickWindow root of the engine's first window (0 when no window exists
// yet), so Rust can read the root's objectName without a QObjectExt cast.
// 引擎首个窗口的 QQuickWindow 根(尚无窗口时为 0), 供 Rust 侧不经 QObjectExt
// 转型直接读取根对象名。
std::size_t prism_app_root_object(const std::unique_ptr<prism::App> &app) {
    QQuickWindow *window = windowRootOf(app);
    return reinterpret_cast<std::size_t>(window);
}

QString prism_app_object_name(const std::unique_ptr<prism::App> &app, std::size_t object) {
    Q_UNUSED(app);
    auto *target = reinterpret_cast<QObject *>(object);
    return target ? QString::fromUtf8(target->objectName().toUtf8())
                  : QString();
}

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
