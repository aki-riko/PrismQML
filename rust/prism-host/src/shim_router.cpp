// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Multi-shard routing bridge between prism::SqlListModel and the Rust
// `DbRouter` trait. Split out of prism_host_shim.cpp to stay under the line
// limit.
// prism::SqlListModel 与 Rust `DbRouter` trait 之间的多 shard 路由桥接。
// 从 prism_host_shim.cpp 拆出以保持单文件行数限制。

#include "prism_host_shim.h"

#include "prismqml/src/bridge.cxxqt.h"
// SqlRouterCallback is declared in bridge_services' bridge module now, so its
// generated C++ struct lives there.
// SqlRouterCallback 现已声明在 bridge_services 的桥接模块中，其生成的 C++
// 结构体也只在那里。
#include "prismqml/src/bridge_services.cxxqt.h"

#include "prism/DataModels.h"
#include "prism/SqlListModel.h"

#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariantList>

#include <memory>
#include <utility>

namespace {

// Bridges a Rust route callback into prism::DbRouter. C++ calls `route` from
// SqlListModel::setQuery / route replacement; the box is dropped by the owner
// below. Panics are caught on the Rust side before they can reach this frame.
// 把 Rust 路由回调桥接为 prism::DbRouter。C++ 在 SqlListModel::setQuery 或
// 路由替换时调用 `route`；box 由下方 owner 释放。panic 在 Rust 侧被捕获，
// 不会到达本栈帧。
class RouterBridge final : public prism::DbRouter {
public:
    explicit RouterBridge(rust::Box<SqlRouterCallback> callback)
        : m_callback(std::move(callback)) {}

    QStringList route(const QVariantList &params) const override {
        QStringList paths;
        const rust::Vec<rust::String> routed = m_callback->call(params);
        paths.reserve(static_cast<int>(routed.size()));
        for (const rust::String &path : routed) {
            paths.append(QString::fromUtf8(path.data(),
                                           static_cast<int>(path.size())));
        }
        return paths;
    }

private:
    // Only accessed from the model's GUI thread.
    // 仅在模型所属的 GUI 线程访问。
    rust::Box<SqlRouterCallback> m_callback;
};

// QObject owner parented to the model. prism::SqlListModel::setRouter does not
// take ownership, so the owner keeps the bridge alive for as long as the model
// lives and is destroyed by ~QObject after ~SqlListModel's own body.
// QObject owner 以模型为父对象。prism::SqlListModel::setRouter 不接管所有权，
// 因此 owner 保证桥接与模型同寿，并在 ~SqlListModel 自身析构体之后由
// ~QObject 释放。
class RouterOwner final : public QObject {
public:
    explicit RouterOwner(rust::Box<SqlRouterCallback> callback)
        : m_bridge(std::make_unique<RouterBridge>(std::move(callback))) {}

    prism::DbRouter *router() const { return m_bridge.get(); }

private:
    std::unique_ptr<RouterBridge> m_bridge;
};

constexpr const char *kRouterOwnerName = "__prism_sql_router_owner__";

}  // namespace

bool prism_sql_model_set_router(prism::SqlListModel &model,
                                rust::Box<SqlRouterCallback> callback) {
    // Detach and delete any previous owner before replacing it: the model
    // keeps a non-owning pointer, so it must never observe a dangling bridge.
    // 替换前先解绑并删除旧 owner：模型只持有非拥有指针，绝不能看到悬空桥接。
    model.setRouter(nullptr);
    const QObjectList children = model.children();
    for (QObject *child : children) {
        if (child->objectName() == QLatin1StringView(kRouterOwnerName)) {
            delete child;
            break;
        }
    }

    auto *owner = new RouterOwner(std::move(callback));
    owner->setObjectName(QString::fromLatin1(kRouterOwnerName));
    owner->setParent(&model);
    model.setRouter(owner->router());
    return true;
}

void prism_sql_model_clear_router(prism::SqlListModel &model) {
    model.setRouter(nullptr);
    const QObjectList children = model.children();
    for (QObject *child : children) {
        if (child->objectName() == QLatin1StringView(kRouterOwnerName)) {
            delete child;
            break;
        }
    }
}
