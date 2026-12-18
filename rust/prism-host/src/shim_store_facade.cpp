// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// The prism::Store surface — typed accessors, watchers and the QML facade
// install path — split out of shim_services.cpp so both stay under the
// 700-line hard limit.
// prism::Store 接口面——类型化访问器、watcher 与 QML 门面安装路径——从
// shim_services.cpp 拆出，使两者都不超过 700 行硬上限。

#include "prism_host_shim.h"

// WatchCallback/GlobalWatchCallback are declared by the main bridge module, so
// its generated header carries their definitions here as well.
// WatchCallback/GlobalWatchCallback 由主桥接模块声明，因此其生成头文件在此同样
// 携带它们的定义。
#include "prismqml/src/bridge.cxxqt.h"
// WatchCallback/GlobalWatchCallback are declared in the fourth bridge module
// now, so its generated header carries their definitions here as well.
// WatchCallback/GlobalWatchCallback 现已声明在第四个桥接模块中，因此其生成头
// 文件在此同样携带它们的定义。
#include "prismqml/src/bridge_services.cxxqt.h"
#include "prismqml/src/store_qml.cxxqt.h"

#include "prism/App.h"
#include "prism/Store.h"

#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QCoreApplication>
#include <QHash>
#include <QMap>
#include <QMetaObject>
#include <QObject>
#include <QString>
#include <QVariant>

#include <cstdint>
#include <cstdio>
#include <functional>
#include <memory>
#include <mutex>
#include <unordered_map>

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
#include <QQmlEngine>
#include <QJSEngine>
#include <QObject>
#include <QQmlExpression>
#include "prismqml/src/store_qml.cxxqt.h"



bool prism_store_facade_install(std::size_t appAddress,
                                const prism::Store &storeRef,
                                const QString &name,
                                const StoreQmlFacade &facadeRef) {
    prism::Store *store = const_cast<prism::Store *>(&storeRef);
    StoreQmlFacade *facade = const_cast<StoreQmlFacade *>(&facadeRef);
    const auto *app =
        reinterpret_cast<const std::unique_ptr<prism::App> *>(appAddress);
    QQmlApplicationEngine *engine = (app && *app) ? (*app)->engine() : nullptr;
    if (!engine || !store || !facade)
        return false;
    // The store address was written into the facade's Rust backing struct by
    // register_qml (its inherent Pin-based setter in store_qml.rs) before
    // this call took over; the C++ class holds its Rust struct behind a heap
    // Box member, so nothing on this side can or needs to touch it.
    // store 地址已在本次调用接管之前由 register_qml（store_qml.rs 中的固有
    // Pin setter）写入门面的 Rust 后备结构体；C++ 类经堆上 Box 成员持有其
    // Rust 结构体，本侧既不能也无需触碰它。
    // Forward the store's Qt changed signal to the facade QML signal. The
    // receiver-context connect keeps both alive until their owners go away,
    // mirroring Python's StoreObject._forward_changed.
    // 把 store 的 Qt changed 信号转发到门面的 QML 信号。带接收者上下文的
    // connect 让两者存活到各自所有者消失，镜像 Python 的
    // StoreObject._forward_changed。
    // Capture by value: Qt stores the functor by value inside its connection,
    // and taking the address of a parameter-bound reference would dangle the
    // moment the emitter finishes. Copying into locals first keeps every
    // argument alive for the whole handler body.
    // 按值捕获：Qt 按其值存储连接内的 functor；对参数绑定引用取地址会在发射方
    // 结束时立即悬空。先复制进局部变量使每个参数在整个处理器体内存活。
    QObject::connect(store->qtSignals(), &prism::StoreSignals::changed, facade,
                     [facade](const QString &key, const QVariant &newValue,
                              const QVariant &oldValue) {
                         const QString keyCopy = key;
                         const QVariant newValueCopy = newValue;
                         const QVariant oldValueCopy = oldValue;
                         facade->changed(keyCopy, newValueCopy, oldValueCopy);
                     });
    engine->rootContext()->setContextProperty(name, facade);
    g_storeFacadeEntries.emplace(reinterpret_cast<std::uintptr_t>(store),
                                 reinterpret_cast<std::uintptr_t>(facade));
    return true;
}

StoreQmlFacade *prism_store_facade_create() { return new StoreQmlFacade(); }

// Same construction path for the per-key binding object: the C++ side creates
// it so Rust can pin it in place before handing ownership to the engine, which
// is how register_qml handles the facade.
// 按键绑定对象走同一构造路径：C++ 侧创建它，以便 Rust 原地固定后再把所有权
// 交给引擎——register_qml 处理门面的方式正是如此。
// The address form matches how the App crosses this boundary: cxx generates
// the forwarding shim from the declared return type, so the C++ definition
// must return the same width.
// 地址形式与 App 过界的方式一致：cxx 按声明的返回类型生成转发壳，因此 C++
// 定义必须返回同样的宽度。
std::size_t prism_store_binding_create() {
    return reinterpret_cast<std::size_t>(new StoreBinding());
}

bool prism_store_facade_remove(const prism::Store &storeRef) {
    return g_storeFacadeEntries.erase(
               reinterpret_cast<std::uintptr_t>(&storeRef)) > 0;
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

// ==================== Per-key bindings 按键绑定 ====================

namespace {

// One entry per (store address, key): the unwatch closure returned by
// prism::Store::watch, which is what Python's StoreBinding.close() drops.
// 每个 (store 地址, 键) 一条：prism::Store::watch 返回的 unwatch 闭包，即
// Python 的 StoreBinding.close() 所丢弃的东西。
struct StoreBindingKey {
    std::uintptr_t store;
    QString key;
};

// std::unordered_map requires equality as well as hashing, so both are
// defined for the same pair.
// std::unordered_map 同时要求相等性与哈希，因此为同一键值对都给出定义。
bool operator==(const StoreBindingKey &left, const StoreBindingKey &right) {
    return left.store == right.store && left.key == right.key;
}

struct StoreBindingKeyHash {
    std::size_t operator()(const StoreBindingKey &entry) const noexcept {
        return std::hash<std::uintptr_t>()(entry.store) ^
               std::hash<QString>()(entry.key);
    }
};

using StoreBindingUnwatch = std::function<void()>;

std::unordered_map<StoreBindingKey, StoreBindingUnwatch, StoreBindingKeyHash>
    g_storeBindings;

} // namespace


// Register one observation for a single key that re-emits the store's changed
// signal filtered to that key, mirroring Python's StoreBinding, whose watch
// callback emits its own valueChanged only for the bound key. Returns false
// when the store is null or the key is already observed.
// 为单个键登记一次观察，把 store 的 changed 信号过滤到该键后重发，镜像 Python
// 的 StoreBinding——其 watch 回调只为绑定的键发出自己的 valueChanged。store
// 为空或该键已被观察时返回 false。
bool prism_store_binding_watch(prism::Store *store, const QString &key) {
    if (!store)
        return false;
    const StoreBindingKey entryKey{
        reinterpret_cast<std::uintptr_t>(store), key};
    if (g_storeBindings.count(entryKey) != 0)
        return false;
    // Capture by value: Qt stores the functor inside its connection, and a
    // parameter-bound reference would dangle once the emitter finishes.
    // 按值捕获：Qt 把 functor 存进连接内部；绑定参数的引用会在发射方结束后
    // 悬空。
    const QString keyCopy = key;
    prism::StoreSignals *signalEmitter = store->qtSignals();
    // Build the watcher as its own named value first: nesting a multi-line
    // lambda inside the emplace argument list trips MSVC's parser even under
    // -permissive-, which reported "public" at the parameter line.
    // 先把 watch 回调构造成具名值：把多行 lambda 嵌进 emplace 的实参列表会让
    // MSVC 的解析器出错（即使在 -permissive- 下），曾在参数行上报 "public"。
    prism::Store::KeyWatcher watcher =
        [signalEmitter, keyCopy](const QVariant &newValue,
                                         const QVariant &oldValue) {
            const QVariant newCopy = newValue;
            const QVariant oldCopy = oldValue;
            // `emit` expands to nothing but reads as a keyword usable only in
            // QObject member context; a plain lambda cannot use it, so call
            // the signal like any other member function.
            // `emit` 展开为空但只能用于 QObject 成员上下文；普通 lambda 用不了
            // 它，因此像调用普通成员函数那样调用该信号。
            signalEmitter->changed(keyCopy, newCopy, oldCopy);
        };
    g_storeBindings.emplace(entryKey, store->watch(keyCopy, watcher));
    return true;
}

// Drop the observation registered for one key, mirroring Python's
// StoreBinding.close(). Returns false when nothing was watching it.
// 丢弃为某个键登记的观察，镜像 Python 的 StoreBinding.close()。无观察者时
// 返回 false。
bool prism_store_binding_disconnect(prism::Store *store, const QString &key) {
    if (!store)
        return false;
    const StoreBindingKey entryKey{
        reinterpret_cast<std::uintptr_t>(store), key};
    const auto entry = g_storeBindings.find(entryKey);
    if (entry == g_storeBindings.cend())
        return false;
    entry->second();
    g_storeBindings.erase(entry);
    return true;
}

// One point-in-time copy of the live QHash, mirroring Python's
// StoreObject.snapshot() which returns the values() dict as a QVariantMap.
// The map crosses cxx-qt as QMap<QString,QVariant> (the same bridge type the
// stage-1 row getters use), so no parallel key/value lists are involved.
// 活动 QHash 的时刻副本，镜像 Python 的 StoreObject.snapshot()（把 values()
// 以 QVariantMap 返回）。该映射经 cxx-qt 以 QMap<QString,QVariant> 过界——
// 与阶段 1 的行取值器同一桥接类型——因此不存在平行的键/值列表。
QMap<QString, QVariant> prism_store_facade_snapshot(prism::Store *store) {
    if (!store)
        return QMap<QString, QVariant>();
    // Store keeps its state in a QHash while the cxx boundary carries
    // QMap<QString,QVariant>; reinserting the pairs keeps the crossing type
    // stable and costs one hash walk on a diagnostic path.
    // Store 以 QHash 保存状态，而 cxx 边界承载 QMap<QString,QVariant>；重新
    // 插入键值对使过界类型稳定，代价是诊断路径上的一次哈希遍历。
    QMap<QString, QVariant> out;
    const QHash<QString, QVariant> values = store->values();
    for (auto it = values.cbegin(); it != values.cend(); ++it)
        out.insert(it.key(), it.value());
    return out;
}
