// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Model facades over prism::TableListModel / prism::SqlListModel and their
// QML registration. Split from prism_host_shim.cpp to keep files small.
// prism::TableListModel / SqlListModel 的门面及其 QML 注册。
// 从 prism_host_shim.cpp 拆出以保证单文件大小。

#include "prism_host_shim.h"

#include "prism/App.h"
#include "prism/DataModels.h"
#include "prism/SqlListModel.h"

#include <QObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QStringList>

#include <memory>

// ==================== TableListModel ====================

std::unique_ptr<prism::TableListModel> prism_table_model_new() {
    return std::make_unique<prism::TableListModel>();
}

void prism_table_model_set_items(prism::TableListModel &model,
                                 const QList<QVariant> &items) {
    model.setItems(items);
}

int prism_table_model_count(const prism::TableListModel &model) {
    return model.count();
}

QMap<QString, QVariant> prism_table_model_get_row(
    const prism::TableListModel &model, int index) {
    return model.getRow(index);
}

// ==================== SqlListModel ====================

std::unique_ptr<prism::SqlListModel> prism_sql_model_new() {
    return std::make_unique<prism::SqlListModel>();
}

bool prism_sql_model_open_database(prism::SqlListModel &model,
                                   const QString &path) {
    return model.openDatabase(path);
}

void prism_sql_model_set_page_size(prism::SqlListModel &model, int pageSize) {
    model.setPageSize(pageSize);
}

void prism_sql_model_set_cursor_columns(prism::SqlListModel &model,
                                        const QStringList &columns) {
    model.setCursorColumns(columns);
}

void prism_sql_model_set_query(prism::SqlListModel &model, const QString &sql,
                               const QString &countSql,
                               const QList<QVariant> &params) {
    model.setQuery(sql, countSql, params);
}

void prism_sql_model_refresh(prism::SqlListModel &model) { model.refresh(); }

int prism_sql_model_count(const prism::SqlListModel &model) {
    return model.count();
}

QMap<QString, QVariant> prism_sql_model_get_row(prism::SqlListModel &model,
                                                int index) {
    return model.getRow(index);
}

// ==================== QML registration ====================

bool prism_app_register_table_model(prism::App &app, const QString &name,
                                    prism::TableListModel *model) {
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

bool prism_app_register_sql_model(prism::App &app, const QString &name,
                                  prism::SqlListModel *model) {
    auto *engine = app.engine();
    if (!engine || !model) {
        delete model;
        return false;
    }
    model->setParent(engine);
    engine->rootContext()->setContextProperty(name, model);
    return true;
}
