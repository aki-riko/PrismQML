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

std::size_t prism_window_root_ptr(prism::Window &window) {
    return reinterpret_cast<std::size_t>(window.rootObject());
}

// Recursive objectName lookup over QQuickItems (mirrors
// prism::Window::findChildByName, WindowNavigation.cpp:381-398: when the
// root is a QQuickWindow it starts from contentItem and recurses over
// childItems; that method is not exported through the Rust facade, so this
// side walks the tree itself). childItems() and not children(): the page
// root is a QQuickItem and children() also contains QObject siblings,
// which would diverge from findChildByName's semantics.
// 递归按 objectName 查找 QQuickItem（镜像 prism::Window::findChildByName，
// WindowNavigation.cpp:381-398：根对象是 QQuickWindow 时从 contentItem
// 开始递归 childItems；该方法未导出到 Rust 门面，故在本侧自行遍历）。
// 只走 childItems 而非 children()：页面根是 QQuickItem，children() 含
// QObject 兄弟节点，语义与 findChildByName 不一致。
static bool has_quick_item_named(QQuickItem *item, const QString &name) {
    if (!item)
        return false;
    if (item->objectName() == name)
        return true;
    const auto children = item->childItems();
    for (QQuickItem *child : children) {
        if (has_quick_item_named(child, name))
            return true;
    }
    return false;
}

bool prism_window_has_item_named(prism::Window &window, const QString &name) {
    QObject *root = window.rootObject();
    if (!root)
        return false;
    QQuickItem *start = nullptr;
    if (auto *win = qobject_cast<QQuickWindow *>(root))
        start = win->contentItem();
    else
        start = qobject_cast<QQuickItem *>(root);
    return has_quick_item_named(start, name);
}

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
