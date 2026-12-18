// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Include guard as a macro instead of bare `#pragma once`: the generated
// cxx-qt bridge embeds this header's copy under a different path than the
// original under -I src, and MSVC treats two paths as two files, so pragma
// once alone lets RustListModel be defined twice. The shared macro name
// makes both copies recognize each other.
// 用宏 include guard 而非裸 `#pragma once`：生成的 cxx-qt bridge 会把本头的
// 副本放在与 -I src 下原件不同的路径，MSVC 把两个路径当两个文件，仅靠
// pragma once 会让 RustListModel 定义两次。共享同名宏使两份副本互认。
#ifndef PRISM_HOST_SHIM_LISTMODEL_H
#define PRISM_HOST_SHIM_LISTMODEL_H

#include "rust/cxx.h"

#include <QAbstractListModel>
#include <QHash>
#include <QString>
#include <QVariant>
#include <QVariantList>
#include <memory>

struct ListModelBackendCallback;

namespace prism {
class App;
}

// A plain C++ QAbstractListModel subclass driven entirely from Rust. cxx-qt
// 0.10 ships no item-model type in cxx-qt-lib (its src/qml module carries
// only engine/image-provider classes), so downstream object models would
// otherwise each need a hand-written C++ factory; this shim removes that
// requirement. No Q_OBJECT: the virtual overrides work through the Qt vtable
// and every notification goes through begin/end helpers, which need no moc.
// 完全由 Rust 驱动的普通 C++ QAbstractListModel 子类。cxx-qt 0.10 的
// cxx-qt-lib 没有任何 item-model 类型（src/qml 只有引擎/图片 provider 类），
// 否则下游每种后端对象都要手写一段 C++ factory；本 shim 消除该需求。无
// Q_OBJECT：虚函数覆写走 Qt vtable，所有通知经 begin/end 辅助函数，不需 moc。
class RustListModel : public QAbstractListModel {
public:
    explicit RustListModel(rust::Box<ListModelBackendCallback> callback);

    // QAbstractItemModel virtual overrides (Qt official names/signatures).
    // QAbstractItemModel 虚函数覆写（保留 Qt 官方名称与签名）。
    int rowCount(const QModelIndex &parent = QModelIndex()) const override;
    QVariant data(const QModelIndex &index, int role = Qt::DisplayRole) const override;
    QHash<int, QByteArray> roleNames() const override;

    // Structure changes relayed from the Rust facade. Each wraps the backend
    // mutation between begin/end notifications so QML views stay consistent.
    // 从 Rust 门面转发的结构变更。每个都把后端变更夹在 begin/end 通知之间，
    // 保持 QML 视图一致。
    void insertRows(int row, int count);
    void removeRows(int row, int count);
    void emitDataChanged(int row, int roleCount);
    void resetContents(const QVariantList &rows);

private:
    rust::Box<ListModelBackendCallback> m_callback;
};

std::unique_ptr<RustListModel> prism_list_model_new(
    rust::Box<ListModelBackendCallback> callback);

void prism_list_model_insert_rows(RustListModel &model, int row, int count);
void prism_list_model_remove_rows(RustListModel &model, int row, int count);
void prism_list_model_emit_data_changed(RustListModel &model, int row,
                                        int roleCount);
void prism_list_model_reset_contents(RustListModel &model,
                                     const QVariantList &rows);
bool prism_app_register_list_model(prism::App &app, const QString &name,
                                   RustListModel *model);

#endif // PRISM_HOST_SHIM_LISTMODEL_H
