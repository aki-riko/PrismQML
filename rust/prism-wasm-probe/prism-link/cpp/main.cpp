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

#include <QDir>
#include <QElapsedTimer>
#include <QFileInfo>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QSqlDatabase>
#include <QSqlQuery>
#include <QSqlError>
#include <QThread>
#include <QThreadPool>
#include <QTimer>
#include <QUrl>
#include <QVariant>

#include <functional>
#include <memory>

#if defined(Q_OS_WASM)
#  include <emscripten.h>
#endif

namespace {

// The IDBFS mount from cpp/wasm/prism_idbfs_pre.js is QDir::homePath().
// IDBFS 挂载点来自 cpp/wasm/prism_idbfs_pre.js, 即 QDir::homePath()。
QString probeConfigPath() {
    return QDir::homePath() + QStringLiteral("/wasm_probe_config.json");
}

QString probeSqlitePath() {
    return QDir::homePath() + QStringLiteral("/wasm_probe.db");
}

int probeSqliteRows() {
    const QString connection = QStringLiteral("wasm_restore_conn");
    int rows = 0;
    {
        QSqlDatabase db = QSqlDatabase::addDatabase(QStringLiteral("QSQLITE"),
                                                    connection);
        db.setDatabaseName(probeSqlitePath());
        if (db.open()) {
            QSqlQuery query(db);
            if (query.exec(QStringLiteral("SELECT COUNT(*) FROM probe"))
                && query.next()) {
                rows = query.value(0).toInt();
            }
            db.close();
        }
    }
    QSqlDatabase::removeDatabase(connection);
    return rows;
}

void emitRuntimeCheck(QObject *root, const QString &line) {
    if (!root)
        return;
    QMetaObject::invokeMethod(root, "wasmLog", Q_ARG(QVariant, QVariant(line)));
}

void runRestoreCheck(QObject *root) {
    const QFileInfo config(probeConfigPath());
    prism::ConfigManager *manager = prism::ConfigManager::instance();
    const QString accent = manager ? manager->accentColor() : QString();
    emitRuntimeCheck(
        root,
        QStringLiteral("WASM_RUNTIME check=idbfs_restore detail=config_exists=%1 "
                       "accent=%2 sqlite_rows=%3")
            .arg(config.exists() ? 1 : 0)
            .arg(accent)
            .arg(probeSqliteRows()));
}

void runSqliteCheck(QObject *root) {
    const QString connection = QStringLiteral("wasm_probe_conn");
    const QString path = probeSqlitePath();
    bool ok = false;
    QString detail;
    int rows = 0;
    {
        QSqlDatabase db = QSqlDatabase::addDatabase(QStringLiteral("QSQLITE"),
                                                    connection);
        db.setDatabaseName(path);
        ok = db.open();
        if (ok) {
            QSqlQuery query(db);
            ok = query.exec(QStringLiteral(
                "CREATE TABLE IF NOT EXISTS probe ("
                "id INTEGER PRIMARY KEY, name TEXT)"));
            if (ok)
                ok = query.exec(QStringLiteral(
                    "INSERT OR REPLACE INTO probe (id, name) VALUES (1, 'wasm')"));
            if (ok)
                ok = query.exec(QStringLiteral("SELECT name FROM probe WHERE id=1"));
            if (ok && query.next())
                ok = query.value(0).toString() == QLatin1String("wasm");
            else
                ok = false;
            if (ok && query.exec(QStringLiteral("SELECT COUNT(*) FROM probe"))
                && query.next()) {
                rows = query.value(0).toInt();
            }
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
        QStringLiteral("WASM_RUNTIME check=sqlite result=%1 detail=%2 "
                       "path=%3 rows=%4")
            .arg(ok ? QStringLiteral("OK") : QStringLiteral("FAIL"))
            .arg(detail.isEmpty() ? QStringLiteral("write_read_back")
                                  : detail)
            .arg(path)
            .arg(rows));
#if defined(Q_OS_WASM)
    // SQLite writes have no product-level sync entry point; flush here so the
    // persistence test can reload deterministically. Product sqlite relies on
    // the pre-js pagehide/visibilitychange fallback.
    // SQLite 没有产品级回写入口; 这里显式 flush 以便确定性复验。产品内
    // SQLite 依赖 pre-js 的 pagehide/visibilitychange 兜底。
    EM_ASM({
        try {
            FS.syncfs(false, function (error) {
                if (error) {
                    console.error('PRISM_IDBFS probe sqlite sync failed', error);
                } else {
                    console.log('WASM_RUNTIME check=idbfs_sync_sqlite result=OK');
                }
            });
        } catch (error) {
            console.error('PRISM_IDBFS probe sqlite sync exception', error);
        }
    });
#endif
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

    // Diagnostics only, not product logic: record the wasm thread-pool shape so
    // PENDING can be attributed to "not executed" vs "executed but signal lost"
    // vs "slow".
    // 仅诊断, 不是产品逻辑: 记录 wasm 线程池形态, 以便区分“没执行/执行了但
    // 信号没到/只是慢”。
    QThreadPool *pool = QThreadPool::globalInstance();
    emitRuntimeCheck(
        root,
        QStringLiteral("WASM_RUNTIME check=thread_pool detail=max=%1 active=%2 "
                       "ideal=%3")
            .arg(pool->maxThreadCount())
            .arg(pool->activeThreadCount())
            .arg(QThread::idealThreadCount()));

    const QString configPath = probeConfigPath();
    QElapsedTimer timer;
    timer.start();
    prism::setAccentColor(QStringLiteral("#12AB34"));
    const qint64 callMs = timer.elapsed();

    auto elapsed = std::make_shared<QElapsedTimer>(timer);
    auto poll = std::make_shared<std::function<void()>>();
    *poll = [root, callMs, configPath, pool, elapsed, poll]() {
        prism::ConfigManager *config = prism::ConfigManager::instance();
        const bool pending = config && config->persistencePending();
        const QFileInfo info(configPath);
        const qint64 ms = elapsed->elapsed();
        constexpr qint64 kPollingBudgetMs = 10000;
        if (!pending || ms >= kPollingBudgetMs) {
            emitRuntimeCheck(
                root,
                QStringLiteral(
                    "WASM_RUNTIME check=config_manager_persist result=%1 "
                    "detail=call_ms=%2 settled_ms=%3 file_exists=%4 "
                    "file_size=%5 polling_ms=%6")
                    .arg(pending ? QStringLiteral("PENDING")
                                 : QStringLiteral("SETTLED"))
                    .arg(callMs)
                    .arg(ms)
                    .arg(info.exists() ? 1 : 0)
                    .arg(info.exists() ? info.size() : -1)
                    .arg(kPollingBudgetMs));
            // Diagnostic only: confirm the committed appearance value after
            // settlement. 仅诊断: 结算后确认已提交的强调色。
            if (!pending && config) {
                emitRuntimeCheck(
                    root,
                    QStringLiteral("WASM_RUNTIME check=config_manager_accent "
                                   "detail=accent=%1")
                        .arg(config->accentColor()));
            }
            emitRuntimeCheck(
                root,
                QStringLiteral("WASM_RUNTIME check=thread_pool_end "
                               "detail=active=%1")
                    .arg(pool->activeThreadCount()));
            return;
        }
        QTimer::singleShot(500, root, *poll);
    };
    QTimer::singleShot(500, root, *poll);
}

}  // namespace

int main(int argc, char *argv[]) {
    // Explicit config path enables appearance persistence, which is the
    // ConfigManager QtConcurrent path exercised below.
    // 显式配置路径开启外观持久化, 即下面要验证的 ConfigManager QtConcurrent 路径。
    prism::App app(argc, argv, QStringLiteral("qrc:/qt/qml/PrismQML"), true,
                   probeConfigPath(), true);

    QQmlApplicationEngine *engine = app.engine();
    engine->rootContext()->setContextProperty(
        QStringLiteral("wasmRuntimeChecks"), true);
    engine->load(QUrl(QStringLiteral(
        "qrc:/qt/qml/com/prismqml/wasm_probe/qml/main.qml")));
    if (engine->rootObjects().isEmpty())
        return 1;

    QObject *root = engine->rootObjects().constFirst();
    runRestoreCheck(root);
    runSqliteCheck(root);
    runTrayCheck(root, app);
    runConfigManagerCheck(root);
    return app.exec();
}
