// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"

#include "prismqml/src/bridge.cxxqt.h"
// The window/model/route callbacks this translation unit invokes are declared
// in bridge_services' bridge module now, so their generated C++ struct (and
// its call()) only exists there.
// 本翻译单元调用的窗口/模型/路由回调现已声明在 bridge_services 的桥接模块中，
// 其生成的 C++ 结构体（及 call()）只在那里存在。
#include "prismqml/src/bridge_services.cxxqt.h"

#include "prism/App.h"
#include "prism/Window.h"
#include "prism/Theme.h"
#include "UpdateSlots_p.h"

#include <QCoreApplication>
#include <QFileInfo>
#include <QStringList>
#if defined(Q_OS_ANDROID)
#include <android/log.h>
#endif

#include <cstdint>
#include <functional>
#include <mutex>
#include <unordered_map>
#include <QDir>
#include <QDirIterator>
#include <QQmlComponent>
#include <QQmlEngine>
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

namespace {
// Absolute path of the running executable, resolved without a QCoreApplication:
// the dual-slot entry hook runs before prism::App exists, and QApplication's
// applicationFilePath() would be empty there. Python's equivalent default is
// sys.executable, which the slot rule resolves the same way. Empty when the
// platform call fails, which makes the caller skip the redirect.
// 运行中可执行文件的绝对路径，不依赖 QCoreApplication 解析：双槽入口钩子跑在
// prism::App 之前，那时 QApplication 的 applicationFilePath() 还是空的。Python
// 的等价默认值是 sys.executable，槽规则对两者的解析方式相同。平台调用失败时返回
// 空串，调用方据此跳过切换。
QString prismHostExecutablePath() {
#if defined(Q_OS_WIN)
    wchar_t buffer[MAX_PATH * 3] = {};
    const DWORD length =
        GetModuleFileNameW(nullptr, buffer, static_cast<DWORD>(std::size(buffer)));
    if (length == 0 || length >= std::size(buffer))
        return QString();
    return QString::fromWCharArray(buffer, static_cast<int>(length));
#else
    return QString();
#endif
}
}  // namespace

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

// ==================== Install-strategy entry hook 安装策略入口钩子 ====================

// Dual-slot slot redirect at startup, mirroring Python's App constructor hook
// (window/app.py auto_update_slot_redirect). Returns true when the caller must
// exit without starting the app; only meaningful on Windows.
// `arguments` are forwarded to the target slot process — the equivalents of
// Python's sys.argv[1:], which Python's redirect_to_active_update_slot forwards
// verbatim. Passing them through matters: a slot relaunch that drops e.g. an
// open-with file argument would behave differently from the original process.
// `slotRedirectEnabled` mirrors Python's `auto_update_slot_redirect` parameter
// and defaults to enabled.
// 启动期的双槽切换，镜像 Python 的 App 构造钩子（window/app.py
// auto_update_slot_redirect）。返回 true 表示调用方必须直接退出而不启动应用；
// 仅对 Windows 有意义。`arguments` 转发给目标槽进程——对应 Python 的
// sys.argv[1:]，Python 的 redirect_to_active_update_slot 原样转发它。转发很
// 重要：槽重启若丢掉例如"用某程序打开"的文件参数，行为就与原进程不同。
// `slotRedirectEnabled` 镜像 Python 的 `auto_update_slot_redirect` 参数，默认开启。
bool prism_app_redirect_to_active_update_slot(const QStringList &arguments,
                                              bool slotRedirectEnabled) {
    if (!slotRedirectEnabled)
        return false;
    // Resolve the running executable rather than the App's fixed argv0 string:
    // the slot rule reads the parent directory name ("slot-a"/"slot-b"), which
    // a synthetic argv0 never carries. QCoreApplication::applicationFilePath()
    // is unavailable this early (the check runs before prism::App exists), so
    // the platform API is called directly, matching Python's sys.executable.
    // 解析真正的可执行文件而不是 App 固定的 argv0 字符串：槽规则读父目录名
    // （"slot-a"/"slot-b"），合成 argv0 永远不带它。此刻 prism::App 还不存在，
    // QCoreApplication::applicationFilePath() 不可用，故直接调平台 API，
    // 对应 Python 的 sys.executable。
    const QString executable = prismHostExecutablePath();
    if (executable.isEmpty())
        return false;
    return prism::update_slots::redirectToActiveUpdateSlot(arguments, executable);
}

// The forwarded arguments of a slot redirect, resolved against the recorded
// argv0 and validated with QFileInfo before use (the Rust side passes strings).
// 槽切换转发的参数：按记录的 argv0 解析并用 QFileInfo 校验后使用
// （Rust 侧传入的是字符串）。
static QString resolveRedirectTarget(const QString &path) {
    const QString resolved = QDir(path).absoluteFilePath(path);
    return QFileInfo(resolved).isFile() ? resolved : QString();
}

bool prism_app_start_slot_executable(const QString &targetPath,
                                     const QStringList &arguments) {
    const QString resolved = resolveRedirectTarget(targetPath);
    if (resolved.isEmpty())
        return false;
    return prism::update_slots::startSlotExecutable(resolved, arguments);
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
    return prism_register_handle(item);
}

bool prism_app_item_property_bool(const std::unique_ptr<prism::App> &app,
                                  std::size_t handle, const QString &prop) {
    Q_UNUSED(app);
    auto *quickItem = qobject_cast<QQuickItem *>(prism_resolve_handle(handle));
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
    return prism_register_handle(window);
}

// Property writes take handle-table ids resolved through the shared table in
// shim_rootqml.cpp; an unknown or destroyed handle is a silent no-op because
// QML bindings simply never see the write.
// 属性写入接收经 shim_rootqml.cpp 共享句柄表解析的 id；未知或已销毁的句柄是
// 静默空操作，因为 QML 绑定根本看不到这次写入。
void prism_object_set_property_bool(std::size_t handle, const QString &prop, bool value) {
    auto *target = prism_resolve_handle(handle);
    if (target)
        target->setProperty(prop.toUtf8().constData(), value);
}

void prism_object_set_property_int(std::size_t handle, const QString &prop, int value) {
    auto *target = prism_resolve_handle(handle);
    if (target)
        target->setProperty(prop.toUtf8().constData(), value);
}

void prism_object_set_property_real(std::size_t handle, const QString &prop, double value) {
    auto *target = prism_resolve_handle(handle);
    if (target)
        target->setProperty(prop.toUtf8().constData(), value);
}

void prism_object_set_property_string(std::size_t handle, const QString &prop,
                                      const QString &value) {
    auto *target = prism_resolve_handle(handle);
    if (target)
        target->setProperty(prop.toUtf8().constData(), value);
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

void prism_window_set_splash_enabled(prism::Window &window, bool enabled) {
    window.setSplashEnabled(enabled);
}

void prism_window_configure_splash(prism::Window &window, const QString &icon,
                                   const QString &title,
                                   const QString &subtitle) {
    window.showSplash(icon, title, subtitle);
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

bool prism_window_ensure_page(prism::Window &window, int index) {
    return window.ensurePageVisible(index);
}

bool prism_window_has_page(prism::Window &window, int index) {
    return window.hasPage(index);
}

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

// Android probe page diagnostics - FAILURE-TIME forensics only (called
// from the page-FAIL branch; see prism_host_shim.h). Bypasses the Qt
// message handler chain and writes every line to logcat under the
// RUST_HOST_ANDROID tag (CI run 49784815456: the page-load reason never
// appeared through the handler chain).
// Android 探针页诊断：绕过 Qt 消息处理器链路，每行直接以
// RUST_HOST_ANDROID tag 写 logcat（CI run 49784815456：页面加载失败原因
// 始终未出现；处理器链路可能丢弃或重排了它）。
static void androidProbeDiagLog(const QString &line) {
#if defined(Q_OS_ANDROID)
    __android_log_print(ANDROID_LOG_INFO, "RUST_HOST_ANDROID", "%s",
                        qPrintable(line));
#else
    // Non-android targets compile the same shim; the diagnostic log is
    // Android-only.
    // 非 android 目标也编译同一 shim；诊断日志仅 android 有效。
    Q_UNUSED(line);
#endif
}

void prism_android_probe_page_diag(prism::Window &window) {
#if !defined(Q_OS_ANDROID)
    // The diagnostic body is Android-only (logcat); keep it out of the
    // Windows/iOS builds entirely.
    // 诊断本体仅 android 有效（logcat）；Windows/iOS 构建完全不编译它。
    Q_UNUSED(window);
#else
    Q_UNUSED(window);
    // 1) Does the resource exist at the expected qrc path?
    // 1) 期望的 qrc 路径上资源是否存在？
    const QString pageUrl = QStringLiteral(":/qt/qml/AndroidProbePage.qml");
    androidProbeDiagLog(QStringLiteral("diag qrc exists(%1) = %2")
                            .arg(pageUrl)
                            .arg(QFile::exists(pageUrl) ? QStringLiteral("true")
                                                        : QStringLiteral("false")));
    // 2) What is actually under /qt/qml? (first 30 entries)
    // 2) /qt/qml 下实际有什么？（前 30 项）
    QDir qrcDir(QStringLiteral(":/qt/qml"));
    const QStringList entries = qrcDir.entryList(QDir::Files | QDir::Dirs | QDir::NoDotAndDotDot);
    androidProbeDiagLog(QStringLiteral("diag qrc /qt/qml entries(%1) = %2")
                            .arg(entries.size())
                            .arg(entries.mid(0, 30).join(QLatin1Char('|'))));
    // 2b) Where did the probe page actually land? Walk the whole qrc tree
    // and print every entry containing "ProbePage" (CI run 49789353995:
    // the resource was packaged but not at the expected path).
    // 2b) 探针页实际落在哪里？遍历整个 qrc 树，打印每个含 "ProbePage"
    // 的条目（CI run 49789353995：资源打进了包但不在期望路径）。
    QDirIterator it(QStringLiteral(":/"), QDir::Files | QDir::Dirs | QDir::NoDotAndDotDot,
                    QDirIterator::Subdirectories);
    int probePageHits = 0;
    while (it.hasNext() && probePageHits < 30) {
        const QString filePath = it.next();
        if (filePath.contains(QLatin1String("ProbePage"))) {
            androidProbeDiagLog(QStringLiteral("diag qrc ProbePage entry: %1").arg(filePath));
            ++probePageHits;
        }
    }
    androidProbeDiagLog(QStringLiteral("diag qrc ProbePage hits(%1)").arg(probePageHits));
    // 3) Rebuild the page component with the same engine and URL; print
    //    the status and every error (WindowNavigation.cpp:312-320 does the
    //    same construction for the real page load). The engine comes from
    //    prism::App::instance() (Window keeps m_engine private).
    // 3) 用同一 engine 与 URL 重建页面组件；打印 status 与每条 error
    //    （WindowNavigation.cpp:312-320 对真实页面加载做同样构造）。引擎经
    //    prism::App::instance() 取得（Window 的 m_engine 是私有的）。
    prism::App *app = prism::App::instance();
    QQmlEngine *engine = app ? app->engine() : nullptr;
    if (!engine) {
        androidProbeDiagLog(QStringLiteral("diag engine = null"));
        return;
    }
    QQmlComponent comp(engine, QUrl(QStringLiteral("qrc:/qt/qml/AndroidProbePage.qml")));
    androidProbeDiagLog(QStringLiteral("diag component status = %1").arg(static_cast<int>(comp.status())));
    const QList<QQmlError> errors = comp.errors();
    androidProbeDiagLog(QStringLiteral("diag component errors(%1)").arg(errors.size()));
    for (const QQmlError &error : errors)
        androidProbeDiagLog(QStringLiteral("diag error: %1").arg(error.toString()));
#endif  // Q_OS_ANDROID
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

// Raw address: cxx has no QObject* bridge type; the ownership contract is the
// window handle, and callers cast the address back themselves.
// 返回裸地址：cxx 没有 QObject* 桥接类型；所有权契约由窗口句柄承担，
// 调用方自行把地址转回对象。
std::size_t prism_window_root_object(prism::Window &window) {
    return prism_register_handle(window.rootObject());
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
