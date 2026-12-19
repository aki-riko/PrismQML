// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Application-owned root QML loading, value-typed context properties and the
// window-control group for app-owned roots. Split from prism_host_shim.cpp so
// each file stays well under the 700-line limit.
// 应用根 QML 加载、值类型上下文属性，以及自定义根窗口的窗口控制组。从
// prism_host_shim.cpp 拆出，保证单文件远低于 700 行上限。

#include "prism_host_shim.h"

#include "prism/App.h"

#include <QCoreApplication>
#include <QThread>
// The header forward-declares `class QObject;`, which would shadow the real
// definition inside this TU; include it explicitly so member access resolves.
// 头文件前向声明的 `class QObject;` 会遮蔽本 TU 内的真定义；显式包含使其成员
// 访问得以解析。
#include <QObject>
#include <QMetaProperty>
#include <QList>
#include <QPointer>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSize>
#include <QVariant>
#include <map>

// applicationDisplayName lives on QGuiApplication, mirroring Python's
// App.setApplicationDisplayName passthrough.
// applicationDisplayName 位于 QGuiApplication，对应 Python 的
// App.setApplicationDisplayName 转发。
#include <QGuiApplication>

namespace {

// ==================== Opaque handle table 不透明句柄表 ====================
//
// Every QObject address that crosses the cxx boundary is registered here as a
// monotonically increasing id backed by a QPointer, so a destroyed object
// becomes an observable failure instead of a dangling dereference. The Rust
// side only ever holds ids; every prism_object_* entry resolves them through
// this table before touching the object.
// 每个过 cxx 边界的 QObject 地址都在此登记为单调递增 id，背后是 QPointer，
// 因此对象销毁变成可观测的失败而不是悬空解引用。Rust 侧只持有 id；每个
// prism_object_* 入口在触碰对象前都经本表解析。
std::size_t g_nextHandleId = 0;
std::map<std::size_t, QPointer<QObject>> g_objectHandles;

std::size_t registerObjectHandle(QObject *object) {
    if (!object)
        return 0;
    const std::size_t id = ++g_nextHandleId;
    g_objectHandles.emplace(id, QPointer<QObject>(object));
    return id;
}

// Resolve one handle id; nullptr when the id is unknown or the object was
// destroyed (QPointer clears itself on destruction).
// 解析一个句柄 id；id 未知或对象已销毁（QPointer 在析构时自行置空）时返回
// nullptr。
QObject *resolveHandle(std::size_t id) {
    const auto entry = g_objectHandles.find(id);
    if (entry == g_objectHandles.end())
        return nullptr;
    return entry->second.data();
}

void clearHandleTable() { g_objectHandles.clear(); }

} // namespace

// Public resolver for other translation units (prism_host_shim.cpp property
// writers). Declared in prism_host_shim.h.
// 供其他翻译单元使用的公开解析器（prism_host_shim.cpp 的属性写入）。在
// prism_host_shim.h 中声明。
QObject *prism_resolve_handle(std::size_t handle) { return resolveHandle(handle); }

// Same lookup for hosts that store the handle-table id but still need the
// QObject* — e.g. the iOS probe's Qt executable, whose C ABI consumer
// reinterprets the exported value as a pointer. Returns nullptr for a dead
// or unknown id, exactly like prism_resolve_handle. Defined only under
// PRISM_HOST_IOS_PROBE (build.rs mirrors the cargo `ios-probe` feature), so
// regular builds never expose the symbol.
// 同样的查找，供保存句柄表 id 但仍需 QObject* 的宿主使用——例如 iOS 探针的
// Qt 可执行体，其 C ABI 消费者把导出值按指针 reinterpret。id 已失效或未知时
// 返回 nullptr，与 prism_resolve_handle 一致。仅在 PRISM_HOST_IOS_PROBE 下
// 定义（build.rs 镜像 cargo `ios-probe` feature），常规构建不暴露该符号。
#ifdef PRISM_HOST_IOS_PROBE
extern "C" QObject *prism_host_resolve_object(std::size_t handle) {
    return resolveHandle(handle);
}
#endif

std::size_t prism_register_handle(QObject *object) {
    return registerObjectHandle(object);
}

#ifdef PRISM_HOST_SELFCHECK
// Self-check only: deliver the pending DeferredDelete events, mirroring what
// a real event loop does when control returns to it. QCoreApplication's
// documentation states that a local loop driven by consecutive processEvents
// calls does not process DeferredDelete, and QObject::deleteLater deletes
// only once control returns to the event loop that queued it; QML destroy()
// goes through deleteLater. The R5 destroyed-handle check calls this entry
// after the QML-side destroy(); every handle call must then fail
// observably. Same mechanism as App::~App's DeferredDelete flush in ac396d44.
// 仅自检使用：投递挂起的 DeferredDelete 事件，镜像真实事件循环在控制权交还时
// 的行为。QCoreApplication 文档写明靠连续 processEvents 推进的本地循环不处理
// DeferredDelete；QObject::deleteLater 只在控制权回到排队它的循环时才删除；
// QML destroy() 走 deleteLater。R5 销毁句柄检查在 QML 侧 destroy() 后调用本
// 入口；此后每个句柄调用都必须可观测地失败。与 ac396d44 中 App::~App 的
// DeferredDelete 冲刷同一机制。
void prism_selfcheck_flush_deferred_delete() {
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}
#endif


namespace {

// App-alive flag: set when an App is created, cleared while the App
// destructor runs (PrismHostGuard), so no handle call observes a torn-down
// App. Every handle entry checks it first.
// App 存活标志：App 创建时置位，App 析构运行期间清除（PrismHostGuard），任何
// 句柄调用都观察不到拆解中的 App。每个句柄入口先检查它。
bool g_appAlive = false;

void setAppAlive(bool alive) { g_appAlive = alive; }

bool appAlive() { return g_appAlive; }

struct PrismHostGuard {
    ~PrismHostGuard() { setAppAlive(false); }
};
PrismHostGuard g_prismHostGuard;

QQmlContext *contextOf(std::size_t appAddress) {
    const auto *app = reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
    return engine ? engine->rootContext() : nullptr;
}

// One QVariant argument for a meta-object call. Matches every single-argument
// QML method — string, int, bool or any JS value alike. Returns whether the
// method was found and invoked. arg == nullptr invokes the no-argument form.
// 元对象调用的单个 QVariant 参数。对字符串、整数、布尔等任意单参数 QML 方法都
// 匹配。返回方法是否被找到并调用；arg 为 nullptr 时调用无参形式。
bool invokeOne(QObject *object, const char *method, const QVariant *argument) {
    if (!object || !method)
        return false;
    if (argument)
        return QMetaObject::invokeMethod(object, method, Q_ARG(QVariant, *argument));
    return QMetaObject::invokeMethod(object, method);
}

QVariant readProperty(std::size_t handle, const QString &prop) {
    QObject *target = resolveHandle(handle);
    return target ? target->property(prop.toUtf8().constData()) : QVariant();
}

// Children to enumerate for one handle: handle 0 enumerates every object
// loaded via load(); another id enumerates that object's own children(),
// which covers the QObject children below a QtObject root (the Fluent.Windows
// instance). childItems() is not used: the root may not be a QQuickItem.
// 枚举某个句柄的子项：句柄 0 列出经 load() 加载的全部对象；其他 id 只列该对象
// 自己的 children()，覆盖 QtObject 根之下的 QObject 子对象（Fluent.Windows
// 实例）。不走 childItems()：根此时可能还不是 QQuickItem。
QList<QObject *> childrenFor(std::size_t appAddress, std::size_t handle) {
    const auto *app = reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    if (handle == 0) {
        QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
        return engine ? engine->rootObjects() : QList<QObject *>();
    }
    QObject *parent = resolveHandle(handle);
    return parent ? parent->children() : QList<QObject *>();
}

} // namespace

bool prism_app_load_root(std::size_t appAddress, const QString &url) {
    if (!g_appAlive)
        return false;
    const auto *app = reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
    if (!engine)
        return false;
    // QQmlApplicationEngine::load returns void and reports failures through
    // objectCreationFailed / an unchanged rootObjects() list; the caller
    // verifies the loaded root with prism_app_child_at.
    // QQmlApplicationEngine::load 无返回值，失败经 objectCreationFailed /
    // rootObjects() 列表不变报告；调用方用 prism_app_child_at 验证已加载的根。
    const int before = engine->rootObjects().size();
    engine->load(url);
    return engine->rootObjects().size() > before;
}

// Child enumeration keyed by a handle-table id only (the App address is
// implied by g_appAlive and the singleton engine); the Rust facade passes the
// parent id, 0 meaning "every object loaded via load()".
// 仅以句柄表 id 为键的子项枚举（App 地址由 g_appAlive 与单例引擎隐含）；Rust
// 门面传父 id，0 表示「经 load() 加载的全部对象」。
std::size_t prism_app_child_at_id(std::size_t parentHandle, int index) {
    if (!g_appAlive)
        return 0;
    prism::App *live = prism::App::instance();
    QQmlApplicationEngine *engine = live ? live->engine() : nullptr;
    QObject *parent = parentHandle == 0 ? nullptr : resolveHandle(parentHandle);
    if (parentHandle != 0 && !parent)
        return 0;
    const QList<QObject *> children =
        parentHandle == 0
            ? (engine ? engine->rootObjects() : QList<QObject *>())
            : parent->children();
    if (index < 0 || index >= children.size())
        return 0;
    return registerObjectHandle(children.at(index));
}

// Whether one handle still resolves to a live object.
// 一个句柄是否仍解析到活动对象。
bool prism_object_is_alive(std::size_t handle) {
    return g_appAlive && resolveHandle(handle) != nullptr;
}

QString prism_object_object_name(std::size_t handle) {
    if (!g_appAlive)
        return QString();
    QObject *target = resolveHandle(handle);
    return target ? QString::fromUtf8(target->objectName().toUtf8()) : QString();
}

// The first object loaded via load(), registered as a handle id; 0 when the
// engine has no root (load failed or produced nothing).
// 经 load() 加载的首个对象，登记为句柄 id；引擎没有根对象（加载失败或无产出）
// 时为 0。
std::size_t prism_app_root_handle(std::size_t appAddress) {
    const auto *app = reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
    const QList<QObject *> roots = engine ? engine->rootObjects() : QList<QObject *>();
    return roots.isEmpty() ? 0 : registerObjectHandle(roots.first());
}

// Handle-table lifecycle for the typed facade: the Rust App sets the flag
// after construction and clears the table from its Drop, so stale ids can
// never resolve and a use-after-drop fails observably instead of reading
// freed memory.
// 类型化门面的句柄表生命周期：Rust App 构造后置位标志，Drop 时清空句柄表，
// 因此过期 id 永不解析，drop 后的使用可观测地失败而不是读已释放内存。
void prism_handles_set_app_alive(bool alive) { setAppAlive(alive); }

void prism_handles_clear() {
    clearHandleTable();
    setAppAlive(false);
}

// Object property writes are shared by every target class (prism::Window
// roots and app-owned roots alike); they live in prism_host_shim.cpp next to
// the existing object_name accessor.
// 对象属性写入对各目标类通用（prism::Window 根与自定义根相同），放在
// prism_host_shim.cpp 中与既有 object_name 访问器相邻。
bool prism_object_invoke_qarg(std::size_t handle, const QString &name,
                              bool hasArg, const QVariant *arg) {
    if (!g_appAlive)
        return false;
    return invokeOne(resolveHandle(handle), name.toUtf8().constData(),
                     hasArg ? arg : nullptr);
}

QVariant prism_object_property_qvariant(std::size_t handle,
                                        const QString &prop) {
    if (!g_appAlive)
        return QVariant();
    return readProperty(handle, prop);
}

// ==================== Value-typed context properties 值类型上下文属性 ====================
//
// A name registered for one value kind stays registered for it: a later
// registration with another kind returns false instead of silently changing
// the type. QML reads the context property directly, so there is no
// ownership transfer here — unlike prism_app_register_object, the caller's
// values are copied into the context.
// 同名同种类型的注册保持有效：用另一种类型再次注册时返回 false，而不是悄悄改
// 类型。QML 直接读取上下文属性，因此不存在所有权转移——与
// prism_app_register_object 不同，调用方的值会被复制进上下文。
bool registerValueContext(std::size_t appAddress,
                          const QString &name, const QVariant &value,
                          void (*setter)(QQmlContext *, const QString &,
                                         const QVariant &)) {
    QQmlContext *context = contextOf(appAddress);
    if (!context)
        return false;
    const QVariant current = context->contextProperty(name);
    if (current.isValid() && current.userType() != value.userType())
        return false;
    setter(context, name, value);
    return true;
}

namespace {

void setContextString(QQmlContext *context, const QString &name,
                      const QVariant &value) {
    context->setContextProperty(name, value.toString());
}

void setContextBool(QQmlContext *context, const QString &name,
                    const QVariant &value) {
    context->setContextProperty(name, value.toBool());
}

void setContextInt(QQmlContext *context, const QString &name,
                   const QVariant &value) {
    context->setContextProperty(name, value.toInt());
}

void setContextReal(QQmlContext *context, const QString &name,
                    const QVariant &value) {
    context->setContextProperty(name, value.toDouble());
}

void setContextStringList(QQmlContext *context, const QString &name,
                          const QVariant &value) {
    context->setContextProperty(name, value.value<QStringList>());
}

void setContextMap(QQmlContext *context, const QString &name,
                   const QVariant &value) {
    context->setContextProperty(name, value.value<QVariantMap>());
}

QVariant contextValue(std::size_t appAddress,
                      const QString &name) {
    QQmlContext *context = contextOf(appAddress);
    return context ? context->contextProperty(name) : QVariant();
}

} // namespace

bool prism_app_register_context_string(std::size_t appAddress,
                                       const QString &name,
                                       const QString &value) {
    return registerValueContext(appAddress, name, QVariant(value),
                                setContextString);
}

bool prism_app_register_context_bool(std::size_t appAddress,
                                     const QString &name, bool value) {
    return registerValueContext(appAddress, name, QVariant(value), setContextBool);
}

bool prism_app_register_context_int(std::size_t appAddress,
                                    const QString &name, int value) {
    return registerValueContext(appAddress, name, QVariant(value), setContextInt);
}

bool prism_app_register_context_real(std::size_t appAddress,
                                     const QString &name, double value) {
    return registerValueContext(appAddress, name, QVariant(value), setContextReal);
}

bool prism_app_register_context_string_list(std::size_t appAddress,
                                            const QString &name,
                                            const QStringList &values) {
    return registerValueContext(appAddress, name, QVariant(values),
                                setContextStringList);
}

bool prism_app_register_context_map(std::size_t appAddress,
                                    const QString &name,
                                    const QVariantMap &values) {
    return registerValueContext(appAddress, name, QVariant(values), setContextMap);
}

QString prism_app_context_string(std::size_t appAddress,
                                 const QString &name) {
    return contextValue(appAddress, name).toString();
}

bool prism_app_context_bool(std::size_t appAddress,
                            const QString &name) {
    return contextValue(appAddress, name).toBool();
}

int prism_app_context_int(std::size_t appAddress,
                          const QString &name) {
    return contextValue(appAddress, name).toInt();
}

double prism_app_context_real(std::size_t appAddress,
                              const QString &name) {
    return contextValue(appAddress, name).toDouble();
}

QStringList prism_app_context_string_list(std::size_t appAddress,
                                          const QString &name) {
    return contextValue(appAddress, name).value<QStringList>();
}

QVariantMap prism_app_context_map(std::size_t appAddress,
                                  const QString &name) {
    return contextValue(appAddress, name).value<QVariantMap>();
}

// ==================== Window control for app-owned roots 自定义根窗口的控制 ====================
//
// The same QQuickWindow calls Python's WindowCompatMixin forwards, applied to
// the window found below one root handle. A QtObject root is not a QML type's
// C++ base class, so the window is located by walking QObject children —
// this works for any host-created root, including Fluent.Windows shells.
// Python 的 WindowCompatMixin 所转发的同一组 QQuickWindow 调用，作用在一个根句柄
// 之下找到的窗口上。QtObject 根不是任何 QML 类型的 C++ 基类，因此通过遍历 QObject
// 子对象定位窗口——对任意宿主创建的根都适用，包括 Fluent.Windows 外壳。
// Walk one QObject subtree for the first QQuickWindow. Nested recursion uses
// raw child addresses through walkForQuickWindow; only the public entry
// resolves a handle id.
// 在一个 QObject 子树中找第一个 QQuickWindow。嵌套递归经 walkForQuickWindow
// 使用裸子对象地址；只有公开入口解析句柄 id。
QQuickWindow *walkForQuickWindow(QObject *root) {
    if (!root)
        return nullptr;
    if (auto *quickWindow = qobject_cast<QQuickWindow *>(root))
        return quickWindow;
    for (QObject *child : root->children()) {
        if (auto *nested = walkForQuickWindow(child))
            return nested;
    }
    return nullptr;
}

QQuickWindow *quickWindowBelow(std::size_t handle) {
    if (!g_appAlive)
        return nullptr;
    return walkForQuickWindow(resolveHandle(handle));
}

void prism_quick_window_show(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->show();
}

void prism_quick_window_activate(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->requestActivate();
}

void prism_quick_window_raise(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->raise();
}

void prism_quick_window_hide(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->hide();
}

bool prism_quick_window_close(std::size_t handle) {
    QQuickWindow *window = quickWindowBelow(handle);
    return window ? window->close() : false;
}

void prism_quick_window_show_maximized(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->showMaximized();
}

void prism_quick_window_show_minimized(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->showMinimized();
}

void prism_quick_window_show_normal(std::size_t handle) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->showNormal();
}

bool prism_quick_window_is_visible(std::size_t handle) {
    QQuickWindow *window = quickWindowBelow(handle);
    return window && window->isVisible();
}

bool prism_quick_window_is_maximized(std::size_t handle) {
    QQuickWindow *window = quickWindowBelow(handle);
    return window && window->visibility() == QWindow::Maximized;
}

bool prism_quick_window_is_minimized(std::size_t handle) {
    QQuickWindow *window = quickWindowBelow(handle);
    return window && window->visibility() == QWindow::Minimized;
}

void prism_quick_window_set_minimum_size(std::size_t handle, int width,
                                         int height) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->setMinimumSize(QSize(width, height));
}

void prism_quick_window_set_maximum_size(std::size_t handle, int width,
                                         int height) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->setMaximumSize(QSize(width, height));
}

QString prism_quick_window_title(std::size_t handle) {
    QQuickWindow *window = quickWindowBelow(handle);
    return window ? window->title() : QString();
}

void prism_quick_window_resize(std::size_t handle, int width, int height) {
    if (QQuickWindow *window = quickWindowBelow(handle))
        window->resize(width, height);
}

// ==================== QApplication-level values QApplication 级取值 ====================
//
// Read-back of the setters below plus pump_events, mirroring Python's
// App.processEvents / setApplicationName / __getattr__ passthrough.
// 下方 setter 的回读入口，以及 pump_events，对应 Python 的 App.processEvents /
// setApplicationName / __getattr__ 转发。
QString prism_qapp_application_name() {
    return QCoreApplication::applicationName();
}

QString prism_qapp_application_version() {
    return QCoreApplication::applicationVersion();
}

QString prism_qapp_organization_name() {
    return QCoreApplication::organizationName();
}

QString prism_qapp_application_display_name() {
    return QGuiApplication::applicationDisplayName();
}

void prism_qapp_process_events() { QCoreApplication::processEvents(); }

void prism_qapp_set_application_name(const QString &name) {
    QCoreApplication::setApplicationName(name);
}

void prism_qapp_set_application_version(const QString &version) {
    QCoreApplication::setApplicationVersion(version);
}

void prism_qapp_set_organization_name(const QString &name) {
    QCoreApplication::setOrganizationName(name);
}

void prism_qapp_set_application_display_name(const QString &name) {
    QGuiApplication::setApplicationDisplayName(name);
}

// ==================== Host-shell window extensions 宿主外壳窗口扩展 ====================
//
// The QML-side counterparts of the Python Window methods that drive shell
// properties and content-item parenting. Dead or unknown handles fail
// observably (false / 0) like every other entry of this file.
// 驱动外壳属性与内容项父子关系的 Python Window 方法的 QML 侧对应物。失效或
// 未知句柄与本文件其他入口一样可观测地失败（false / 0）。

// Register the shell root object below one window handle as a new facade
// handle id, so Rust can address it through QmlObject. 0 when the window has
// no root yet.
// 把一个窗口句柄之下的外壳根对象登记为新的门面句柄 id，使 Rust 能经 QmlObject
// 寻址它。窗口尚无根对象时为 0。
std::size_t prism_window_shell_object(std::size_t handle) {
    if (!g_appAlive)
        return 0;
    QObject *root = resolveHandle(handle);
    if (!root)
        return 0;
    // The shell root is the window itself for host-created windows; Python's
    // getContentItem/addOverlay operate on the same object tree.
    // 对宿主创建的窗口而言，外壳根就是窗口本身；Python 的
    // getContentItem/addOverlay 作用在同一对象树上。
    return registerObjectHandle(root);
}

// Invoke the shell's setLanguage(lang) through the meta-object system — the
// exact call Python's WindowCompatMixin._invoke_window_method makes. Returns
// whether the method was found and invoked.
// 经元对象系统调用外壳的 setLanguage(lang)——与 Python 的
// WindowCompatMixin._invoke_window_method 完全相同的调用。返回方法是否被找到
// 并调用。
bool prism_window_set_language(std::size_t handle, const QString &language) {
    if (!g_appAlive)
        return false;
    QObject *root = resolveHandle(handle);
    if (!root)
        return false;
    const QVariant argument(language);
    return invokeOne(root, "setLanguage", &argument);
}

// Mirror Python's Window.showSplash: record the splash state and request a
// re-show through the pending-property channel every shell setter uses
// (window_core.py caches values before the window exists and flushes them at
// build time). The C++ setSplash path only configures the pre-show splash;
// hosts that need to bring the splash surface back after show() use this.
// 镜像 Python 的 Window.showSplash：记录启动画面状态，并经所有外壳 setter 使用
// 的待处理属性通道请求重新显示（window_core.py 在窗口存在前缓存值并在构建期
// 冲刷）。C++ 的 setSplash 路径只配置 show 前的启动画面；需要在 show() 之后
// 把启动表面找回来的宿主使用本入口。
void prism_window_show_splash(std::size_t handle) {
    if (!g_appAlive)
        return;
    QObject *root = resolveHandle(handle);
    if (!root)
        return;
    root->setProperty("splashEnabled", true);
}

// Re-parent one QML item below another's content area, mirroring Python's
// addOverlay (widget._qml_item.setParentItem(...)). Both handles must resolve
// to live QObjects; the child keeps its previous parent otherwise.
// 把一个 QML 项重设到另一项的内容区之下，镜像 Python 的 addOverlay
// （widget._qml_item.setParentItem(...)）。两个句柄都必须解析到活动 QObject；
// 否则子项保持其既有父对象。
bool prism_window_set_parent_item(std::size_t child, std::size_t parent) {
    if (!g_appAlive)
        return false;
    QObject *childObject = resolveHandle(child);
    QObject *parentObject = resolveHandle(parent);
    if (!childObject || !parentObject)
        return false;
    auto *childItem = qobject_cast<QQuickItem *>(childObject);
    auto *parentItem = qobject_cast<QQuickItem *>(parentObject);
    if (!childItem || !parentItem)
        return false;
    childItem->setParentItem(parentItem);
    return true;
}

// The content container of a host-created shell window: findChild by the
// fixed objectName "contentContainer" (WindowsCoreFrame.qml), falling back
// to the window's own contentItem — exactly Python's getContentItem.
// 宿主创建的外壳窗口的内容容器：按固定 objectName "contentContainer"
// findChild（WindowsCoreFrame.qml），找不到时回退到窗口自身的 contentItem
// ——与 Python 的 getContentItem 完全一致。
std::size_t prism_window_content_item(std::size_t windowHandle) {
    if (!g_appAlive)
        return 0;
    QObject *window = resolveHandle(windowHandle);
    if (!window)
        return 0;
    if (QObject *container =
            window->findChild<QObject *>(QStringLiteral("contentContainer")))
        return registerObjectHandle(container);
    if (auto *quickWindow = qobject_cast<QQuickWindow *>(window))
        return registerObjectHandle(quickWindow->contentItem());
    return 0;
}

// Handle id of the most recently loaded root object (the tail of the
// engine's rootObjects list); 0 when the engine has no roots.
// 最近加载的根对象的句柄 id（引擎 rootObjects 列表的尾部）；引擎没有根对象时
// 为 0。
std::size_t prism_app_last_root_handle(std::size_t appAddress) {
    const auto *app =
        reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
    const QList<QObject *> roots = engine ? engine->rootObjects() : QList<QObject *>();
    return roots.isEmpty() ? 0 : registerObjectHandle(roots.last());
}
