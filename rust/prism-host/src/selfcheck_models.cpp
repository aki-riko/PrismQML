// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// R4-C model checks: create the probe SQLite database with QtSql and verify
// the QML delegates bound to TableListModel / SqlListModel.
// R4-C 模型检查：用 QtSql 创建探针 SQLite 数据库，并验证绑定到
// TableListModel / SqlListModel 的 QML 委托。

#include "prism_host_shim.h"

#include <QDir>
#include <QEventLoop>
#include <QFile>
#include <QMetaObject>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSqlDatabase>
#include <QSqlError>
#include <QSqlQuery>
#include <QStringList>
#include <QTimer>
#include <QVariant>

#include <cstdio>

namespace {

int g_modelFailures = 0;

void modelCheck(const char *name, bool ok, const QString &detail) {
    std::printf("CHECK %-32s %s  %s\n", name, ok ? "PASS" : "FAIL",
                detail.toLocal8Bit().constData());
    std::fflush(stdout);
    if (!ok)
        ++g_modelFailures;
}

QQuickItem *findItemByName(QQuickItem *root, const QString &objectName) {
    if (!root)
        return nullptr;
    if (root->objectName() == objectName)
        return root;
    for (QQuickItem *child : root->childItems()) {
        if (QQuickItem *hit = findItemByName(child, objectName))
            return hit;
    }
    return nullptr;
}

QQuickItem *internalList(QQuickItem *wrapper) {
    if (!wrapper)
        return nullptr;
    QObject *object = wrapper->property("listView").value<QObject *>();
    return qobject_cast<QQuickItem *>(object);
}

QStringList delegateTexts(QQuickItem *listView) {
    QStringList texts;
    if (!listView)
        return texts;
    QQuickItem *content =
        listView->property("contentItem").value<QQuickItem *>();
    if (!content)
        return texts;
    for (QQuickItem *child : content->childItems()) {
        const QVariant text = child->property("text");
        if (text.isValid() && !text.toString().isEmpty())
            texts.append(text.toString());
    }
    return texts;
}

void waitMs(int msecs) {
    QEventLoop loop;
    QTimer::singleShot(msecs, &loop, &QEventLoop::quit);
    loop.exec();
}

}  // namespace

bool prism_host_create_model_probe_database(const QString &path) {
    if (path.isEmpty())
        return false;
    QFile::remove(path);
    const QString connectionName = QStringLiteral("prism_model_probe_setup");
    bool ok = false;
    {
        QSqlDatabase db = QSqlDatabase::addDatabase(QStringLiteral("QSQLITE"),
                                                    connectionName);
        db.setDatabaseName(path);
        if (db.open()) {
            QSqlQuery create(db);
            ok = create.exec(QStringLiteral(
                "CREATE TABLE probe_rows("
                "id INTEGER PRIMARY KEY, "
                "name TEXT NOT NULL, "
                "value INTEGER NOT NULL, "
                "big INTEGER NOT NULL)"));
            if (!ok) {
                std::printf("MODEL_DB_FAIL create: %s\n",
                            create.lastError().text().toLocal8Bit().constData());
            }
            if (ok)
                ok = db.transaction();
            QSqlQuery insert(db);
            if (ok)
                ok = insert.prepare(QStringLiteral(
                    "INSERT INTO probe_rows(id, name, value, big) "
                    "VALUES (?, ?, ?, ?)"));
            for (int i = 0; ok && i < 1000; ++i) {
                insert.bindValue(0, i);
                insert.bindValue(
                    1,
                    QStringLiteral("row_%1").arg(i, 4, 10, QLatin1Char('0')));
                insert.bindValue(2, i);
                // big = 2^32 + id: outside i32, exercises StoreValue::I64.
                // big = 2^32 + id：超出 i32，用于覆盖 StoreValue::I64。
                insert.bindValue(3, (qlonglong(1) << 32) + i);
                ok = insert.exec();
                if (!ok) {
                    std::printf("MODEL_DB_FAIL insert %d: %s\n", i,
                                insert.lastError()
                                    .text()
                                    .toLocal8Bit()
                                    .constData());
                }
            }
            if (ok)
                ok = db.commit();
            db.close();
        } else {
            std::printf("MODEL_DB_FAIL open: %s\n",
                        db.lastError().text().toLocal8Bit().constData());
        }
    }
    QSqlDatabase::removeDatabase(connectionName);
    return ok && QFile::exists(path);
}

bool prism_host_create_router_shard_database(const QString &path, int firstId,
                                             int step, int rows) {
    if (path.isEmpty() || step <= 0 || rows <= 0)
        return false;
    QFile::remove(path);
    const QString connectionName = QStringLiteral("prism_router_probe_setup");
    bool ok = false;
    {
        QSqlDatabase db = QSqlDatabase::addDatabase(QStringLiteral("QSQLITE"),
                                                    connectionName);
        db.setDatabaseName(path);
        if (db.open()) {
            QSqlQuery create(db);
            ok = create.exec(QStringLiteral(
                "CREATE TABLE router_rows("
                "id INTEGER PRIMARY KEY, "
                "name TEXT NOT NULL)"));
            if (!ok) {
                std::printf("ROUTER_DB_FAIL create: %s\n",
                            create.lastError().text().toLocal8Bit().constData());
            }
            if (ok)
                ok = db.transaction();
            QSqlQuery insert(db);
            if (ok)
                ok = insert.prepare(QStringLiteral(
                    "INSERT INTO router_rows(id, name) VALUES (?, ?)"));
            for (int i = 0; ok && i < rows; ++i) {
                const int id = firstId + i * step;
                insert.bindValue(0, id);
                insert.bindValue(
                    1,
                    QStringLiteral("row_%1").arg(id));
                ok = insert.exec();
                if (!ok) {
                    std::printf("ROUTER_DB_FAIL insert %d: %s\n", id,
                                insert.lastError()
                                    .text()
                                    .toLocal8Bit()
                                    .constData());
                }
            }
            if (ok)
                ok = db.commit();
            db.close();
        } else {
            std::printf("ROUTER_DB_FAIL open: %s\n",
                        db.lastError().text().toLocal8Bit().constData());
        }
    }
    QSqlDatabase::removeDatabase(connectionName);
    return ok && QFile::exists(path);
}

int prism_host_run_model_checks(QQuickWindow *window) {
    g_modelFailures = 0;
    QQuickItem *root = window ? window->contentItem() : nullptr;

    QQuickItem *table = findItemByName(root, QStringLiteral("tableProbeList"));
    modelCheck("model table list present", table != nullptr,
               QStringLiteral("found=%1").arg(table != nullptr));
    if (table) {
        const QStringList texts = delegateTexts(internalList(table));
        modelCheck("model table delegate count", texts.size() == 10,
                   QStringLiteral("count=%1").arg(texts.size()));
        modelCheck("model table first row", texts.contains(QStringLiteral("Row 0:0")),
                   QStringLiteral("first=%1").arg(texts.value(0)));
        modelCheck("model table middle row",
                   texts.contains(QStringLiteral("Row 5:5")),
                   QStringLiteral("middle=%1").arg(texts.value(texts.size() / 2)));
        modelCheck("model table last row", texts.contains(QStringLiteral("Row 9:9")),
                   QStringLiteral("last=%1").arg(texts.value(texts.size() - 1)));
    }

    QQuickItem *sql = findItemByName(root, QStringLiteral("sqlProbeList"));
    modelCheck("model sql list present", sql != nullptr,
               QStringLiteral("found=%1").arg(sql != nullptr));
    if (sql) {
        const int count = sql->property("count").toInt();
        modelCheck("model sql count in qml", count == 1000,
                   QStringLiteral("count=%1").arg(count));
        // Scroll into the middle; QML then asks SqlListModel for page 10.
        // 滚动到中间位置；QML 会向 SqlListModel 请求第 10 页。
        const bool invoked = QMetaObject::invokeMethod(
            sql, "scrollToIndex", Qt::DirectConnection,
            Q_ARG(QVariant, 500));
        waitMs(600);
        const QStringList texts = delegateTexts(internalList(sql));
        modelCheck("model sql scrolled row",
                   invoked && texts.contains(QStringLiteral("row_0500")),
                   QStringLiteral("invoked=%1 visible=%2 first=%3")
                       .arg(invoked)
                       .arg(texts.size())
                       .arg(texts.value(0)));
    }

    QQuickItem *rustList = findItemByName(root, QStringLiteral("rustProbeList"));
    modelCheck("model rust list present", rustList != nullptr,
               QStringLiteral("found=%1").arg(rustList != nullptr));
    if (rustList) {
        // Three rows: basic.rs inserted two plus one through
        // begin/endInsertRows before registering the model.
        // 三行：basic.rs 在注册模型前经 begin/endInsertRows 插入了两行再加一行。
        const QStringList initial = delegateTexts(internalList(rustList));
        modelCheck("model rust initial count", initial.size() == 3,
                   QStringLiteral("count=%1").arg(initial.size()));
        modelCheck("model rust inserted row",
                   initial.contains(QStringLiteral("probe/c.txt:renamed:false")),
                   QStringLiteral("has-inserted-row=%1").arg(initial.size()));
        // Scroll to the last delegate so every row has been rendered at
        // least once, then assert the edited cell reads back its new value.
        // The method lives on the PrismQML ListView wrapper, not on its
        // internal QQuickListView — same target as the SQL check above.
        // 滚动到最后一个委托使每行至少渲染一次，再断言被编辑单元格读回新值。
        // 该方法挂在 PrismQML ListView 包装上而非其内部 QQuickListView——与
        // 上面 SQL 检查相同的目标。
        QMetaObject::invokeMethod(rustList, "scrollToIndex",
                                  Qt::DirectConnection, Q_ARG(QVariant, 2));
        waitMs(400);
        const QStringList afterScroll = delegateTexts(internalList(rustList));
        const bool stagedVisible =
            afterScroll.contains(QStringLiteral("probe/b.txt:added:true"));
        modelCheck("model rust staged cell", stagedVisible,
                   QStringLiteral("visible=%1").arg(afterScroll.size()));
    }

    std::printf("%s failures=%d\n",
                g_modelFailures == 0 ? "MODEL_SELFCHECK_OK"
                                     : "MODEL_SELFCHECK_FAIL",
                g_modelFailures);
    std::fflush(stdout);
    return g_modelFailures;
}
