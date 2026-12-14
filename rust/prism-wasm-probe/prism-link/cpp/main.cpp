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

#include <QCoreApplication>
#include <QCursor>
#include <QDir>
#include <QElapsedTimer>
#include <QFileInfo>
#include <QGuiApplication>
#include <QEvent>
#include <QMetaObject>
#include <QMouseEvent>
#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSet>
#include <QSqlDatabase>
#include <QSqlQuery>
#include <QSqlError>
#include <QStringList>
#include <QThread>
#include <QThreadPool>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QWindow>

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

// Visible top-level windows are the observable effect of showMenu(): the Prism
// tray menu opens its own window on desktop, so the same call tells us what wasm
// actually does instead of assuming "no-op".
// 可见顶层窗口是 showMenu() 的可观测效果: 桌面端 Prism 托盘菜单会开独立窗口,
// 用同一计数看 wasm 究竟做了什么, 而不是假设"空操作"。
int visibleTopLevelWindows() {
    int count = 0;
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *window : windows) {
        if (window->isVisible())
            ++count;
    }
    return count;
}

// Records input/focus events while the tray menu is open. The close-on-outside-
// click path depends on focus transitions, so the event stream is the evidence.
// 菜单打开期间记录输入/焦点事件; 外部点击关闭依赖焦点变化, 事件流就是证据。
class TrayEventFilter : public QObject {
public:
    using QObject::QObject;

    std::function<void(QObject *, QEvent *)> onEvent;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override {
        if (onEvent && event)
            onEvent(watched, event);
        return false;
    }
};

// Finds the first non-empty Label under the popup content; the close-animation
// evidence samples its geometry so layout shift and rendering shift can differ.
// 找到弹层内容里的第一个非空 Label; 关闭动画取证采样它的几何, 以区分布局位移与渲染位移。
QQuickItem *findPopupTextItem(QQuickItem *item) {
    if (!item)
        return nullptr;
    if (QString::fromLatin1(item->metaObject()->className())
            .startsWith(QStringLiteral("Label"))
        && !item->property("text").toString().isEmpty()) {
        return item;
    }
    for (QQuickItem *child : item->childItems()) {
        if (QQuickItem *found = findPopupTextItem(child))
            return found;
    }
    return nullptr;
}

QString trayEventName(QEvent::Type type) {    switch (type) {
    case QEvent::MouseMove:
        return QStringLiteral("MouseMove");
    case QEvent::MouseButtonPress:
        return QStringLiteral("MouseButtonPress");
    case QEvent::MouseButtonRelease:
        return QStringLiteral("MouseButtonRelease");
    case QEvent::Enter:
        return QStringLiteral("Enter");
    case QEvent::Leave:
        return QStringLiteral("Leave");
    case QEvent::FocusIn:
        return QStringLiteral("FocusIn");
    case QEvent::FocusOut:
        return QStringLiteral("FocusOut");
    case QEvent::WindowActivate:
        return QStringLiteral("WindowActivate");
    case QEvent::WindowDeactivate:
        return QStringLiteral("WindowDeactivate");
    default:
        return QString();
    }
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
    const QString icon = QStringLiteral(
        "qrc:/qt/qml/PrismQML/controls/icons/fluent/Apps.svg");
    // Construct directly (not via App) so the probe can also exercise the
    // destructor; App owns its own trays by unique_ptr.
    // 直接构造(不走 App)以便探针也能覆盖析构; App 用 unique_ptr 持有自己的托盘。
    auto *tray = new prism::SystemTrayIcon(
        icon, QStringLiteral("wasm probe"), nullptr, app.engine(), true);
    int steps = 1;
    auto step = [root](const char *name, bool ok) {
        emitRuntimeCheck(
            root,
            QStringLiteral("WASM_RUNTIME check=tray_step step=%1 result=%2")
                .arg(QLatin1String(name))
                .arg(ok ? QStringLiteral("OK") : QStringLiteral("FAIL")));
    };
    step("create", tray != nullptr);

    prism::TrayActionOptions options;
    options.actionId = QStringLiteral("probe-action");
    options.checkable = true;
    options.checked = false;
    options.enabled = true;
    options.toolTip = QStringLiteral("probe action");
    // shared_ptr: the callback may outlive runTrayCheck's stack frame while the
    // menu window is still open for the close-semantics observation.
    // shared_ptr: 菜单窗口观察期间回调可能比 runTrayCheck 栈帧活得久。
    auto triggered = std::make_shared<int>(0);
    tray->addAction(QStringLiteral("Probe"), [triggered]() { ++*triggered; },
                    options);
    ++steps;
    step("addAction", true);
    tray->addSeparator();
    ++steps;
    step("addSeparator", true);
    const bool checkedSet = tray->setActionChecked(options.actionId, true);
    ++steps;
    step("setActionChecked", checkedSet);
    const bool enabledSet = tray->setActionEnabled(options.actionId, true);
    ++steps;
    step("setActionEnabled", enabledSet);
    tray->setToolTip(QStringLiteral("probe tooltip"));
    ++steps;
    step("setToolTip", true);
    tray->setIcon(icon);
    ++steps;
    step("setIcon", true);
    tray->showMessage(QStringLiteral("wasm probe"), QStringLiteral("tray call"));
    ++steps;
    step("showMessage", true);
    tray->show();
    ++steps;
    step("show", true);
    tray->hide();
    ++steps;
    step("hide", true);
    QSet<QWindow *> windowsBeforeSnap;
    for (QWindow *window : QGuiApplication::topLevelWindows())
        windowsBeforeSnap.insert(window);
    const int windowsBeforeMenu = visibleTopLevelWindows();
    tray->showMenu();
    const int windowsAfterMenu = visibleTopLevelWindows();
    ++steps;
    step("showMenu", true);
    emitRuntimeCheck(
        root,
        QStringLiteral("WASM_RUNTIME check=tray_menu_windows detail=before=%1 "
                       "after=%2")
            .arg(windowsBeforeMenu)
            .arg(windowsAfterMenu));
    const QPoint cursorAtShowMenu = QCursor::pos();
    emitRuntimeCheck(root, QStringLiteral("WASM_RUNTIME check=tray_menu_cursor detail=pos=%1,%2")
        .arg(cursorAtShowMenu.x()).arg(cursorAtShowMenu.y()));

    // Close-semantics evidence: isOpen plus focus ownership over the first
    // second. If the menu closes without ever owning focus, the cause is the
    // existing focus-out auto-close, not Escape or an outside click.
    // 关闭语义取证: 记录首秒内的 isOpen 与焦点归属; 若菜单从未拿到焦点就关闭,
    // 原因就是既有的失焦自动关闭, 而不是 Escape 或外部点击。
    struct MenuObservation {
        QElapsedTimer clock;
        QSet<QWindow *> beforeWindows;
        QPointer<QObject> menu;
        QPointer<QWindow> window;
        QPointer<TrayEventFilter> filter;
        QPointer<QObject> marginArea;
        QPointer<QObject> popupObject;
        QPointer<QObject> surfaceObject;
        QPointer<QQuickItem> textItem;
        QString lastTextSignature;
        QStringList recentLines;
        qint64 lastMoveMs = -1;
        int lastOpen = -1;
        int lastMarginPressed = -1;
    };
    auto observation = std::make_shared<MenuObservation>();
    observation->clock.start();
    observation->beforeWindows = windowsBeforeSnap;
    observation->menu = tray->findChild<QObject *>(
        QStringLiteral("prismSystemTrayMenu"));
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        if (!windowsBeforeSnap.contains(window)) {
            observation->window = window;
            break;
        }
    }
    // Evidence-only dump of the properties gating the wasm margin close path.
    // 仅取证: 输出 wasm 边距关闭路径依赖的产品属性。
    if (QObject *menuObject = tray->findChild<QObject *>(QStringLiteral("prismSystemTrayMenu"))) {
        QObject *popupObject = menuObject->property("_popupWindow").value<QObject *>();
        QObject *marginArea = popupObject ? popupObject->findChild<QObject *>(QStringLiteral("marginCloseArea")) : nullptr;
        QQuickItem *popupContent = popupObject ? popupObject->property("contentItem").value<QQuickItem *>() : nullptr;
        observation->popupObject = popupObject;
        observation->surfaceObject = popupObject ? popupObject->findChild<QObject *>(QStringLiteral("_popupSurface")) : nullptr;
        observation->textItem = findPopupTextItem(popupContent);
        const auto prop = [](QObject *o, const char *n) { return o ? o->property(n).toString() : QStringLiteral("<none>"); };
        emitRuntimeCheck(root, QStringLiteral("WASM_RUNTIME check=tray_menu_props platformOs=%1 marginCloseEnabled=%2 areaEnabled=%3 isOpen=%4 closeOutside=%5 panelOffset=%6 popupW=%7 popupH=%8 winW=%9 winH=%10")
            .arg(root->property("platformOs").toString()).arg(prop(popupObject, "marginCloseEnabled"))
            .arg(prop(marginArea, "enabled")).arg(prop(menuObject, "isOpen"))
            .arg(prop(menuObject, "closeOnClickOutside")).arg(prop(menuObject, "_panelOffset"))
            .arg(prop(menuObject, "popupWidth")).arg(prop(menuObject, "popupHeight"))
            .arg(prop(popupObject, "width")).arg(prop(popupObject, "height")));
        observation->marginArea = marginArea;
    }
    // Mirrors every event line to the console and to a 15-line ring shown by
    // the probe QML, so a screenshot carries the tail of the event stream.
    // 每条事件同时写控制台与 QML 显示的 15 行环形缓冲, 截图即可带回事件尾部。
    auto pushLine = [root, observation](const QString &line) {
        if (!line.contains(QStringLiteral("type=MouseMove"))) {
            observation->recentLines.append(line);
            while (observation->recentLines.size() > 15)
                observation->recentLines.removeFirst();
            QMetaObject::invokeMethod(root, "wasmEvent",
                                      Q_ARG(QVariant, QVariant(line)));
        }
        emitRuntimeCheck(root, QStringLiteral("WASM_RUNTIME %1").arg(line));
    };
    auto *eventFilter = new TrayEventFilter(root);
    eventFilter->onEvent = [pushLine, observation](QObject *watched,
                                                   QEvent *event) {
        const QString name = trayEventName(event->type());
        if (name.isEmpty())
            return;
        const qint64 elapsed = observation->clock.elapsed();
        if (event->type() == QEvent::MouseMove) {
            if (observation->lastMoveMs >= 0
                && elapsed - observation->lastMoveMs < 100)
                return;
            observation->lastMoveMs = elapsed;
        }
        const bool isMenu = watched && observation->window
                            && watched == observation->window.data();
        QString detail;
        if (event->type() == QEvent::MouseButtonPress
            || event->type() == QEvent::MouseButtonRelease) {
            auto *mouse = static_cast<QMouseEvent *>(event);
            const QPoint local = mouse->position().toPoint();
            const QPoint global = mouse->globalPosition().toPoint();
            const QPoint cursor = QCursor::pos();
            QRect menuGeometry;
            if (QWindow *menuWindow = observation->window.data())
                menuGeometry = menuWindow->geometry();
            detail = QStringLiteral(
                         " local=%1,%2 global=%3,%4 cursor=%5,%6 "
                         "menuGeom=%7,%8,%9,%10")
                         .arg(local.x())
                         .arg(local.y())
                         .arg(global.x())
                         .arg(global.y())
                         .arg(cursor.x())
                         .arg(cursor.y())
                         .arg(menuGeometry.x())
                         .arg(menuGeometry.y())
                         .arg(menuGeometry.width())
                         .arg(menuGeometry.height());
        }
        pushLine(
            QStringLiteral("check=tray_menu_event t_ms=%1 type=%2 menu=%3 "
                           "cls=%4%5")
                .arg(elapsed)
                .arg(name)
                .arg(isMenu ? 1 : 0)
                .arg(watched
                         ? QString::fromLatin1(watched->metaObject()->className())
                         : QStringLiteral("<none>"))
                .arg(detail));
    };
    QCoreApplication::instance()->installEventFilter(eventFilter);
    observation->filter = eventFilter;

    QObject::connect(
        qGuiApp, &QGuiApplication::focusWindowChanged, root,
        [pushLine, observation](QWindow *focus) {
            const bool isMenu = focus && observation->window
                                && focus == observation->window.data();
            pushLine(QStringLiteral("check=tray_menu_focus t_ms=%1 menu=%2 "
                                    "cls=%3")
                         .arg(observation->clock.elapsed())
                         .arg(isMenu ? 1 : 0)
                         .arg(focus ? QString::fromLatin1(
                                          focus->metaObject()->className())
                                    : QStringLiteral("<none>")));
        });
    if (QWindow *menuWindow = observation->window.data()) {
        QObject::connect(menuWindow, &QWindow::activeChanged, root,
                         [pushLine, observation]() {
                             QWindow *window = observation->window.data();
                             pushLine(
                                 QStringLiteral("check=tray_menu_active "
                                                "t_ms=%1 active=%2")
                                     .arg(observation->clock.elapsed())
                                     .arg(window && window->isActive() ? 1 : 0));
                         });
        if (auto *quickWindow = qobject_cast<QQuickWindow *>(menuWindow)) {
            QObject::connect(
                quickWindow, &QQuickWindow::activeFocusItemChanged, root,
                [pushLine, observation, quickWindow]() {
                    pushLine(QStringLiteral("check=tray_menu_focusitem "
                                            "t_ms=%1 has=%2")
                                 .arg(observation->clock.elapsed())
                                 .arg(quickWindow->activeFocusItem() ? 1 : 0));
                });
        }
    }
    QTimer *statePoll = new QTimer(root);
    statePoll->setInterval(25);
    QObject::connect(statePoll, &QTimer::timeout, root,
                     [root, observation, pushLine]() {
                         if (observation->clock.elapsed() > 20000)
                             return;
                         const int open =
                             observation->menu
                                 && observation->menu->property("isOpen")
                                        .toBool()
                                 ? 1
                                 : 0;
                         if (open != observation->lastOpen) {
                             observation->lastOpen = open;
                             emitRuntimeCheck(
                                 root,
                                 QStringLiteral(
                                     "WASM_RUNTIME check=tray_menu_state "
                                     "t_ms=%1 isOpen=%2")
                                     .arg(observation->clock.elapsed())
                                     .arg(open));
                         }
                         if (QObject *marginArea = observation->marginArea) {                             const int pressed =
                                 marginArea->property("pressed").toBool() ? 1
                                                                          : 0;
                             if (pressed != observation->lastMarginPressed) {
                                 observation->lastMarginPressed = pressed;
                                 emitRuntimeCheck(
                                     root,
                                     QStringLiteral(
                                         "WASM_RUNTIME "
                                         "check=margin_close_area pressed=%1 "
                                         "t_ms=%2 x=%3 y=%4 enabled=%5")
                                         .arg(pressed)
                                         .arg(observation->clock.elapsed())
                                         .arg(marginArea->property("mouseX")
                                                  .toInt())
                                         .arg(marginArea->property("mouseY")
                                                  .toInt())
                                         .arg(marginArea->property("enabled")
                                                  .toBool()
                                              ? 1
                                              : 0));
                             }
                         }
                         QQuickItem *textItem = observation->textItem;
                         QObject *popupObject = observation->popupObject;
                         if (textItem && popupObject) {
                             QQuickItem *popupContent = popupObject->property("contentItem").value<QQuickItem *>();
                             if (popupContent) {
                                 const QRectF rect = textItem->mapRectToItem(popupContent, textItem->boundingRect());
                                 const QString body = QStringLiteral(
                                     "check=tray_text_frame x=%1 y=%2 w=%3 h=%4 iw=%5 clip=%6 opacity=%7 isOpen=%8")
                                     .arg(rect.x(), 0, 'f', 1).arg(rect.y(), 0, 'f', 1)
                                     .arg(rect.width(), 0, 'f', 1).arg(rect.height(), 0, 'f', 1)
                                     .arg(textItem->property("implicitWidth").toDouble(), 0, 'f', 1)
                                     .arg(observation->menu ? observation->menu->property("_clipHeight").toDouble() : 0, 0, 'f', 1)
                                     .arg(observation->surfaceObject ? observation->surfaceObject->property("opacity").toDouble() : 0, 0, 'f', 2)
                                     .arg(observation->menu && observation->menu->property("isOpen").toBool() ? 1 : 0);
                                 if (body != observation->lastTextSignature) {
                                     observation->lastTextSignature = body;
                                     pushLine(QStringLiteral("t_ms=%1 %2").arg(observation->clock.elapsed()).arg(body));
                                 }
                             }
                         }
                     });
    statePoll->start();
    QTimer::singleShot(20600, root, [statePoll]() {
        statePoll->stop();
        statePoll->deleteLater();
    });

    // Keep the tray alive so the menu window outlives showMenu(); the browser
    // can then press Escape or click outside and the window count tells whether
    // it closed. The tray is destroyed only after the 5 s observation.
    // 保持托盘存活, 让菜单窗口在 showMenu() 之后继续存在; 浏览器按 Escape 或
    // 外部点击后, 用窗口数判断是否关闭; 5 秒观察结束后才析构托盘。
    QTimer::singleShot(1000, root, [root, windowsAfterMenu]() {
        emitRuntimeCheck(
            root,
            QStringLiteral("WASM_RUNTIME check=tray_menu_open_windows "
                           "detail=open=%1 after_showMenu=%2")
                .arg(visibleTopLevelWindows())
                .arg(windowsAfterMenu));
    });
    // The menu stays up for 20 s so a person can perform both input paths
    // (click without moving, then move and click) and screenshot the ring.
    // 菜单保持 20 秒, 让人工分别做"不移动直接点"与"移动后再点"并截图事件环。
    QTimer::singleShot(20000, root, [root, windowsAfterMenu, windowsBeforeMenu]() {
        emitRuntimeCheck(
            root,
            QStringLiteral("WASM_RUNTIME check=tray_menu_close "
                           "detail=before=%1 after_showMenu=%2 after_20s=%3")
                .arg(windowsBeforeMenu)
                .arg(windowsAfterMenu)
                .arg(visibleTopLevelWindows()));
    });
    QTimer::singleShot(20500, root,
                       [root, tray, step, steps, available,
                        usesPrismMenu = tray->usesPrismMenu(), checkedSet,
                        enabledSet, triggered, windowsBeforeMenu,
                        windowsAfterMenu, observation]() mutable {
        if (observation->filter) {
            QCoreApplication::instance()->removeEventFilter(
                observation->filter.data());
            observation->filter->deleteLater();
        }
        delete tray;
        ++steps;
        step("destroy", true);
        emitRuntimeCheck(
            root,
            QStringLiteral("WASM_RUNTIME check=system_tray result=OK "
                           "detail=isAvailable=%1 steps=%2 usesPrismMenu=%3 "
                           "checked=%4 enabled=%5 triggered=%6 menuWindows=%7-%8")
                .arg(available ? 1 : 0)
                .arg(steps)
                .arg(usesPrismMenu ? 1 : 0)
                .arg(checkedSet ? 1 : 0)
                .arg(enabledSet ? 1 : 0)
                .arg(triggered ? *triggered : 0)
                .arg(windowsBeforeMenu)
                .arg(windowsAfterMenu));
    });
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
    runConfigManagerCheck(root);
    // Tray last and delayed: showMenu() may open a popup window on wasm, and a
    // failure there must not swallow the persistence evidence above.
    // 托盘放到最后并延迟: wasm 上 showMenu() 可能弹出窗口, 此处失败不能吞掉上面的持久化证据。
    QTimer::singleShot(3000, root, [root, &app]() { runTrayCheck(root, app); });
    return app.exec();
}
