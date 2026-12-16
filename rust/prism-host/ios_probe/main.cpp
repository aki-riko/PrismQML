// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// iOS probe Qt half: bundle the prism-host static library into a .app and
// drive the Rust probe state machine.
// iOS 探针 Qt 半边：把 prism-host 静态库打包成 .app 并驱动 Rust 探针状态机。
//
// All checks live in Rust (src/bin/ios_probe.rs); this file only links the
// static library through prism-host's CMake export, forwards frameSwapped of
// the probe window to the Rust side, and exits the loop after a fixed delay.
// 全部检查都在 Rust 侧（src/bin/ios_probe.rs）；本文件只经 prism-host 的
// CMake 导出链接静态库、把探针窗口的 frameSwapped 转发给 Rust 侧，并在固定
// 延时后退出事件循环。
#include <QElapsedTimer>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQmlListReference>
#include <QQueue>
#include <QQuickItem>
#include <QQuickWindow>
#include <QString>
#include <QTimer>
#include <QUrl>

#include <cstddef>
#include <cstdint>
#include <cstdio>

// C bridge exported by the prism-host static library (src/ios_probe.rs)。
// 旧版曾声明 namespace prism_host { quit/exec }，但 Rust 侧从未导出该
// C++ 符号（CI 证据：Undefined symbols prism_host::exec/quit）——
// 现全部经 #[no_mangle] extern "C" 导出，逐个对应。
// C bridge exported by the prism-host static library (src/ios_probe.rs).
// The old namespace prism_host { quit/exec } declaration named C++ symbols
// the Rust side never exported (CI evidence: Undefined symbols
// prism_host::exec/quit) — everything now crosses as #[no_mangle]
// extern "C" symbols, one per line below.
extern "C" bool prism_ios_probe_start();
extern "C" bool prism_ios_probe_window();
extern "C" std::size_t prism_ios_probe_root();
extern "C" void prism_ios_probe_page(bool found);
extern "C" void prism_ios_probe_frame();
extern "C" void prism_ios_probe_finish();
extern "C" int prism_ios_probe_exec();
extern "C" void prism_ios_probe_quit();

// 递归按 objectName 查找 QQuickItem（镜像 prism::Window::findChildByName,
// WindowNavigation.cpp:381-398：根对象是 QQuickWindow 时从 contentItem
// 开始递归 childItems；该方法未导出到 Rust 门面，故在本侧自行遍历）。
// 只走 childItems 而非 children()：页面根是 QQuickItem，children() 含
// QObject 兄弟节点，语义与 findChildByName 不一致。
// Recursive objectName lookup over QQuickItems (mirrors
// prism::Window::findChildByName, WindowNavigation.cpp:381-398: when the
// root is a QQuickWindow it starts from contentItem and recurses over
// childItems; that method is not exported through the Rust facade, so this
// side walks the tree itself). childItems() and not children(): the page
// root is a QQuickItem and children() also contains QObject siblings, which
// would diverge from findChildByName's semantics.
static bool has_quick_item_named(QQuickItem *item, const char *name) {
    if (!item)
        return false;
    if (item->objectName() == QLatin1String(name))
        return true;
    const auto children = item->childItems();
    for (QQuickItem *child : children) {
        if (has_quick_item_named(child, name))
            return true;
    }
    return false;
}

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
static void dump_tree_forensics(std::size_t root_address) {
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

// Qt 消息处理器：给每条经 qWarning/qDebug/qInfo 的消息（含
// WindowNavigation.cpp:352 的"页面已创建 page_ N"行）加 elapsedMs
// 时间戳，用于判定页面创建与查找的先后顺序。必须在 QCoreApplication
// 构造后安装（shim 的 App::new 已构造）；prism 自己的
// installQtMessageHandler（cpp/src/Logger.cpp:75）可能被它覆盖或被它
// 覆盖——谁后装谁生效，本处理器在 App 构造之后安装，故生效。
// Qt message handler: timestamp every qWarning/qDebug/qInfo line
// (including WindowNavigation.cpp:352's "页面已创建 page_ N") with
// elapsedMs, to order the page creation against the lookups. Must be
// installed after the QCoreApplication exists (App::new in the shim
// already constructed it); prism's own installQtMessageHandler
// (cpp/src/Logger.cpp:75) and this one last-write-wins — this one is
// installed after App construction, so it takes effect.
static QElapsedTimer *g_probe_clock = nullptr;

static void probe_message_handler(QtMsgType type, const QMessageLogContext &,
                                  const QString &message) {
    const char *level = "info";
    switch (type) {
    case QtDebugMsg: level = "debug"; break;
    case QtWarningMsg: level = "warning"; break;
    case QtCriticalMsg: level = "critical"; break;
    case QtFatalMsg: level = "fatal"; break;
    default: break;
    }
    const qint64 elapsed = g_probe_clock ? g_probe_clock->elapsed() : -1;
    std::printf("RUST_HOST_IOS qt=%s elapsedMs=%lld %s\n", level,
                static_cast<long long>(elapsed),
                message.toUtf8().constData());
    std::fflush(stdout);
}

// root 地址转 QObject*；0 返回 nullptr。（qmlEngine 需要对象指针。）
// Turn a root address into a QObject*; 0 yields nullptr (qmlEngine needs an
// object pointer).
static QObject *root_object_of(std::size_t root_address) {
    if (root_address == 0)
        return nullptr;
    return reinterpret_cast<QObject *>(static_cast<std::uintptr_t>(root_address));
}

int main(int argc, char *argv[]) {
    // Rust 侧探针的 prism::App 即 QApplication（shim 以固定 argv 构造），
    // 本文件不再另建 prism::App：双 App 会触发 C++ 的 s_instance qFatal。
    // 参数未用：argv 由 Rust 侧固定提供。
    // The Rust-side probe's prism::App IS the QApplication (the shim
    // constructs it with fixed argv); this file must not create another one —
    // two Apps trip the C++ s_instance qFatal. argc/argv stay unused: the
    // Rust side supplies them.
    (void) argc;
    (void) argv;

    // 时间基准：stage=page 与 finish 取证行都带 elapsedMs，用于判定页面
    // 创建与查找的先后顺序（run 49780639035 的时序推测判据）。
    // Time base: the stage=page and finish forensics lines carry elapsedMs
    // to order the page creation against the lookups (the timing conjecture
    // from run 49780639035).
    QElapsedTimer probe_clock;
    probe_clock.start();
    g_probe_clock = &probe_clock;
    qInstallMessageHandler(probe_message_handler);

    // 1) start：Rust 侧探针的 prism::App（shim 以固定 argv 构造）即 Qt 应用
    // + QML 引擎；Rust 侧记录 app 检查。
    // 1) start: the Rust-side probe's prism::App (the shim constructs it with
    // fixed argv) IS the Qt app + QML engine; the Rust side records the app
    // check.
    if (!prism_ios_probe_start()) {
        std::printf("RUST_HOST_IOS stage=app result=FAIL error=start\n");
        std::fflush(stdout);
    }

    // 2) window：Split 窗口（WindowsSplit.qml）+ 空页面行，然后 show()。
    // 2) window: Split window (WindowsSplit.qml) + empty page row, then show().
    if (!prism_ios_probe_window()) {
        std::printf("RUST_HOST_IOS stage=window result=FAIL\n");
        std::fflush(stdout);
    }

    // 3) root：非空根对象即 PrismQML 组件加载成功（qrc 模块）；Rust 记录 qml。
    // 3) root: a non-null root proves the PrismQML component loaded (qrc
    // module); the Rust side records qml.
    const std::size_t root = prism_ios_probe_root();
    std::printf("RUST_HOST_IOS stage=root result=%s root=%zu\n",
                root != 0 ? "OK" : "FAIL", root);
    std::fflush(stdout);

    // 3b) page：在根对象子树中找 objectName 为 probeIosPage 的 QQuickItem
    // （IosProbePage.qml 的根；见 has_quick_item_named 注释）。首屏页面
    // 经 currentPageChanged → ensurePageCreated 懒创建（Window.cpp:392-395
    // 连接、WindowNavigation.cpp:271），show() 后未必已实例化，故先同步
    // 查一次，再在首帧回调里复查一次；Rust 侧只记录首次结果
    // （prism_ios_probe_page 幂等语义见 report_page）。
    // 3b) page: look for the QQuickItem named probeIosPage under the root
    // object's subtree (the root of IosProbePage.qml; see the
    // has_quick_item_named comment). The first page is created lazily via
    // currentPageChanged -> ensurePageCreated (Window.cpp:392-395
    // connection, WindowNavigation.cpp:271) and may not be instantiated
    // right after show(), so look synchronously once and re-check from the
    // first frame callback; the Rust side records only the first result
    // (prism_ios_probe_page's idempotent semantics, see report_page).
    auto report_page = [root, &probe_clock](bool log) {
        if (root == 0) {
            // root 为空时不打 stage 行也不上报：Rust 侧 finish 会补记
            // page FAIL，避免 stage=page 行与最终检查行矛盾。
            // A null root prints no stage line and reports nothing: the
            // Rust side's finish records the page FAIL, keeping the
            // stage=page line consistent with the final check.
            return;
        }
        auto *root_object =
            reinterpret_cast<QObject *>(static_cast<std::uintptr_t>(root));
        QQuickItem *start = nullptr;
        if (auto *win = qobject_cast<QQuickWindow *>(root_object))
            start = win->contentItem();
        else
            start = qobject_cast<QQuickItem *>(root_object);
        const bool found = has_quick_item_named(start, "probeIosPage");
        if (log) {
            std::printf("RUST_HOST_IOS stage=page result=%s elapsedMs=%lld\n",
                        found ? "OK" : "FAIL",
                        static_cast<long long>(probe_clock.elapsed()));
            std::fflush(stdout);
        }
        prism_ios_probe_page(found);
    };
    report_page(true);

    // 3c) 时钟对照实验（run 49793541285 卡点=QML Timer 未触发的区分性
    // 实验；Qt 文档 qml-qtqml-timer.html："The Timer type is synchronized
    // with the animation timer."，动画时钟是否推进未验证）。三项对照 +
    // 一项手动补触发，产品代码一律不动：
    //   ① cppTimer：QTimer::singleShot(50) —— 事件循环里的普通定时器；
    //   ② qmlTimer：同引擎 QQmlComponent 创建 Timer{50} —— QML 动画时钟；
    //   ③ 动画时钟：NumberAnimation 驱动 probeAnimValue，finish 前读值；
    //   ④ 手动补触发：finish 前 1 秒 setProperty("active", true) 置
    //      coreLoader，finish 时复查迁移三件套。
    // 判读：①有②无③为0 → 动画时钟没推进；①也无 → 事件循环本身有问题；
    // 三项都有而 startupTimer 仍不触发 → 问题在别处。④单独判读
    // （区分"没触发"与"触发了但迁移失败"）。
    // 3c) clock comparison experiment (run 49793541285's verdict input:
    // the QML Timer never fired; Qt docs qml-qtqml-timer.html: "The Timer
    // type is synchronized with the animation timer." — whether the
    // animation clock advances is unverified). Three comparisons plus one
    // manual re-trigger; no product code is touched:
    //   ① cppTimer: QTimer::singleShot(50) — an ordinary event-loop timer;
    //   ② qmlTimer: a Timer{50} created through the same engine — the QML
    //   animation clock; ③ an animation clock: a NumberAnimation driving
    //   probeAnimValue, read before finish; ④ manual re-trigger: set
    //   coreLoader's active one second before finish, then re-check the
    //   migration trio at finish.
    // Verdict: ①yes②no③0 → the animation clock stalls; ①no too → the
    // event loop itself is broken; all three yes while startupTimer still
    // does not fire → the problem lies elsewhere. ④ is read separately
    // (never fired vs fired-but-migration failed).
    QQmlEngine *probe_engine = qmlEngine(root_object_of(root));
    if (probe_engine) {
        // ① cppTimer：50ms 与 WindowsSplitStartupTimer.interval 同值。
        // ① cppTimer: 50 ms, matching WindowsSplitStartupTimer.interval.
        QTimer::singleShot(50, [elapsed = probe_clock.elapsed()] {
            std::printf("RUST_HOST_IOS probe=cppTimer fired elapsedMs=%lld\n",
                        static_cast<long long>(
                            g_probe_clock ? g_probe_clock->elapsed() : elapsed));
            std::fflush(stdout);
        });

        // ② qmlTimer：同引擎 setData 创建（父对象=根窗口，随窗口销毁）。
        // 消息经探针的消息处理器输出（probe_message_handler）。
        // ② qmlTimer: created via setData on the same engine (parented to
        // the root window, destroyed with it). Its console.log crosses the
        // probe's message handler (probe_message_handler).
        QQmlComponent qml_timer_component(probe_engine);
        qml_timer_component.setData(QByteArray(
            "import QtQuick\n"
            "Timer { interval: 50; running: true; onTriggered: console.log("
            "\"RUST_HOST_IOS probe=qmlTimer fired\") }\n"),
            QUrl(QStringLiteral("inline")));
        if (qml_timer_component.isError()) {
            std::printf("RUST_HOST_IOS probe=qmlTimer error=create\n");
            std::fflush(stdout);
        } else {
            qml_timer_component.create();
        }

        // ③ 动画时钟：createQmlObject 是 Qt builtin 的 Q_INVOKABLE 方法
    // （qqmlbuiltinfunctions_p.h:152-153），不是 QQmlEngine 静态成员；
    // 经 rootContext 取 Qt 对象调用。probeAnimHost（QtObject）带
    // probeAnimValue 属性与 NumberAnimation，父对象=根窗口。
    // ③ animation clock: createQmlObject is a Q_INVOKABLE method of the
    // Qt builtin (qqmlbuiltinfunctions_p.h:152-153), not a QQmlEngine
    // static; fetch the Qt object through rootContext and invoke it.
    // probeAnimHost (a QtObject) carries probeAnimValue and a
    // NumberAnimation, parented to the root window.
        QObject *qt_builtin = probe_engine->rootContext()->contextProperty("Qt").value<QObject *>();
        if (!qt_builtin) {
            std::printf("RUST_HOST_IOS probe=animation error=no-qt-builtin\n");
            std::fflush(stdout);
        } else {
            QObject *anim_host = nullptr;
            QMetaObject::invokeMethod(
                qt_builtin, "createQmlObject", Qt::DirectConnection,
                Q_RETURN_ARG(QObject *, anim_host),
                Q_ARG(QString, QStringLiteral(
                    "import QtQuick\n"
                    "QtObject { objectName: \"probeAnimHost\"\n"
                    "  property real probeAnimValue: 0\n"
                    "  property QtObject anim: NumberAnimation {\n"
                    "    target: parent; property: \"probeAnimValue\"; running: true;\n"
                    "    duration: 200; from: 0; to: 1 }\n"
                    "}")),
                Q_ARG(QObject *, root_object_of(root)),
                Q_ARG(QUrl, QUrl(QStringLiteral("inline"))));
            if (!anim_host) {
                std::printf("RUST_HOST_IOS probe=animation error=create\n");
                std::fflush(stdout);
            }
        }
    } else {
        std::printf("RUST_HOST_IOS probe=engine result=MISSING\n");
        std::fflush(stdout);
    }

    // 4) frame：把根窗口（即根对象自身）的 frameSwapped 转发为 Rust 帧计数；
    // 首帧即记录 frame 检查。
    // 4) frame: forward frameSwapped of the root window (the root object is
    // the window itself) as Rust frame ticks; the first one records frame.
    if (auto *win = qobject_cast<QQuickWindow *>(
            root != 0 ? reinterpret_cast<QObject *>(static_cast<std::uintptr_t>(root))
                      : nullptr)) {
        // context 对象必须是 win：threaded render loop 下 frameSwapped 由
        // 渲染线程发出（Qt 文档语义；修复前探针的回调是否真的在渲染线程上
        // 运行未验证——run 49764970006 取证五个入口都是 ThreadId(1)、
        // QSG_RENDER_LOOP 未设，只能证明补 context 后回调回到 GUI 线程），
        // 带 context 后信号自动走 queued 连接回 GUI 线程。
        // The context object must be win: under the threaded render loop
        // frameSwapped is emitted on the render thread (Qt's documented
        // semantics; whether the probe's callback actually ran there
        // before the fix is unverified — run 49764970006's forensics show
        // ThreadId(1) on all five entries with QSG_RENDER_LOOP unset,
        // which only proves the callbacks return to the GUI thread once
        // the context object is supplied); with a context the connection
        // auto-queues back to the GUI thread.
        QObject::connect(win, &QQuickWindow::frameSwapped, win,
                         [report_page] {
                             prism_ios_probe_frame();
                             // 首帧后在 GUI 线程复查页面：report_page 的
                             // 第二次调用只在仍未记录时生效（Rust 侧
                             // 幂等），此处 log=false 避免重复 stage 行。
                             // Re-check the page on the GUI thread after
                             // the first frame: report_page's second call
                             // only takes effect while nothing was recorded
                             // yet (idempotent on the Rust side); log=false
                             // keeps the stage line singular.
                             report_page(false);
                         });
    }

    // 3d) finish 前 1 秒（1500ms 时）：读动画值（③ 后半）并手动补触发
    // coreLoader（④）。补触发后给 900ms 让异步 component 与迁移完成，
    // 2400ms 的 finish 取证再查迁移三件套。QML Timer 与动画时钟同源于
    // 动画时钟（Qt 文档），startupTimer 若因动画时钟停摆而不触发，
    // probeAnimValue 停在 0；若动画在跑而 startupTimer 仍不触发，问题
    // 在别处。④ 的 setProperty 直接改 QML 属性（WindowsSplit.qml:66 的
    // active: false 是初始值，非绑定，运行期赋值合法）。
    // 3d) one second before finish (at 1500 ms): read the animation value
    // (③'s second half) and manually re-trigger coreLoader (④). The
    // re-trigger gets 900 ms for the asynchronous component and the
    // migration to finish; the 2400-2500 ms forensics then re-check the
    // migration trio. The QML Timer and the animation clock share the
    // animation clock (Qt docs): if the clock stalls, probeAnimValue stays
    // 0 and startupTimer never fires; if the animation runs while
    // startupTimer still does not fire, the problem lies elsewhere. ④'s
    // setProperty writes the QML property directly (WindowsSplit.qml:66's
    // active: false is an initial value, not a binding, so a runtime write
    // is legal).
    QTimer::singleShot(1500, [root] {
        QObject *root_object = root_object_of(root);
        if (!root_object)
            return;
        // ③ 动画值：findChild 按 objectName 取 probeAnimHost 再读属性。
        // ③ animation value: findChild by objectName, then read the property.
        QObject *anim_host =
            root_object->findChild<QObject *>(QStringLiteral("probeAnimHost"));
        if (anim_host) {
            const QVariant value = anim_host->property("probeAnimValue");
            std::printf(
                "RUST_HOST_IOS probe=animation value=%s elapsedMs=%lld\n",
                value.isValid() ? value.toString().toUtf8().constData() : "INVALID",
                static_cast<long long>(g_probe_clock ? g_probe_clock->elapsed() : -1));
        } else {
            std::printf("RUST_HOST_IOS probe=animation value=MISSING\n");
        }
        // ④ 手动补触发：与 startupTimer.onTriggered 的赋值同路径。
        // ④ manual re-trigger: the same write as startupTimer.onTriggered.
        QObject *core_loader = root_object->findChild<QObject *>(
            QStringLiteral("windowsSplitCoreLoader"));
        if (core_loader) {
            core_loader->setProperty("active", true);
            std::printf("RUST_HOST_IOS probe=manualTrigger result=SET elapsedMs=%lld\n",
                        static_cast<long long>(g_probe_clock ? g_probe_clock->elapsed() : -1));
        } else {
            std::printf("RUST_HOST_IOS probe=manualTrigger result=MISSING\n");
        }
        std::fflush(stdout);
    });

    // 5) finish：固定延时后打印树取证、summary 并退出事件循环。模拟器上
    // 首帧与加载均应在该窗口内完成；渲染失败时超时路径同样收尾。事件循环
    // 属 Rust 侧探针的 prism::App（shim 内部持有），退出经
    // prism_ios_probe_quit。取证在 finish 之前：2500ms 后页面必已创建完，
    // 此时的三项输出是"时序 / 树不同 / 容器不在 childItems 链上"三个
    // 未验证推测的判据（run 49780639035 的 page FAIL）。
    // 5) finish: after the fixed delay, print the tree forensics, the
    // summary and quit the event loop. Loading and the first frame must
    // finish within this window on the simulator; the timeout path
    // finalizes on failure too. The event loop belongs to the Rust-side
    // probe's prism::App (held by the shim); quitting goes through
    // prism_ios_probe_quit. The forensics run before finish: 2500 ms in,
    // the page must exist, and the three dumps are the verdict input for
    // the three unverified conjectures (run 49780639035's page FAIL).
    QTimer::singleShot(2500, [root, &probe_clock] {
        dump_tree_forensics(root);
        std::printf("RUST_HOST_IOS forensics=done elapsedMs=%lld\n",
                    static_cast<long long>(probe_clock.elapsed()));
        std::fflush(stdout);
        prism_ios_probe_finish();
        prism_ios_probe_quit();
    });

    // Rust 侧 App::exec 即 QApplication::exec；退出码经 C 桥回传。
    // The Rust-side App::exec IS QApplication::exec; the exit code crosses
    // the C bridge.
    const int code = static_cast<int>(prism_ios_probe_exec());
    std::fflush(stdout);
    return code;
}