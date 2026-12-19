// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ host - Window navigation group contract (mirrors Python _nav_slots)
// PrismQML C++ 宿主 - Window 导航分组契约 (镜像 Python _nav_slots)
//
// Covers: page indices returned with group headers in front, the bottom click
// callback coordinate, bottom groups being rejected, translated parents, a
// single page history shared by the Split return button and Window::goBack(),
// the default page created at show, and page/timer lifetime after ~Window.
// 覆盖: 分组头在前时 addPage 的返回值、底部点击回调坐标、底部分组被拒绝、翻译父项,
// Split 返回按钮与 Window::goBack() 共用同一份页面历史, show 时创建默认页, 以及
// ~Window 之后页面与定时器的生命周期。全部在 offscreen 平台运行。
#include "prism/App.h"
#include "prism/Registry.h"
#include "prism/Window.h"
#include "NativeWindowQmlTestSupport.h"
#include "TestProcess.h"

#include <QApplication>
#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QEvent>
#include <QEventLoop>
#include <QFile>
#include <QJSValue>
#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtQml/qqmlincubator.h>
#include <QTemporaryDir>
#include <QTest>
#include <QTimer>
#include <new>

static int g_failed = 0;
#define CHECK(cond, name) do { \
    if (cond) qInfo() << "  PASS:" << name; \
    else { qCritical() << "  FAIL:" << name; ++g_failed; } \
} while (0)

namespace {

constexpr int kShellReadyTimeoutMs = 5000;
constexpr int kSettleMs = 200;
// Well past the 16ms lazy-page timer in Window::onCurrentPageChanged.
// 远长于 Window::onCurrentPageChanged 中 16ms 的懒加载定时器。
constexpr int kLazyTimerWaitMs = 200;
// Keys present in every i18n dictionary, so the group text really translates.
// 每份 i18n 词典都有的 key, 保证分组头文本确实被翻译。
const QString kGroupKey = QStringLiteral("gallery_bd0935ebd5850f3c");
const QString kChildKey = QStringLiteral("gallery_ad1c50c9367c756d");

bool writePage(const QTemporaryDir &dir, const QString &fileName, const QString &objectName) {
    QFile file(dir.filePath(fileName));
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate))
        return false;
    const QByteArray qml = QStringLiteral("import QtQuick\nItem { objectName: \"%1\" }\n")
                               .arg(objectName).toUtf8();
    return file.write(qml) == qml.size();
}

// `var` properties come back as QJSValue; normalise to a variant list.
// var 属性读回时是 QJSValue, 统一转成 QVariantList。
QVariantList qmlList(const QVariant &value) {
    if (value.metaType() == QMetaType::fromType<QJSValue>())
        return value.value<QJSValue>().toVariant().toList();
    return value.toList();
}

QQuickItem *findItem(QQuickItem *item, const QString &objectName) {
    if (!item)
        return nullptr;
    if (item->objectName() == objectName)
        return item;
    for (QQuickItem *child : item->childItems()) {
        if (QQuickItem *found = findItem(child, objectName))
            return found;
    }
    return nullptr;
}

// The page whose root has `pageName` inside the page_N container, or null.
// page_N 容器里根对象名为 pageName 的页面, 没有则为空。
QQuickItem *pageInContainer(QObject *root, int index, const QString &pageName) {
    auto *window = qobject_cast<QQuickWindow *>(root);
    QQuickItem *container = window
        ? findItem(window->contentItem(), QStringLiteral("page_%1").arg(index)) : nullptr;
    if (!container)
        return nullptr;
    for (QQuickItem *child : container->childItems()) {
        if (child->objectName() == pageName)
            return child;
    }
    return nullptr;
}

bool containerHoldsPage(QObject *root, int index, const QString &pageName) {
    return pageInContainer(root, index, pageName) != nullptr;
}

int countPagesInContainer(QObject *root, int index, const QString &pageName) {
    auto *window = qobject_cast<QQuickWindow *>(root);
    QQuickItem *container = window
        ? findItem(window->contentItem(), QStringLiteral("page_%1").arg(index)) : nullptr;
    if (!container)
        return 0;
    int count = 0;
    for (QQuickItem *child : container->childItems()) {
        if (child->objectName() == pageName)
            ++count;
    }
    return count;
}

// Whether any message holds `text`; matches are echoed so a failure shows them.
// 是否有消息包含 text; 命中的消息会回显, 失败时可直接看到原文。
bool mentions(const QStringList &messages, const QString &text) {
    bool found = false;
    for (const QString &message : messages) {
        if (message.contains(text)) {
            qInfo().noquote() << "    captured:" << message;
            found = true;
        }
    }
    return found;
}

// Collects warning-or-worse messages while alive; debug lines are dropped, so
// the "page created" debug log never counts as a failure.
// 存活期间收集 warning 及以上级别的消息; 丢弃 debug, "页面已创建" 日志不计为失败。
class WarningCapture {
public:
    explicit WarningCapture(QStringList &warnings) {
        s_warnings = &warnings;
        m_previous = qInstallMessageHandler(handleMessage);
    }
    ~WarningCapture() {
        qInstallMessageHandler(m_previous);
        s_warnings = nullptr;
    }
    WarningCapture(const WarningCapture &) = delete;
    WarningCapture &operator=(const WarningCapture &) = delete;

private:
    static void handleMessage(QtMsgType type, const QMessageLogContext &,
                              const QString &message) {
        if (s_warnings && type != QtDebugMsg && type != QtInfoMsg)
            s_warnings->append(message);
    }

    inline static QStringList *s_warnings = nullptr;
    QtMessageHandler m_previous = nullptr;
};

QObject *objectProperty(QObject *object, const char *name) {
    return object ? object->property(name).value<QObject *>() : nullptr;
}

int currentIndex(prism::Window &window) {
    return window.rootObject()->property("currentIndex").toInt();
}

QVariantMap rowFor(const QVariantList &rows, int modelIndex) {
    for (const QVariant &row : rows) {
        const QVariantMap map = row.toMap();
        if (map.value(QStringLiteral("modelIndex")).toInt() == modelIndex)
            return map;
    }
    return {};
}

bool waitForShell(QObject *root) {
    return QTest::qWaitFor([root]() {
        return objectProperty(root, "navigationView") != nullptr
            && objectProperty(root, "stackedWidget") != nullptr;
    }, kShellReadyTimeoutMs);
}

// Drive the same QML routing a real bottom-item click runs.
// 走真实底部项点击所执行的同一条 QML 路由。
bool clickBottomItem(QObject *root, int localIndex) {
    QVariant routed;
    return QMetaObject::invokeMethod(
        root, "_handleBottomItemClicked", Q_RETURN_ARG(QVariant, routed),
        Q_ARG(QVariant, QVariant(localIndex)),
        Q_ARG(QVariant, QVariant::fromValue(objectProperty(root, "navigationView"))),
        Q_ARG(QVariant, QVariant::fromValue(objectProperty(root, "stackedWidget"))),
        Q_ARG(QVariant, root->property("pageSources")));
}

struct SplitRows {
    int translatedGroup = 0, translatedChild = 0, literalGroup = 0, literalChild = 0;
    int topPage = 0, bottomGroup = 0, settings = 0, about = 0;
};

SplitRows registerSplitRows(prism::Window &w, const QTemporaryDir &dir) {
    using prism::NavPosition;
    SplitRows rows;
    rows.translatedGroup = w.addTranslatedGroup(kGroupKey, QStringLiteral("Folder"));
    rows.translatedChild = w.addTranslatedPage(
        dir.filePath(QStringLiteral("NavPage0.qml")), QStringLiteral("Home"), kChildKey,
        NavPosition::Top, true, true, kGroupKey);
    rows.literalGroup = w.addGroup(QStringLiteral("Literal Group"), QStringLiteral("Folder"));
    rows.literalChild = w.addPage(
        dir.filePath(QStringLiteral("NavPage1.qml")), QStringLiteral("Document"),
        QStringLiteral("Child B"), NavPosition::Top, true, true,
        QStringLiteral("Literal Group"));
    rows.topPage = w.addPage(dir.filePath(QStringLiteral("NavPage2.qml")),
                             QStringLiteral("Comment"), QStringLiteral("Top C"));
    QStringList messages;
    {
        prism::test::QtMessageCapture capture(messages);
        rows.bottomGroup = w.addGroup(QStringLiteral("Bottom Group"), QString(),
                                      NavPosition::Bottom);
    }
    CHECK(messages.join(QLatin1Char('\n')).contains(QStringLiteral("addGroup")),
          "底部分组头被拒绝时输出警告");
    rows.settings = w.addPage(dir.filePath(QStringLiteral("NavPage3.qml")),
                              QStringLiteral("Settings"), QStringLiteral("Settings"),
                              NavPosition::Bottom);
    rows.about = w.addPage(QString(), QStringLiteral("Person"), QStringLiteral("About"),
                           NavPosition::Bottom, /*selectable=*/false);
    return rows;
}

void checkSplitIndices(const SplitRows &rows) {
    CHECK(rows.translatedGroup == -1, "addTranslatedGroup 不持有页面索引, 返回 -1");
    CHECK(rows.literalGroup == -1, "addGroup 不持有页面索引, 返回 -1");
    CHECK(rows.translatedChild == 0, "分组头之后的首个页面索引为 0");
    CHECK(rows.literalChild == 1, "第二个分组头不挤动后续页面索引");
    CHECK(rows.topPage == 2, "顶部第三个页面索引为 2");
    CHECK(rows.bottomGroup == -1, "addGroup(Bottom) 被拒绝并返回 -1");
    CHECK(rows.settings == 3, "底部页面索引接在全部顶部页面之后");
    CHECK(rows.about == 4, "底部功能项索引为 4");
}
// The QML the host generated: translated parents must evaluate to the header text.
// 宿主生成的 QML: 翻译父项求值后必须等于分组头文本。
void checkGeneratedRows(QObject *root) {
    const QVariantList top = qmlList(root->property("navigationItems"));
    const QVariantList bottom = qmlList(root->property("bottomNavigationItems"));
    CHECK(top.size() == 5, "顶部生成 5 行(2 个分组头 + 3 个页面)");
    CHECK(bottom.size() == 2, "底部只生成 2 行, 被拒绝的分组头不出现");
    if (top.size() != 5 || bottom.size() != 2)
        return;
    const QVariantMap group = top.at(0).toMap();
    const QVariantMap child = top.at(1).toMap();
    const QString groupText = group.value(QStringLiteral("text")).toString();
    CHECK(group.value(QStringLiteral("isGroup")).toBool(), "翻译分组头带 isGroup=true");
    CHECK(!groupText.isEmpty() && groupText != kGroupKey, "翻译分组头文本已被翻译");
    CHECK(child.value(QStringLiteral("parent")).toString() == groupText,
          "翻译子项的 parent 求值为分组头的翻译文本");
    CHECK(top.at(3).toMap().value(QStringLiteral("parent")).toString()
              == QStringLiteral("Literal Group"),
          "字面子项的 parent 保持字面文本");
    CHECK(top.at(4).toMap().value(QStringLiteral("parent")).toString().isEmpty(),
          "顶层页面没有 parent");
    CHECK(!child.contains(QStringLiteral("key")), "顶部项不带 page_N key");
    CHECK(bottom.at(0).toMap().value(QStringLiteral("key")).toString()
              == QStringLiteral("page_3"),
          "底部首个页面的 key 为 page_3");
    CHECK(bottom.at(1).toMap().value(QStringLiteral("key")).toString()
              == QStringLiteral("page_4"),
          "底部功能项的 key 为 page_4");

    // Groups default to expanded (NavigationView.defaultGroupsExpanded, see
    // 45543884), so each child appears as a depth-1 display row whose `parent`
    // is its header's text -- proof NavigationTree hung it under the group
    // instead of orphaning it at top level.
    // 分组默认展开(NavigationView.defaultGroupsExpanded, 见 45543884), 子项以
    // depth>=1 的显示行出现且 `parent` 等于分组头文本——说明 NavigationTree 把
    // 它挂到了分组之下, 而不是沦为顶层孤儿。
    const QVariantList rows = qmlList(
        objectProperty(root, "navigationView")->property("_displayRows"));
    CHECK(rowFor(rows, 0).value(QStringLiteral("hasChildren")).toBool(),
          "翻译分组头在导航中拥有子项");
    const QVariantMap translatedChildRow = rowFor(rows, 1);
    CHECK(!translatedChildRow.isEmpty(), "翻译子项出现在显示行中(分组默认展开)");
    CHECK(translatedChildRow.value(QStringLiteral("depth")).toInt() >= 1,
          "翻译子项显示行 depth >= 1, 挂在分组头之下");
    CHECK(!translatedChildRow.value(QStringLiteral("parent")).toString().isEmpty()
              && translatedChildRow.value(QStringLiteral("parent")).toString()
                     == rowFor(rows, 0).value(QStringLiteral("text")).toString(),
          "翻译子项的 parent 等于分组头文本, 不是顶层孤儿");
    CHECK(rowFor(rows, 2).value(QStringLiteral("hasChildren")).toBool(),
          "字面分组头在导航中拥有子项");
    const QVariantMap literalChildRow = rowFor(rows, 3);
    CHECK(!literalChildRow.isEmpty(), "字面子项出现在显示行中(分组默认展开)");
    CHECK(literalChildRow.value(QStringLiteral("depth")).toInt() >= 1,
          "字面子项显示行 depth >= 1, 挂在分组头之下");
    CHECK(!literalChildRow.value(QStringLiteral("parent")).toString().isEmpty()
              && literalChildRow.value(QStringLiteral("parent")).toString()
                     == rowFor(rows, 2).value(QStringLiteral("text")).toString(),
          "字面子项的 parent 等于分组头文本, 不是顶层孤儿");
}

// Bottom clicks report the same page index addPage returned.
// 底部点击回调的索引与 addPage 返回值同一坐标。
void checkBottomClicks(prism::Window &w, const SplitRows &rows, QList<int> &clicked) {
    QObject *root = w.rootObject();
    clicked.clear();
    CHECK(clickBottomItem(root, 1), "底部功能项点击路由可调用");
    CHECK(clicked.size() == 1 && clicked.at(0) == rows.about,
          "功能项点击回调索引等于其 addPage 返回值");
    CHECK(currentIndex(w) != rows.about, "功能项点击不切页");

    clicked.clear();
    CHECK(clickBottomItem(root, 0), "底部页面项点击路由可调用");
    CHECK(clicked.size() == 1 && clicked.at(0) == rows.settings,
          "底部页面点击回调索引等于其 addPage 返回值");
    CHECK(currentIndex(w) == rows.settings, "底部页面点击切到对应页面槽位");
    CHECK(objectProperty(root, "navigationView")->property("_currentKey").toString()
              == QStringLiteral("page_3"),
          "底部选中指示落在被点击的页面项上");
    CHECK(QTest::qWaitFor([root]() {
              return containerHoldsPage(root, 3, QStringLiteral("nav_page_3"));
          }, kShellReadyTimeoutMs),
          "底部页面经 currentPageChanged 懒加载进 page_3");
}

// Example from the review: visit 0 -> 1 -> 2, press the shell return button,
// then Window::goBack() must continue down the same history to page 0.
// 评审给出的例子: 访问 0 -> 1 -> 2, 按外壳返回按钮, 之后 Window::goBack() 必须沿
// 同一份历史回到第 0 页(两份历史并存时会跳回第 2 页)。
void checkSingleHistory(prism::Window &w) {
    QObject *root = w.rootObject();
    QObject *history = objectProperty(root, "pageHistory");
    CHECK(history != nullptr, "Split 外壳暴露 pageHistory");
    if (!history)
        return;
    CHECK(!w.canGoBack() && !w.hasPreviousPage(), "首页时没有上一页");
    w.navigateTo(1);
    w.navigateTo(2);
    CHECK(currentIndex(w) == 2 && w.canGoBack(), "navigateTo 后可返回");
    CHECK(containerHoldsPage(root, 1, QStringLiteral("nav_page_1")),
          "navigateTo 创建 page_1");

    QVariant moved;
    CHECK(QMetaObject::invokeMethod(history, "goBack", Q_RETURN_ARG(QVariant, moved))
              && moved.toBool(),
          "外壳返回按钮的 goBack 成功");
    CHECK(currentIndex(w) == 1, "外壳返回后位于第 1 页");
    CHECK(w.canGoBack() && w.hasPreviousPage(), "外壳返回后仍有上一页");
    CHECK(w.goBack(), "Window::goBack 返回 true");
    CHECK(currentIndex(w) == 0, "Window::goBack 沿同一历史回到第 0 页");
    CHECK(!w.canGoBack() && !w.hasPreviousPage(), "回到首页后没有上一页");
    CHECK(!w.goBack(), "历史为空时 Window::goBack 返回 false");
    CHECK(!history->property("canGoBack").toBool(), "外壳返回按钮同步变为不可用");
}

// Without a shell history (Bar), the C++ stack keeps working as before.
// 外壳没有自带历史时(Bar), C++ 历史栈保持原行为。
void checkCppHistory(prism::App &app, const QTemporaryDir &dir) {
    prism::Window &w = app.createWindow(prism::WindowType::Bar);
    w.setSplash(false);
    for (int i = 0; i < 3; ++i)
        w.addPage(dir.filePath(QStringLiteral("NavPage%1.qml").arg(i)),
                  QStringLiteral("Home"), QStringLiteral("Bar %1").arg(i));
    w.show();
    CHECK(w.rootObject() != nullptr && waitForShell(w.rootObject()),
          "Bar 导航外壳已就绪");
    if (!w.rootObject())
        return;
    QTest::qWait(kSettleMs);
    CHECK(!w.rootObject()->property("pageHistory").isValid(), "Bar 外壳没有 pageHistory");
    w.navigateTo(1);
    w.navigateTo(2);
    CHECK(w.canGoBack(), "Bar: navigateTo 后可返回");
    CHECK(w.goBack() && currentIndex(w) == 1, "Bar: goBack 回到第 1 页");
    CHECK(w.goBack() && currentIndex(w) == 0, "Bar: goBack 回到第 0 页");
    CHECK(!w.goBack() && !w.canGoBack(), "Bar: 历史为空时 goBack 返回 false");
}

// Storage for a Window the test destroys itself; App-created windows live until
// App teardown. Reusing the storage for a new Window of the same type is well
// defined, and a stale `this` then reaches the new object instead of freed memory.
// 测试自行销毁的 Window 的存储; App 创建的窗口要活到 App 析构。在同一存储上构造同类型
// 新 Window 是良定义的, 残留的 this 因此落到新对象上, 而不是已释放的内存。
struct WindowSlot {
    alignas(prism::Window) unsigned char bytes[sizeof(prism::Window)];
};

prism::Window *constructWindow(WindowSlot &slot, prism::App &app, const QTemporaryDir &dir) {
    auto *w = new (slot.bytes) prism::Window(
        app.engine(), prism::resolveImportPath(), prism::WindowType::Bar);
    w->setSplash(false);
    for (int i = 0; i < 3; ++i)
        w->addPage(dir.filePath(QStringLiteral("NavPage%1.qml").arg(i)),
                   QStringLiteral("Home"), QStringLiteral("Owned %1").arg(i));
    return w;
}

void showAndSettle(prism::Window &w, QStringList &startupWarnings) {
    WarningCapture capture(startupWarnings);
    w.show();
    if (w.rootObject())
        waitForShell(w.rootObject());
    QTest::qWait(kSettleMs);
}

// The default page exists once the shell is up, with no lookup warning.
// 外壳就绪后默认页已存在, 且没有容器查找告警。
void checkStartupPage(QObject *root, const QStringList &startupWarnings) {
    CHECK(!mentions(startupWarnings, QStringLiteral("page_")),
          "启动期间没有 page_N 容器告警");
    CHECK(containerHoldsPage(root, 0, QStringLiteral("nav_page_0")),
          "外壳就绪后未导航即已创建 page_0");
}

// A created page is a QObject child of its container. 已创建页面是其容器的 QObject 子对象。
QPointer<QQuickItem> checkPageOwnership(prism::Window &w) {
    QObject *root = w.rootObject();
    w.navigateTo(1);
    QQuickItem *page = pageInContainer(root, 1, QStringLiteral("nav_page_1"));
    auto *window = qobject_cast<QQuickWindow *>(root);
    QQuickItem *container = window
        ? findItem(window->contentItem(), QStringLiteral("page_1")) : nullptr;
    CHECK(page != nullptr, "navigateTo(1) 创建 page_1");
    CHECK(page && page->parent() == container, "page_1 的 QObject 父对象是其容器");
    return QPointer<QQuickItem>(page);
}

struct DestroyObservation {
    bool rootAliveAfterNestedLoop = false;
    QStringList lateWarnings;
};

// Arm the 16ms lazy-page timer, destroy the Window from inside a slot, then run
// a nested loop: deferred deletion waits for the outer loop, timers do not. A
// never-shown sentinel takes the storage, so a stale timer that still calls
// ensurePageCreated(2) finds no root and logs the page_2 lookup warning.
// 先启动 16ms 懒加载定时器, 在槽函数内析构 Window, 再跑嵌套事件循环: 延迟删除要等外层
// 循环, 定时器不等。从未显示的哨兵 Window 接管这块存储, 残留定时器若仍调用
// ensurePageCreated(2), 会因为没有根窗口而输出 page_2 的查找告警。
DestroyObservation destroyDuringPendingLazyPage(WindowSlot &slot, prism::Window *w,
                                                prism::App &app, const QTemporaryDir &dir) {
    DestroyObservation seen;
    QPointer<QObject> root = w->rootObject();
    prism::Window *sentinel = nullptr;
    QEventLoop outer;
    QTimer::singleShot(0, &outer, [&]() {
        QMetaObject::invokeMethod(root, "currentPageChanged", Q_ARG(int, 2));
        w->~Window();
        sentinel = constructWindow(slot, app, dir);
        {
            WarningCapture capture(seen.lateWarnings);
            QEventLoop nested;
            QTimer::singleShot(kLazyTimerWaitMs, &nested, &QEventLoop::quit);
            nested.exec();
        }
        seen.rootAliveAfterNestedLoop = !root.isNull();
        outer.quit();
    });
    outer.exec();
    if (sentinel)
        sentinel->~Window();
    return seen;
}

// Startup page, page ownership and the destroyed-window timer, on one window.
// 在同一个窗口上检查启动页、页面归属与析构后的定时器。
void checkWindowLifecycle(prism::App &app, const QTemporaryDir &dir) {
    WindowSlot slot;
    prism::Window *w = constructWindow(slot, app, dir);
    QStringList startupWarnings;
    showAndSettle(*w, startupWarnings);
    QPointer<QObject> root = w->rootObject();
    const bool ready = root && objectProperty(root, "stackedWidget") != nullptr;
    CHECK(ready, "自持 Bar 外壳已就绪");
    if (!ready) {
        w->~Window();
        return;
    }
    checkStartupPage(root, startupWarnings);
    QPointer<QQuickItem> page = checkPageOwnership(*w);

    const DestroyObservation seen = destroyDuringPendingLazyPage(slot, w, app, dir);
    CHECK(seen.rootAliveAfterNestedLoop, "前提: 嵌套循环期间根窗口尚未被延迟删除");
    CHECK(!mentions(seen.lateWarnings, QStringLiteral("page_")),
          "Window 析构后懒加载定时器不再访问该 Window");
    QTest::qWait(kSettleMs);
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    CHECK(root.isNull(), "Window 析构后根窗口随延迟删除释放");
    CHECK(page.isNull(), "根窗口释放时页面经 QObject 树一并释放");
}

// Click path creates pages asynchronously; a synchronous navigateTo() for the
// same page while it is incubating must force-complete and never create twice.
// 点击路径异步创建页面; 同一页孵化中又收到同步 navigateTo() 时必须强制完成且不重复创建。
void checkAsyncClickAndSyncDedupe(prism::App &app, const QTemporaryDir &dir) {
    const QString heavyFile = QStringLiteral("NavPageHeavy2.qml");
    {
        QFile file(dir.filePath(heavyFile));
        if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            CHECK(false, "写入重页面 QML 成功");
            return;
        }
        QByteArray qml = "import QtQuick\nItem {\n    objectName: \"nav_page_2\"\n";
        for (int i = 0; i < 300; ++i) {
            qml += QStringLiteral(
                       "    Rectangle { width: 8; height: 8; x: %1 }\n").arg(i * 3).toUtf8();
        }
        qml += "}\n";
        file.write(qml);
    }

    WindowSlot slot;
    auto *w = new (slot.bytes) prism::Window(
        app.engine(), prism::resolveImportPath(), prism::WindowType::Bar);
    w->setSplash(false);
    w->addPage(dir.filePath(QStringLiteral("NavPage0.qml")), QStringLiteral("Home"),
               QStringLiteral("Async 0"));
    w->addPage(dir.filePath(QStringLiteral("NavPage1.qml")), QStringLiteral("Home"),
               QStringLiteral("Async 1"));
    w->addPage(dir.filePath(heavyFile), QStringLiteral("Home"),
               QStringLiteral("Async 2"));
    QStringList startupWarnings;
    showAndSettle(*w, startupWarnings);
    QObject *root = w->rootObject();
    const bool ready = root && objectProperty(root, "stackedWidget") != nullptr;
    CHECK(ready, "异步点击用例: Bar 外壳已就绪");
    if (!ready) {
        w->~Window();
        return;
    }

    QMetaObject::invokeMethod(root, "currentPageChanged", Q_ARG(int, 1));
    CHECK(QTest::qWaitFor([root]() {
              return containerHoldsPage(root, 1, QStringLiteral("nav_page_1"));
          }, kShellReadyTimeoutMs),
          "点击路径异步创建 page_1");

    QMetaObject::invokeMethod(root, "currentPageChanged", Q_ARG(int, 2));
    QTest::qWait(25);  // let the 16ms lazy-page timer start async creation
    w->navigateTo(2);
    CHECK(pageInContainer(root, 2, QStringLiteral("nav_page_2")) != nullptr,
          "异步孵化中同步 navigateTo(2) 立即得到 page_2");
    QTest::qWait(150);
    CHECK(countPagesInContainer(root, 2, QStringLiteral("nav_page_2")) == 1,
          "forceCompletion 后 page_2 只创建一次");
    w->~Window();
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

// User clicks A, then B while A is still pending: force-completing A must not
// release B's loading overlay; only B's own completion may finish it. A paused
// controller keeps A loading without wall-clock timing; B's lazy timer cannot
// fire before A is driven to completion, so B stays deterministically pending.
// 用户点 A 页、A 未加载完又点 B: A 强制完成时不能把 B 的遮罩一起放掉, 只有 B 就绪才收尾。
// 用暂停的控制器把 A 停在加载中, 不靠墙钟; B 的懒加载定时器来不及触发就把 A 推进到完成,
// B 因此确定停在 pending。
void checkAsyncClickRetargetKeepsOverlay(prism::App &app, const QTemporaryDir &dir) {
    WindowSlot slot;
    auto *w = new (slot.bytes) prism::Window(
        app.engine(), prism::resolveImportPath(), prism::WindowType::Bar);
    w->setSplash(false);
    w->addPage(dir.filePath(QStringLiteral("NavPage0.qml")), QStringLiteral("Home"),
               QStringLiteral("Retarget 0"));
    w->addPage(dir.filePath(QStringLiteral("NavPage1.qml")), QStringLiteral("Home"),
               QStringLiteral("Retarget A"));
    w->addPage(dir.filePath(QStringLiteral("NavPage2.qml")), QStringLiteral("Home"),
               QStringLiteral("Retarget B"));
    QStringList startupWarnings;
    showAndSettle(*w, startupWarnings);
    QObject *root = w->rootObject();
    const bool ready = root && objectProperty(root, "stackedWidget") != nullptr;
    CHECK(ready, "切页重定向用例: Bar 外壳已就绪");
    if (!ready) {
        w->~Window();
        QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        return;
    }

    QQmlIncubationController *original = app.engine()->incubationController();
    CHECK(original != nullptr, "前提: 引擎已安装分片孵化控制器");
    if (!original) {
        w->~Window();
        QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        return;
    }
    // With the default no-op controller installed, queued incubators stay in
    // Loading indefinitely, so A cannot finish while the event loop runs.
    // 安装默认空实现的控制器后, 排队的孵化器会一直停在 Loading, 事件循环期间 A 不会完成。
    QQmlIncubationController paused;
    app.engine()->setIncubationController(&paused);
    QMetaObject::invokeMethod(root, "currentPageChanged", Q_ARG(int, 1));
    CHECK(QTest::qWaitFor([&paused]() {
              return paused.incubatingObjectCount() > 0;
          }, kShellReadyTimeoutMs),
          "前提: 点击 A 后 A 页进入异步孵化");

    QMetaObject::invokeMethod(root, "currentPageChanged", Q_ARG(int, 2));
    CHECK(root->property("_pythonPendingIndex").toInt() == 2,
          "点击 B 后挂起页切换为 B");
    // Restore the real controller and complete only A; B's lazy timer has not
    // fired because no event-loop turn happened since B was clicked.
    // 恢复真实控制器并只推进 A; 点 B 后未转事件循环, B 的懒加载定时器尚未触发。
    app.engine()->setIncubationController(original);
    original->incubateFor(1000);
    CHECK(containerHoldsPage(root, 1, QStringLiteral("nav_page_1")),
          "A 页在 B 之前加载完成");
    CHECK(!containerHoldsPage(root, 2, QStringLiteral("nav_page_2")),
          "前提: A 完成时 B 仍未加载完成");
    CHECK(root->property("_pythonPendingIndex").toInt() == 2,
          "A 完成不清除 B 的挂起索引");
    CHECK(!root->property("_pythonLoadingFinishRequested").toBool(),
          "A 完成不触发 B 的遮罩收尾");
    CHECK(QTest::qWaitFor([root]() {
              return containerHoldsPage(root, 2, QStringLiteral("nav_page_2"));
          }, kShellReadyTimeoutMs),
          "B 页随后自行加载完成");
    CHECK(QTest::qWaitFor([root]() {
              return root->property("_pythonPendingIndex").toInt() == -1;
          }, kShellReadyTimeoutMs),
          "B 就绪后遮罩正常收尾");
    w->~Window();
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

// Queued page creation outside navigation: ensurePageVisible builds the page
// into its container even though no navigation ever targeted it, and hasPage
// reports membership without side effects. This is what the Rust host's
// queue_page_creation relies on — a queued index must be able to come into
// existence without being navigated to first.
// 导航之外的排队建页: ensurePageVisible 在从未导航到该页的情况下把页面建进它的
// 容器, hasPage 无副作用地报告成员关系。这正是 Rust 宿主 queue_page_creation
// 所依赖的——排队的索引必须能在不先导航的前提下真的存在。
void checkQueuedPageCreation(prism::App &app, const QTemporaryDir &dir) {
    WindowSlot slot;
    prism::Window *w = constructWindow(slot, app, dir);
    QStringList startupWarnings;
    showAndSettle(*w, startupWarnings);
    QObject *root = w->rootObject();
    const bool ready = root && objectProperty(root, "stackedWidget") != nullptr;
    CHECK(ready, "排队建页前提: Bar 外壳已就绪");
    if (!ready) {
        w->~Window();
        return;
    }
    // The Bar shell creates only its startup page; find one registered row
    // that no navigation has touched yet. That is the whole premise: a page
    // slot whose page does not exist until someone asks for it.
    // Bar 外壳只创建启动页；找一个登记过但从未被导航触及的行。这正是全部前提：
    // 一个页面槽位，其页面在有人索取之前并不存在。
    int target = -1;
    for (int index = 1; index < 3; ++index) {
        if (!w->hasPage(index)) {
            target = index;
            break;
        }
    }
    CHECK(target >= 0, "前提: 找到尚未创建的页面槽位");
    if (target < 0) {
        w->~Window();
        return;
    }
    const QString containerName = QStringLiteral("page_%1").arg(target);
    const QString pageName = QStringLiteral("nav_page_%1").arg(target);
    // Before asking, the page really is absent from the visual tree — an
    // assertion on existence, not only on the return value.
    // 索取之前，页面确实不在可视树中——断言的是存在性，不只是返回值。
    CHECK(!containerHoldsPage(root, target, pageName),
          "前提: 目标页面此刻尚不存在于其容器内");
    CHECK(w->ensurePageVisible(target), "ensurePageVisible 报告建页成功");
    CHECK(w->hasPage(target), "建页后 hasPage 为真");
    CHECK(containerHoldsPage(root, target, pageName),
          "排队建出的页面确实位于其 page_N 容器内");
    // Idempotent: a second call leaves the same page in place.
    // 幂等: 第二次调用保持同一页面不变。
    bool again = w->ensurePageVisible(target);
    CHECK(again && w->hasPage(target) && containerHoldsPage(root, target, pageName),
          "重复 ensurePageVisible 幂等");
    CHECK(!w->hasPage(-1) && !w->ensurePageVisible(-1), "越界索引被拒绝");
    // Rows added after show() are refused, so a page-less row cannot be
    // smuggled in to be created later.
    // show() 之后登记的行被拒绝, 因此无页面的行无法被偷偷留着稍后再建。
    CHECK(w->addPage(QString(), QStringLiteral("Person"), QStringLiteral("About")) == -1,
          "show() 之后 addPage 返回 -1");
    w->~Window();
}

}  // namespace

int main(int argc, char *argv[]) {
    if (!prism::test::configureNonInteractiveProcess()) return 2;
    prism::App app(argc, argv);
    using namespace prism;

    qInfo() << "=== Window navigation groups (C++ host) ===";
    QTemporaryDir dir;
    bool pagesWritten = dir.isValid();
    for (int i = 0; pagesWritten && i < 4; ++i)
        pagesWritten = writePage(dir, QStringLiteral("NavPage%1.qml").arg(i),
                                 QStringLiteral("nav_page_%1").arg(i));
    CHECK(pagesWritten, "临时页面 QML 已写入");
    if (!pagesWritten) {
        qCritical() << "TESTS_FAILED: 1";
        return 1;
    }

    Window &w = app.createWindow(WindowType::Split);
    w.setSplash(false);
    const SplitRows rows = registerSplitRows(w, dir);
    checkSplitIndices(rows);
    QList<int> clicked;
    w.onBottomItemClicked([&clicked](int index) { clicked.append(index); });
    w.show();

    QObject *root = w.rootObject();
    CHECK(root != nullptr, "Split 窗口根对象已创建");
    CHECK(root && waitForShell(root), "Split 导航外壳已就绪");
    if (root && objectProperty(root, "navigationView")) {
        QTest::qWait(kSettleMs);
        CHECK(w.addPage(QString(), QString(), QStringLiteral("late")) == -1
                  && w.addGroup(QStringLiteral("late")) == -1,
              "show() 之后添加导航行返回 -1");
        checkGeneratedRows(root);
        checkSingleHistory(w);
        checkBottomClicks(w, rows, clicked);
    }
    checkCppHistory(app, dir);
    checkWindowLifecycle(app, dir);
    checkAsyncClickAndSyncDedupe(app, dir);
    checkAsyncClickRetargetKeepsOverlay(app, dir);
    checkQueuedPageCreation(app, dir);

    qInfo() << "";
    if (g_failed == 0)
        qInfo() << "ALL_TESTS_PASSED";
    else
        qCritical() << "TESTS_FAILED:" << g_failed;
    return g_failed == 0 ? 0 : 1;
}
