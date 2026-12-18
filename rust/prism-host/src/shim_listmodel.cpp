// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Rust-driven QAbstractListModel: the shim half of prismqml::RustListModel.
// Rust 驱动的 QAbstractListModel：prismqml::RustListModel 的 C++ 一侧。
//
// No Q_OBJECT on purpose: the virtual overrides resolve through the Qt vtable
// and every change notification goes through the public begin/end helpers, so
// nothing needs moc and the file compiles through cc like the other shims.
// 有意不加 Q_OBJECT：虚函数覆写经 Qt vtable 解析，所有变更通知走公有
// begin/end 辅助函数，因此无需 moc，与其它 shim 一样经 cc 编译。

// The generated cxx-qt bridge header re-declares everything the crate's
// headers contain (it embeds shim_listmodel.h itself) and defines the boxed
// Rust callback types (row_count / role_names / data) this translation unit
// calls; same include pattern as shim_router.cpp. Including the local header
// in addition would redefine RustListModel.
// 生成的 cxx-qt bridge 头自带 crate 各头的全部内容（它内嵌了
// shim_listmodel.h），并定义本翻译单元调用的 boxed Rust 回调类型
// （row_count / role_names / data）；与 shim_router.cpp 相同的包含模式。
// 再额外包含本地头会重定义 RustListModel。
#include "prismqml/src/bridge.cxxqt.h"

#include "prism/App.h"

#include <QQmlApplicationEngine>
#include <QQmlContext>

// ==================== RustListModel ====================

RustListModel::RustListModel(rust::Box<ListModelBackendCallback> callback)
    : m_callback(std::move(callback)) {}

int RustListModel::rowCount(const QModelIndex &parent) const {
    if (parent.isValid())
        return 0;
    return m_callback->row_count();
}

QHash<int, QByteArray> RustListModel::roleNames() const {
    QHash<int, QByteArray> names;
    const rust::Vec<rust::String> roles = m_callback->role_names();
    // Positions map to UserRole + 1 + i, mirroring prism::TableListModel.
    // 位置映射到 UserRole + 1 + i，与 prism::TableListModel 一致。
    int role = Qt::UserRole + 1;
    for (const rust::String &name : roles) {
        names.insert(role, QByteArray(name.data(), static_cast<int>(name.size())));
        ++role;
    }
    return names;
}

QVariant RustListModel::data(const QModelIndex &index, int role) const {
    if (!index.isValid() || index.row() < 0)
        return {};
    // roleNames are registered at UserRole+1..; Translate to the 0-based
    // column index expected by the Rust backend trait.
    // roleNames 注册在 UserRole+1..；换算为 Rust 后端 trait 期望的从 0 起
    // 的列下标。
    if (role < Qt::UserRole + 1)
        return {};
    const QVariant value = m_callback->data(index.row(), static_cast<size_t>(role) - (Qt::UserRole + 1));
    return QVariant(value);
}

void RustListModel::insertRows(int row, int count) {
    if (count <= 0)
        return;
    beginInsertRows(QModelIndex(), row, row + count - 1);
    endInsertRows();
}

void RustListModel::removeRows(int row, int count) {
    if (count <= 0)
        return;
    beginRemoveRows(QModelIndex(), row, row + count - 1);
    endRemoveRows();
}

void RustListModel::emitDataChanged(int row, int roleCount) {
    const rust::Vec<rust::String> roles = m_callback->role_names();
    const int columns = static_cast<int>(roles.size());
    if (columns == 0 || row < 0 || row >= m_callback->row_count())
        return;
    // roleCount <= 0 announces every affected column. The signal is invoked
    // through an explicit base-class qualifier because this class has no
    // Q_OBJECT macro of its own (see the file header).
    // roleCount <= 0 表示宣告全部受影响列。本类没有自己的 Q_OBJECT 宏（见
    // 文件头），因此信号经基类限定名显式调用。
    const int affected = (roleCount > 0) ? roleCount : columns;
    QModelIndex topLeft = createIndex(row, 0);
    QModelIndex bottomRight = createIndex(row, qMin(affected, columns) - 1);
    QAbstractItemModel::dataChanged(topLeft, bottomRight);
}

void RustListModel::resetContents(const QVariantList &rows) {
    beginResetModel();
    endResetModel();
    Q_UNUSED(rows);
}

// ==================== C entry points ====================

std::unique_ptr<RustListModel> prism_list_model_new(
    rust::Box<ListModelBackendCallback> callback) {
    return std::make_unique<RustListModel>(std::move(callback));
}

void prism_list_model_insert_rows(RustListModel &model, int row, int count) {
    model.insertRows(row, count);
}

void prism_list_model_remove_rows(RustListModel &model, int row, int count) {
    model.removeRows(row, count);
}

void prism_list_model_emit_data_changed(RustListModel &model, int row,
                                        int roleCount) {
    model.emitDataChanged(row, roleCount);
}

void prism_list_model_reset_contents(RustListModel &model,
                                     const QVariantList &rows) {
    model.resetContents(rows);
}

bool prism_app_register_list_model(prism::App &app, const QString &name,
                                   RustListModel *model) {
    auto *engine = app.engine();
    if (!engine || !model) {
        delete model;
        return false;
    }
    // Ownership transfers to the engine, same contract as register_object.
    // 所有权交给引擎，与 register_object 相同的契约。
    model->setParent(engine);
    engine->rootContext()->setContextProperty(name, model);
    return true;
}