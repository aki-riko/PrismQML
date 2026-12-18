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
#include <QList>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickWindow>
#include <QSize>
#include <QVariant>

// applicationDisplayName lives on QGuiApplication, mirroring Python's
// App.setApplicationDisplayName passthrough.
// applicationDisplayName 位于 QGuiApplication，对应 Python 的
// App.setApplicationDisplayName 转发。
#include <QGuiApplication>

namespace {

// Raw QObject handle -> pointer. Addresses cross the cxx bridge as usize and
// only ever come back from functions on this side.
// 裸 QObject 句柄转回指针。地址以 usize 过桥，且只会由本侧函数返回。
QObject *objectOf(std::size_t object) {
    return reinterpret_cast<QObject *>(object);
}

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

QVariant readProperty(std::size_t object, const QString &prop) {
    QObject *target = objectOf(object);
    return target ? target->property(prop.toUtf8().constData()) : QVariant();
}

// Children to enumerate for one handle: `object` 0 enumerates every object
// loaded via load(); an address enumerates that object's own children(),
// which covers the QObject children below a QtObject root (the Fluent.Windows
// instance). childItems() is not used: the root may not be a QQuickItem.
// 枚举某个句柄的子项：句柄为 0 时列出经 load() 加载的全部对象；传地址时只列该
// 对象自己的 children()，覆盖 QtObject 根之下的 QObject 子对象（Fluent.Windows
// 实例）。不走 childItems()：根此时可能还不是 QQuickItem。
QList<QObject *> childrenFor(std::size_t appAddress, std::size_t object) {
    const auto *app = reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    if (object == 0) {
        QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
        return engine ? engine->rootObjects() : QList<QObject *>();
    }
    QObject *parent = objectOf(object);
    return parent ? parent->children() : QList<QObject *>();
}

} // namespace

bool prism_app_load_root(std::size_t appAddress, const QString &url) {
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

std::size_t prism_app_child_at(std::size_t appAddress,
                               std::size_t object, int index) {
    const QList<QObject *> children = childrenFor(appAddress, object);
    if (index < 0 || index >= children.size())
        return 0;
    return reinterpret_cast<std::size_t>(children.at(index));
}

// Object property writes are shared by every target class (prism::Window
// roots and app-owned roots alike); they live in prism_host_shim.cpp next to
// the existing object_name accessor.
// 对象属性写入对各目标类通用（prism::Window 根与自定义根相同），放在
// prism_host_shim.cpp 中与既有 object_name 访问器相邻。
bool prism_object_invoke_qarg(std::size_t object, const QString &name,
                              bool hasArg, const QVariant *arg) {
    return invokeOne(objectOf(object), name.toUtf8().constData(),
                     hasArg ? arg : nullptr);
}

QVariant prism_object_property_qvariant(std::size_t object,
                                        const QString &prop) {
    return readProperty(object, prop);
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
QQuickWindow *quickWindowBelow(std::size_t object) {
    QObject *root = objectOf(object);
    if (!root)
        return nullptr;
    if (auto *quickWindow = qobject_cast<QQuickWindow *>(root))
        return quickWindow;
    for (QObject *child : root->children()) {
        if (auto *nested = quickWindowBelow(reinterpret_cast<std::size_t>(child)))
            return nested;
    }
    return nullptr;
}

void prism_quick_window_show(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->show();
}

void prism_quick_window_activate(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->requestActivate();
}

void prism_quick_window_raise(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->raise();
}

void prism_quick_window_hide(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->hide();
}

bool prism_quick_window_close(std::size_t object) {
    QQuickWindow *window = quickWindowBelow(object);
    return window ? window->close() : false;
}

void prism_quick_window_show_maximized(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->showMaximized();
}

void prism_quick_window_show_minimized(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->showMinimized();
}

void prism_quick_window_show_normal(std::size_t object) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->showNormal();
}

bool prism_quick_window_is_visible(std::size_t object) {
    QQuickWindow *window = quickWindowBelow(object);
    return window && window->isVisible();
}

bool prism_quick_window_is_maximized(std::size_t object) {
    QQuickWindow *window = quickWindowBelow(object);
    return window && window->visibility() == QWindow::Maximized;
}

bool prism_quick_window_is_minimized(std::size_t object) {
    QQuickWindow *window = quickWindowBelow(object);
    return window && window->visibility() == QWindow::Minimized;
}

void prism_quick_window_set_minimum_size(std::size_t object, int width,
                                         int height) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->setMinimumSize(QSize(width, height));
}

void prism_quick_window_set_maximum_size(std::size_t object, int width,
                                         int height) {
    if (QQuickWindow *window = quickWindowBelow(object))
        window->setMaximumSize(QSize(width, height));
}

QString prism_quick_window_title(std::size_t object) {
    QQuickWindow *window = quickWindowBelow(object);
    return window ? window->title() : QString();
}

void prism_quick_window_resize(std::size_t object, int width, int height) {
    if (QQuickWindow *window = quickWindowBelow(object))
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
