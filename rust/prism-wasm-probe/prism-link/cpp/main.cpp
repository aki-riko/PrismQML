// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Stage 4 entry: construct prism::App (which registers every context object and
// pulls the prism archive in), load the cxx-qt QML module, then run the WASM
// runtime checks. Results go back to the QML page as console.log lines so the
// browser console can be grepped for "WASM_RUNTIME".
// 阶段 4 入口: 构造 prism::App(注册全部 context 对象并拉入 prism 归档),
// 加载 cxx-qt QML 模块, 再执行 WASM 运行时检查。结果经 QML 的 console.log
// 输出, 可在浏览器控制台按 "WASM_RUNTIME" 检索。
#include "prism/App.h"
#include "prism/ConfigManager.h"
#include "prism/SystemTray.h"
#include "prism/Theme.h"

#include <QElapsedTimer>
#include <QFile>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QSqlDatabase>
#include <QSqlQuery>
#include <QSqlError>
#include <QTimer>
#include <QUrl>
#include <QVariant>

namespace {

void emitRuntimeCheck(QObject *root, const QString &line) {
    if (!root)
        return;
    QMetaObject::invokeMethod(root, "wasmLog", Q_ARG(QVariant, QVariant(line)));
}

void runSqliteCheck(QObject *root) {
    const QString connection = QStringLiteral("wasm_probe_conn");
    const QString path = QStringLiteral("/tmp/wasm_probe.db");
    QFile::remove(path);
    bool ok = false;
    QString detail;
    {
        QSqlDatabase db = QSqlDatabase::addDatabase(QStringLiteral("QSQLITE"),
                                                    connection);
        db.setDatabaseName(path);
        ok = db.open();
        if (ok) {
            QSqlQuery query(db);
            ok = query.exec(QStringLiteral(
                "CREATE TABLE probe (id INTEGER PRIMARY KEY, name TEXT)"));
            if (ok)
                ok = query.exec(QStringLiteral(
                    "INSERT INTO probe (id, name) VALUES (1, 'wasm')"));
            if (ok)
                ok = query.exec(QStringLiteral("SELECT name FROM probe WHERE id=1"));
            if (ok && query.next())
                ok = query.value(0).toString() == QLatin1String("wasm");
            else
                ok = false;
            if (!ok)
                detail = query.lastError().text();
            db.close();
        } else {
            detail = db.lastError().text();
        }
    }
    QSqlDatabase::removeDatabase(connection);
    emitRuntimeCheck(
        root,
        QStringLiteral("WASM_RUNTIME check=sqlite result=%1 detail=%2 path=%3")
            .arg(ok ? QStringLiteral("OK") : QStringLiteral("FAIL"))
            .arg(detail.isEmpty() ? QStringLiteral("write_read_back")
                                  : detail)
            .arg(path));
}

void runTrayCheck(QObject *root, prism::App &app) {
    const bool available = prism::SystemTrayIcon::isAvailable();
    prism::SystemTrayIcon &tray = app.createSystemTrayIcon(
        QString(), QStringLiteral("wasm probe"));
    tray.show();
    tray.showMessage(QStringLiteral("wasm probe"), QStringLiteral("tray call"));
    emitRuntimeCheck(
        root,
        QStringLiteral("WASM_RUNTIME check=system_tray result=OK "
                       "detail=isAvailable=%1")
            .arg(available ? 1 : 0));
}

void runConfigManagerCheck(QObject *root) {
    prism::ConfigManager *config = prism::ConfigManager::instance();
    if (!config) {
        emitRuntimeCheck(
            root, QStringLiteral("WASM_RUNTIME check=config_manager_persist "
                                 "result=FAIL detail=no_instance"));
        return;
    }
    QElapsedTimer timer;
    timer.start();
    prism::setAccentColor(QStringLiteral("#12AB34"));
    const qint64 callMs = timer.elapsed();
    QTimer::singleShot(700, root, [root, callMs]() {
        prism::ConfigManager *config = prism::ConfigManager::instance();
        const bool pending = config && config->persistencePending();
        emitRuntimeCheck(
            root,
            QStringLiteral("WASM_RUNTIME check=config_manager_persist "
                           "result=%1 detail=call_ms=%2 pending_after_700ms=%3")
                .arg(pending ? QStringLiteral("PENDING")
                             : QStringLiteral("SETTLED"))
                .arg(callMs)
                .arg(pending ? 1 : 0));
    });
}

}  // namespace

int main(int argc, char *argv[]) {
    // Explicit config path enables appearance persistence, which is the
    // ConfigManager QtConcurrent path exercised below.
    // 显式配置路径开启外观持久化, 即下面要验证的 ConfigManager QtConcurrent 路径。
    prism::App app(argc, argv, QStringLiteral("qrc:/qt/qml/PrismQML"), true,
                   QStringLiteral("/tmp/wasm_probe_config.json"), true);

    QQmlApplicationEngine *engine = app.engine();
    engine->rootContext()->setContextProperty(
        QStringLiteral("wasmRuntimeChecks"), true);
    engine->load(QUrl(QStringLiteral(
        "qrc:/qt/qml/com/prismqml/wasm_probe/qml/main.qml")));
    if (engine->rootObjects().isEmpty())
        return 1;

    QObject *root = engine->rootObjects().constFirst();
    runSqliteCheck(root);
    runTrayCheck(root, app);
    runConfigManagerCheck(root);
    return app.exec();
}
