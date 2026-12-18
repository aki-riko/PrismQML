// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Traditional guard on purpose: #pragma alone does not deduplicate across
// the two include paths MSVC sees for this header (source tree vs the
// cxx-qt-build vendored copy), and the moc TU hits exactly that case.
// 有意使用传统守卫：单独的 #pragma 无法跨 MSVC 看到的两条包含路径
// （源码树与 cxx-qt-build vendor 副本）去重，moc TU 恰好命中该情形。
#ifndef PRISM_HOST_LIST_MODEL_BACKEND_H
#define PRISM_HOST_LIST_MODEL_BACKEND_H

#include <QAbstractListModel>
#include <QByteArray>
#include <QHash>
#include <QString>
#include <QVariant>
#include <cstddef>
#include <memory>
#include <utility>

#include "rust/cxx.h"

// ListModelCallback stays incomplete here on purpose: the generated
// bridge.cxx.h includes THIS header before it defines the callback struct,
// so including the bridge from here would recurse into an incomplete type.
// TUs that need the complete type (shim_listmodel.cpp, the moc product)
// include "prismqml/src/bridge.cxxqt.h" first; see their comments.
// ListModelCallback 在此有意保持不完整：生成的 bridge.cxx.h 在定义回调
// struct 之前就包含本头文件，因此从这里包含桥接头会递归进不完整类型。
// 需要完整类型的翻译单元（shim_listmodel.cpp、moc 产物）先包含
// "prismqml/src/bridge.cxxqt.h"；见它们的注释。
struct ListModelCallback;

class ListModelBackend final : public QAbstractListModel {
    Q_OBJECT
public:
    explicit ListModelBackend(rust::Box<ListModelCallback> callback);

    // ==================== QAbstractListModel overrides =====================
    int rowCount(const QModelIndex &parent = QModelIndex()) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    // ==================== Rust-facing mutators =============================
    // All run on the model's GUI thread; bounds are re-checked here so a stale
    // Rust-side index degrades to a no-op instead of a Qt warning. Indices are
    // 0-based like Qt's.
    // 全部在模型所属 GUI 线程执行；边界在此复核，过期的 Rust 侧索引退化为
    // 空操作而不是 Qt 告警。索引从 0 起，与 Qt 一致。
    // Typed cells cross as parallel (kinds, payloads) vectors; kind codes:
    // 0 null, 1 bool, 2 int32, 3 float64, 4 string (matching StoreValue).
    // 带类型单元以平行 (kinds, payloads) 向量跨界；kind 编码：0 空、1 布尔、
    // 2 int32、3 float64、4 字符串（与 StoreValue 一致）。
    void insertRowAt(std::size_t row, rust::Vec<std::int32_t> kinds,
                     rust::Vec<rust::String> payloads);
    void removeRowAt(std::size_t row);
    void updateCellAt(std::size_t row, std::size_t column, std::int32_t kind,
                      rust::String payload);
    // Flat row-major payload; see prism_list_model_reset_rows for the shape.
    // 行主序展平负载；形态见 prism_list_model_reset_rows。
    void resetRows(std::size_t rowCount, rust::Vec<std::int32_t> kinds,
                   rust::Vec<rust::String> payloads);

    // Row values keyed by role name, mirroring prism::TableListModel::getRow
    // so QML probes can read a row without walking QModelIndexes. Declared
    // Q_INVOKABLE because the class carries Q_OBJECT anyway.
    // 以角色名为键的行值，镜像 prism::TableListModel::getRow，使 QML 探针无需
    // 遍历 QModelIndex 即可读一行。声明为 Q_INVOKABLE，因为本类本就带
    // Q_OBJECT。
    Q_INVOKABLE QVariantMap getRow(int index) const;

    // Non-virtual conveniences used by the cxx bridge entries so they never
    // need a QModelIndex; defined in shim_listmodel.cpp.
    // cxx 桥接入口使用的非虚便捷方法（无需 QModelIndex）；定义在
    // shim_listmodel.cpp。
    std::size_t currentRowCount() const;
    // Typed read-through: writes (kind, payload) through the out parameters.
    // 带类型读通：经出参写出 (kind, 负载)。
    void cellKindPayload(std::size_t row, std::size_t column, std::int32_t *kind,
                         rust::String *payload) const;

signals:
    // Emitted per changed cell after dataChanged; declared here because a
    // plain subclass cannot emit an inherited signal without its own moc.
    // 每个变化的单元格在 dataChanged 之后发出；必须在本类声明——纯子类没有
    // 自己的 moc 就无法 emit 继承来的信号。
    void cellDataChanged(int row, int column);

private:
    rust::Box<ListModelCallback> m_callback;
};

// Creates the C++ model and registers it in the shared handle table
// (shim_rootqml's g_objectHandles), returning the table id. Returns 0 when
// registration fails; the object is deleted before returning.
// 创建 C++ 模型并登记进共享句柄表（shim_rootqml 的 g_objectHandles），返回
// 表 id。登记失败返回 0，对象在返回前删除。
std::size_t prism_list_model_new(rust::Box<ListModelCallback> callback);

// Read-only accessors over a live handle; dead handles return defaults.
// 活动句柄上的只读访问器；失效句柄返回默认值。
std::size_t prism_list_model_row_count(std::size_t handle);
// Writes the (kind, payload) pair through the out parameters; kind codes are
// documented at insertRowAt (cxx has no tuple return in this version).
// 经出参写出 (kind, 负载) 对；kind 编码见 insertRowAt（本版本 cxx 无元组返回）。

void prism_list_model_cell(std::size_t handle, std::size_t row,
                           std::size_t column, std::int32_t *kind,
                           rust::String *payload);

// Mutators over a live handle; out-of-range indices are no-ops. Each one
// wraps its Qt structure-change notification around the Rust callback.
// 活动句柄上的变更方法；越界索引为空操作。每个都把 Rust 回调包在对应的
// Qt 结构变化通知之内。
void prism_list_model_insert_row(std::size_t handle, std::size_t row,
                                 rust::Vec<std::int32_t> kinds,
                                 rust::Vec<rust::String> payloads);
void prism_list_model_remove_row(std::size_t handle, std::size_t row);
void prism_list_model_set_cell(std::size_t handle, std::size_t row,
                               std::size_t column, std::int32_t kind,
                               rust::String payload);
// Flat row-major payload: rowCount plus all cells concatenated in order;
// every row carries role_names().len() cells, with kinds as a parallel
// vector. cxx rejects nested Vec generics, hence the flat shape.
// 行主序展平负载：行数加按序拼接的全部单元格；每行
// role_names().len() 个单元格，kind 以平行向量送达。cxx 不接受嵌套
// Vec 泛型，故采用展平形态。
void prism_list_model_reset_rows(std::size_t handle, std::size_t rowCount,
                                 rust::Vec<std::int32_t> kinds,
                                 rust::Vec<rust::String> payloads);

// Registers the model behind `handle` as a QML context property; ownership
// transfers to the engine (same contract as prism_app_register_table_model).
// `app_address` is the unique_ptr-address usize the R5 root-QML bridge passes
// (rootqml.rs app_address); the implementation reinterprets it. Returns false
// without touching the model when the engine or handle is unusable.
// 把句柄背后的模型注册为 QML context property；所有权交给引擎（与
// prism_app_register_table_model 相同契约）。`app_address` 与 R5 根 QML 桥接
// 传递的 unique_ptr 地址 usize 相同（rootqml.rs 的 app_address），实现把它
// 重新解释回指针。引擎或句柄不可用时返回 false，不触碰模型。
bool prism_app_register_list_model(std::size_t app_address,
                                   const QString &name, std::size_t handle);

// Declared for the bridge generated from bridge_root.rs as well; the
// definition lives in shim_listmodel.cpp.
// 供 bridge_root.rs 生成的桥接引用；定义在 shim_listmodel.cpp。
bool prism_app_register_list_model(std::size_t app_address,
                                   const QString &name, std::size_t handle);

// Schedules the model behind `handle` for deletion if still alive (used by
// self-checks; registered models are normally owned by the engine).
// 句柄背后的模型若仍存活则安排删除（自检用；已注册模型通常由引擎拥有）。
void prism_list_model_destroy(std::size_t handle);
#endif  // PRISM_HOST_LIST_MODEL_BACKEND_H
