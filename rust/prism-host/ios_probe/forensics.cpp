// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// iOS 探针的树/迁移链取证（从 main.cpp 拆出：crate 的 .cpp 同受 AGENTS.md
// 5.1 的 700 行硬上限约束，tests/tooling/test_rust_host_line_limits.py 扫描
// 整个 crate）。main.cpp 经 dump_tree_forensics 声明调用本文件定义。
// Tree/migration-chain forensics of the iOS probe (split out of main.cpp:
// every .cpp under the crate is bound by AGENTS.md 5.1's 700-line hard
// limit, enforced by tests/tooling/test_rust_host_line_limits.py scanning
// the whole crate). main.cpp declares dump_tree_forensics and calls the
// definition here.
#include <QQueue>
#include <QQmlListReference>
#include <QQuickItem>
#include <QQuickWindow>
#include <QString>

#include <cstddef>
#include <cstdint>
#include <cstdio>

// main.cpp 定义的静态助手（拆分文件间共享：声明在此，定义在 main.cpp）。
// Static helpers defined in main.cpp (shared across the split files:
// declared here, defined there).
bool has_quick_item_named(QQuickItem *item, const char *name);

// ==================== 取证（run 49780639035 的 page FAIL 判据） ====================
// ==================== Forensics (verdict input for run 49780639035's page FAIL) =====
//
// 页面已创建（qDebug "页面已创建 page_ 0"）但 contentItem 子树找不到
// probeIosPage。三种推测（时序 / 树不同 / 容器不在 childItems 链上）都
// 未验证，finish 前（2500ms 后）按审查要求逐项打印：
// The page was created (qDebug "页面已创建 page_ 0") yet probeIosPage is
// missing from the contentItem subtree. Three conjectures (timing /
// different tree / container off the childItems chain) are all unverified;
// before finish (2500 ms in) print each item the review asked for:
//   1) re-run has_quick_item_named for probeIosPage and page_0;
//   2) QObject-tree findChild<QObject*>, then the found object's
//      parentItem() chain (objectName + class name per level) up to the
//      top, and whether its window() equals the root;
//   3) dump the first 4 childItems levels from contentItem (max 60 lines).
void dump_tree_forensics(std::size_t root_address) {
    if (root_address == 0) {
        std::printf("RUST_HOST_IOS forensics=tree result=SKIP root=0\n");
        std::fflush(stdout);
        return;
    }
    auto *root_object =
        reinterpret_cast<QObject *>(static_cast<std::uintptr_t>(root_address));
    QQuickItem *start = nullptr;
    QQuickWindow *window = nullptr;
    if (auto *win = qobject_cast<QQuickWindow *>(root_object)) {
        window = win;
        start = win->contentItem();
    } else {
        start = qobject_cast<QQuickItem *>(root_object);
    }

    // 1) childItems 子树复查。/ Re-check over the childItems subtree.
    std::printf("RUST_HOST_IOS forensics=childItems name=probeIosPage result=%s\n",
                has_quick_item_named(start, "probeIosPage") ? "FOUND" : "MISSING");
    std::fflush(stdout);
    std::printf("RUST_HOST_IOS forensics=childItems name=page_0 result=%s\n",
                has_quick_item_named(start, "page_0") ? "FOUND" : "MISSING");
    std::fflush(stdout);

    // 2) QObject 树查找 + parentItem 链。/ QObject-tree lookup + parentItem chain.
    QObject *page_object = root_object->findChild<QObject *>(QStringLiteral("probeIosPage"));
    std::printf("RUST_HOST_IOS forensics=findChild name=probeIosPage result=%s\n",
                page_object ? "FOUND" : "MISSING");
    std::fflush(stdout);
    if (page_object) {
        int depth = 0;
        for (QObject *link = page_object; link && depth < 32; ++link = link->parent()) {
            if (auto *item = qobject_cast<QQuickItem *>(link)) {
                std::printf(
                    "RUST_HOST_IOS forensics=parentChain depth=%d objectName=%s class=%s\n",
                    depth, item->objectName().isEmpty() ? "<empty>"
                                                        : item->objectName().toUtf8().constData(),
                    item->metaObject()->className());
            } else {
                std::printf(
                    "RUST_HOST_IOS forensics=parentChain depth=%d objectName=%s class=%s (not QQuickItem)\n",
                    depth,
                    link->objectName().isEmpty() ? "<empty>"
                                                 : link->objectName().toUtf8().constData(),
                    link->metaObject()->className());
            }
            std::fflush(stdout);
            ++depth;
        }
        // QObject::window() 是 QWindow 的保护成员（qobject.h），QQuickItem
        // 的公开 window() 才可用；页面根应为 QQuickItem，非 Item 时按
        // QQuickWindow 的 window() 比对不可行，打印 UNSUPPORTED。
        // QObject::window() is a protected member (qobject.h); only
        // QQuickItem's public window() is usable. The page root should be
        // a QQuickItem; for a non-item root the comparison against
        // QQuickWindow's window() is not available — print UNSUPPORTED.
        if (auto *page_item = qobject_cast<QQuickItem *>(page_object)) {
            const bool same_window = window && page_item->window() == window;
            std::printf("RUST_HOST_IOS forensics=windowMatch result=%s\n",
                        same_window ? "MATCH" : "DIFFER");
        } else {
            std::printf("RUST_HOST_IOS forensics=windowMatch result=UNSUPPORTED (page is not a QQuickItem)\n");
        }
        std::fflush(stdout);
    }

    // 3) contentItem 起按 childItems 打印前 4 层（最多 60 行）。
    // 3) dump the first 4 childItems levels from contentItem (max 60 lines).
    int printed = 0;
    // BFS 队列携带深度；(item, depth) 逐层展开。
    // BFS queue carrying depth; expand (item, depth) level by level.
    QQueue<QPair<QQuickItem *, int>> queue;
    for (QQuickItem *child : start ? start->childItems() : QList<QQuickItem *>())
        queue.enqueue(qMakePair(child, 1));
    while (!queue.isEmpty() && printed < 60) {
        const auto entry = queue.dequeue();
        ++printed;
        std::printf(
            "RUST_HOST_IOS forensics=tree depth=%d objectName=%s class=%s\n",
            entry.second,
            entry.first->objectName().isEmpty()
                ? "<empty>"
                : entry.first->objectName().toUtf8().constData(),
            entry.first->metaObject()->className());
        if (entry.second < 4) {
            for (QQuickItem *child : entry.first->childItems())
                queue.enqueue(qMakePair(child, entry.second + 1));
        }
    }
    std::printf("RUST_HOST_IOS forensics=tree lines=%d\n", printed);
    std::fflush(stdout);

    // 4) 迁移链运行时取值（run 49789354258 的第四种情况判据）。静态链
    // （WindowsSplit.qml:57-79 / WindowsSplitStartupTimer.qml:11-20 /
    // NavigationWindowCore.qml:363-386 原文）：
    //   WindowsSplitStartupTimer(startupTimer, running: true,
    //     interval: Enums.window.splitStartupDelayMs=50)
    //     → onTriggered: coreLoader.active = true
    //   coreLoader(windowsSplitCoreLoader, asynchronous: true,
    //     sourceComponent: coreComponent)
    //     → onLoaded: _moveDefaultPages(pages, stackedWidget.containerItem)
    //       + _dismissSplashWhenReady(stackedWidget)
    //   _splashLoader(windowSplashLoader, active: window.splashEnabled,
    //     sourceComponent: window.splashComponent)
    // 全部属性名按上述原文经 QObject::property() 读取；对象找不到打
    // MISSING，不猜。
    // 4) runtime values along the migration chain (the verdict input for
    // run 49789354258's fourth case). Static chain (WindowsSplit.qml:57-79
    // / WindowsSplitStartupTimer.qml:11-20 / NavigationWindowCore.qml:363-386):
    //   WindowsSplitStartupTimer(startupTimer, running: true, interval:
    //   Enums.window.splitStartupDelayMs=50) -> onTriggered:
    //   coreLoader.active = true; coreLoader(windowsSplitCoreLoader,
    //   asynchronous: true, sourceComponent: coreComponent) -> onLoaded:
    //   _moveDefaultPages(pages, stackedWidget.containerItem) +
    //   _dismissSplashWhenReady(stackedWidget); _splashLoader
    //   (windowSplashLoader, active: window.splashEnabled, sourceComponent:
    //   window.splashComponent). Every property name below comes from that
    //   source via QObject::property(); a missing object prints MISSING —
    //   nothing is guessed.
    auto read_bool_prop = [](QObject *object, const char *name) -> QString {
        if (!object)
            return QStringLiteral("MISSING(object)");
        const QVariant value = object->property(name);
        if (!value.isValid())
            return QStringLiteral("MISSING(property)");
        return value.toString();
    };
    QObject *split_root = root_object;
    QObject *core_loader = split_root->findChild<QObject *>(QStringLiteral("windowsSplitCoreLoader"));
    QObject *startup_timer = split_root->findChild<QObject *>(QStringLiteral("windowsSplitStartupTimer"));
    QObject *splash_loader = split_root->findChild<QObject *>(QStringLiteral("windowSplashLoader"));
    std::printf("RUST_HOST_IOS forensics=migration coreLoader=%s startupTimer=%s splashLoader=%s\n",
                core_loader ? "FOUND" : "MISSING",
                startup_timer ? "FOUND" : "MISSING",
                splash_loader ? "FOUND" : "MISSING");
    std::printf("RUST_HOST_IOS forensics=prop name=coreLoader.active value=%s\n",
                read_bool_prop(core_loader, "active").toUtf8().constData());
    // Loader::status 与 item：Loader 的 status 是 QLoaderEngine 的枚举属性。
    // Loader::status and item: status is the QLoaderEngine enum property.
    if (core_loader) {
        std::printf("RUST_HOST_IOS forensics=prop name=coreLoader.status value=%s\n",
                    read_bool_prop(core_loader, "status").toUtf8().constData());
        const QVariant item_value = core_loader->property("item");
        QObject *item = item_value.value<QObject *>();
        std::printf("RUST_HOST_IOS forensics=prop name=coreLoader.item value=%s\n",
                    item ? item->metaObject()->className() : "null");
    }
    std::printf("RUST_HOST_IOS forensics=prop name=startupTimer.running value=%s\n",
                read_bool_prop(startup_timer, "running").toUtf8().constData());
    if (startup_timer) {
        std::printf("RUST_HOST_IOS forensics=prop name=startupTimer.interval value=%s\n",
                    read_bool_prop(startup_timer, "interval").toUtf8().constData());
    }
    std::printf("RUST_HOST_IOS forensics=prop name=splashLoader.active value=%s\n",
                read_bool_prop(splash_loader, "active").toUtf8().constData());
    // 条件属性（NavigationWindowCore.qml 原文行号）：splashEnabled:36、
    // _fastSplashExternalCover:79、visible（QWindow 内建）。
    // Condition properties (NavigationWindowCore.qml source line numbers):
    // splashEnabled:36, _fastSplashExternalCover:79, visible (QWindow builtin).
    std::printf("RUST_HOST_IOS forensics=prop name=splashEnabled value=%s\n",
                read_bool_prop(split_root, "splashEnabled").toUtf8().constData());
    std::printf("RUST_HOST_IOS forensics=prop name=_fastSplashExternalCover value=%s\n",
                read_bool_prop(split_root, "_fastSplashExternalCover").toUtf8().constData());
    if (auto *win = qobject_cast<QQuickWindow *>(split_root)) {
        std::printf("RUST_HOST_IOS forensics=prop name=window.visible value=%s\n",
                    win->isVisible() ? "true" : "false");
        std::fflush(stdout);
    }
    // 外壳 pages 暂存列表长度（NavigationWindowCore 的 default pages）。
    // Length of the shell's staged pages list (the default pages list).
    {
        QQmlListReference staged(split_root, "pages");
        const int count = staged.isValid() ? staged.count() : -1;
        std::printf("RUST_HOST_IOS forensics=prop name=pages.count value=%d\n", count);
    }
    // 迁移终点核对：staged page_0 是否已迁入内容栈。page_0 的 parentItem
    // 非空即已被 _moveDefaultPage 挂进容器（WindowsSplit.qml:74-79 的
    // onLoaded 路径）；parentItem 为空且仍在 pages 列表即滞留暂存
    // （run 49789354258 的 parentChain 已示 page_0 的父是 mainWindow）。
    // Migration-endpoint check: whether the staged page_0 moved into the
    // content stack. A non-null parentItem means _moveDefaultPage already
    // reparented it into the container (the onLoaded path of
    // WindowsSplit.qml:74-79); a null parentItem while still listed under
    // pages means it is still staged (run 49789354258's parentChain showed
    // page_0's parent is mainWindow).
    {
        QObject *page_zero = split_root->findChild<QObject *>(QStringLiteral("page_0"));
        if (page_zero) {
            if (auto *page_item = qobject_cast<QQuickItem *>(page_zero)) {
                QQuickItem *parent_item = page_item->parentItem();
                std::printf(
                    "RUST_HOST_IOS forensics=prop name=page_0.parentItem value=%s\n",
                    parent_item
                        ? (parent_item->objectName().isEmpty()
                               ? "<empty>"
                               : parent_item->objectName().toUtf8().constData())
                        : "<null>");
            } else {
                std::printf(
                    "RUST_HOST_IOS forensics=prop name=page_0.parentItem value=NOT_A_QQuickItem\n");
            }
        } else {
            std::printf("RUST_HOST_IOS forensics=prop name=page_0.parentItem value=MISSING\n");
        }
    }
    std::fflush(stdout);
}
