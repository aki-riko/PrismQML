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

#include <atomic>
#include <functional>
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
bool has_quick_item_named(QQuickItem *item, const char *name) {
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
// 时间基准全局指针：QTimer 回调等 lambda 经它读 elapsed()，避免捕获栈
// 对象的悬垂风险（probe_clock 是 main 的栈对象，singleShot 回调最晚在
// 它析构前触发——exec 返回后才析构，故安全；全局指针只为少一层捕获）。
// Time-base global pointer: QTimer callbacks read elapsed() through it
// instead of capturing the stack object (probe_clock is main's stack
// object; singleShot callbacks fire at latest before its destructor —
// after exec returns — so this is safe; the global pointer only saves one
// capture).
static QElapsedTimer *g_probe_clock = nullptr;

// 观察窗口状态（原子）：首帧后开始计时，等到 startupTimer 自发触发
// （running=false）或首帧后满 kObserveMaxMs，两者先到为准。固定 1500/
// 2500ms 窗口在慢 runner 上会把混杂因素带进结果（run 49834321391 的
// basic 假失败：首帧后只观察约 1.5s、3 帧就结束）。
// Observe-window state (atomic): timing starts at the first frame and ends
// at the first of startupTimer firing on its own (running=false) or
// kObserveMaxMs after it. A fixed 1500/2500 ms window let a slow runner
// pollute the results (run 49834321391's basic false failure: about 1.5 s
// and 3 frames after the first frame, then the probe ended).
static constexpr qint64 kObserveMaxMs = 8000;
static std::atomic<bool> g_observe_scheduled{false};
static std::atomic<bool> g_observe_done{false};
static std::atomic<int> g_observe_reason{0};  // 0=none 1=fired 2=timeout
// 首帧回调排程观察窗口；由 main 在连接 frameSwapped 前赋值。
// The frame callback arms the observe window; main assigns it before
// connecting frameSwapped.
static std::function<void(void)> g_observe_arm;

// 观察结束回调：打印 reason 行后进入取证与收尾。由首帧定时器或帧回调
// 触发，只执行一次。
// The observe-end callback: prints the reason line, then runs the forensics
// and finalization. Triggered by the first-frame timer or the frame
// callback; runs exactly once.
static void finish_observe(std::size_t root_address, int reason);

// 时刻取证（run 49799918429 的判读输入）：cppTimer 设定时刻、进入 exec
// 时刻、首次 frameSwapped 时刻与累计帧数，用来区分"事件循环进得晚"与
// "定时器被延后"。全部用原子计数，frameSwapped 回调可能在非 GUI 线程。
// Timestamp forensics (run 49799918429's verdict input): the cppTimer
// setup instant, the exec-entry instant, the first frameSwapped instant
// and the cumulative frame count — telling "the event loop enters late"
// apart from "the timer is delayed". All atomic: the frameSwapped
// callback may run off the GUI thread.
static std::atomic<qint64> g_cpp_timer_set_ms{-1};
static std::atomic<qint64> g_cpp_timer_fired_ms{-1};
static std::atomic<qint64> g_exec_enter_ms{-1};
static std::atomic<qint64> g_first_frame_ms{-1};
static std::atomic<int> g_frame_count{0};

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

// startupTimer 是否已自发触发：WindowsSplitStartupTimer.qml 的
// onTriggered 只置 targetLoader.active = true，自身 running 保持 true；
// 但 QML Timer 非 repeat 时 onTriggered 后 running 自动转 false
// （Qt 文档 qml-qtqml-timer.html："when a non-repeating Timer is
// triggered ... running is set to false"）。故 running=false 且
// coreLoader.active=true 即"自发触发过"。判据取 running=false 单独一条，
// 与审查指定的判据一致。
// Whether startupTimer fired on its own: WindowsSplitStartupTimer.qml's
// onTriggered only sets targetLoader.active = true and leaves running true;
// but a non-repeating QML Timer turns running false after triggering (Qt
// docs qml-qtqml-timer.html: "when a non-repeating Timer is triggered ...
// running is set to false"). Hence running=false together with
// coreLoader.active=true means it fired. The criterion is running=false
// alone, matching the criterion the review specified.
static bool startup_timer_fired(QObject *root_object) {
    if (!root_object)
        return false;
    QObject *startup_timer =
        root_object->findChild<QObject *>(QStringLiteral("windowsSplitStartupTimer"));
    if (!startup_timer)
        return false;
    const QVariant running = startup_timer->property("running");
    return running.isValid() && !running.toBool();
}

// 读一次 ②/③ 的取值并按需手动补触发（④），返回是否已自发触发。
// Read ②/③'s values once and apply the manual re-trigger (④) as needed;
// returns whether startupTimer fired on its own.
static bool read_probe_values_and_maybe_trigger(QObject *root_object, bool manual) {
    if (!root_object)
        return false;
    const qint64 elapsed =
        g_probe_clock ? static_cast<long long>(g_probe_clock->elapsed()) : -1;
    QObject *qml_timer_object =
        root_object->findChild<QObject *>(QStringLiteral("probeQmlTimer"));
    if (qml_timer_object) {
        const QVariant fired = qml_timer_object->property("fired");
        std::printf("RUST_HOST_IOS probe=qmlTimer fired=%s elapsedMs=%lld\n",
                    fired.isValid() ? (fired.toBool() ? "true" : "false") : "INVALID",
                    elapsed);
    } else {
        std::printf("RUST_HOST_IOS probe=qmlTimer fired=MISSING\n");
    }
    QObject *anim_host =
        root_object->findChild<QObject *>(QStringLiteral("probeAnimHost"));
    if (anim_host) {
        const QVariant value = anim_host->property("v");
        std::printf("RUST_HOST_IOS probe=animation value=%s elapsedMs=%lld\n",
                    value.isValid() ? value.toString().toUtf8().constData() : "INVALID",
                    elapsed);
    } else {
        std::printf("RUST_HOST_IOS probe=animation value=MISSING\n");
    }
    const bool fired = startup_timer_fired(root_object);
    if (manual) {
        // ④ 手动补触发：与 startupTimer.onTriggered 的赋值同路径
        // （WindowsSplit.qml:66 的 active: false 是初始值非绑定，运行期
        // 赋值合法）。已自发触发时仍照打一行，供汇总对照。
        // ④ manual re-trigger: the same write as startupTimer.onTriggered
        // (WindowsSplit.qml:66's active: false is an initial value, not a
        // binding, so a runtime write is legal). It still prints a line
        // when startupTimer already fired, for the summary comparison.
        QObject *core_loader = root_object->findChild<QObject *>(
            QStringLiteral("windowsSplitCoreLoader"));
        if (core_loader) {
            core_loader->setProperty("active", true);
            std::printf(
                "RUST_HOST_IOS probe=manualTrigger result=SET elapsedMs=%lld "
                "startupTimerFired=%s\n",
                elapsed, fired ? "true" : "false");
        } else {
            std::printf("RUST_HOST_IOS probe=manualTrigger result=MISSING\n");
        }
    }
    std::fflush(stdout);
    return fired;
}

// 树/迁移链取证定义在 forensics.cpp（见下方声明处的说明）。
// The tree/migration-chain forensics are defined in forensics.cpp (see the
// declaration below).
void dump_tree_forensics(std::size_t root_address);

// 观察窗口结束：打印 observe 行（reason=fired|timeout、首帧与结束时刻、
// 帧数），做手动补触发（④），再走树取证与 finish 收尾。只执行一次
// （g_observe_done 已在调用点置位）。
// The observe window ended: print the observe line (reason=fired|timeout,
// the first-frame and end instants, the frame count), apply the manual
// re-trigger (④), then run the tree forensics and the finish sequence.
// Runs once (g_observe_done was set at the call site).
static void finish_observe(std::size_t root_address, int reason) {
    const qint64 end_ms = g_probe_clock ? g_probe_clock->elapsed() : -1;
    std::printf(
        "RUST_HOST_IOS observe reason=%s firstFrameMs=%lld endMs=%lld "
        "frames=%d\n",
        reason == 1 ? "fired" : "timeout",
        static_cast<long long>(g_first_frame_ms.load()),
        static_cast<long long>(end_ms), g_frame_count.load());
    std::fflush(stdout);
    QObject *root_object = root_object_of(root_address);
    // 手动补触发后给 900ms 让异步 component 与迁移完成，再做取证与收尾。
    // After the manual re-trigger, give 900 ms for the asynchronous
    // component and the migration, then run the forensics and finalize.
    QTimer::singleShot(900, [root_address, end_ms, reason, root_object](void) {
        read_probe_values_and_maybe_trigger(root_object, true);
        dump_tree_forensics(root_address);
        if (auto *win = qobject_cast<QQuickWindow *>(root_object)) {
            std::printf(
                "RUST_HOST_IOS probe=window sceneGraphInitialized=%d exposed=%d\n",
                win->isSceneGraphInitialized() ? 1 : 0,
                win->isExposed() ? 1 : 0);
        }
        std::printf(
            "RUST_HOST_IOS forensics=timestamps cppTimerSetMs=%lld "
            "cppTimerFiredMs=%lld execEnterMs=%lld firstFrameMs=%lld "
            "frameCount=%d observeReason=%s\n",
            static_cast<long long>(g_cpp_timer_set_ms.load()),
            static_cast<long long>(g_cpp_timer_fired_ms.load()),
            static_cast<long long>(g_exec_enter_ms.load()),
            static_cast<long long>(g_first_frame_ms.load()),
            g_frame_count.load(), reason == 1 ? "fired" : "timeout");
        std::printf("RUST_HOST_IOS forensics=done elapsedMs=%lld\n",
                    static_cast<long long>(end_ms));
        std::fflush(stdout);
        prism_ios_probe_finish();
        prism_ios_probe_quit();
    });
}

// 树/迁移链取证定义在 forensics.cpp（700 行硬上限拆分，见该文件头注释）；
// g_probe_clock 定义在本文件，forensics.cpp 经 extern 引用。
// The tree/migration-chain forensics are defined in forensics.cpp (the
// 700-line hard-limit split; see that file's header). g_probe_clock is
// defined here; forensics.cpp references it through extern.
void dump_tree_forensics(std::size_t root_address);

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

    // 3c) 时钟对照实验（run 49793541285 卡点=QML Timer 未触发；run
    // 49799918429 后 ②③ 改为属性读取，不再依赖 console.log 与
    // createQmlObject）。Qt 文档 qml-qtqml-timer.html："The Timer type is
    // synchronized with the animation timer."，动画时钟是否推进未验证。
    // 三项对照 + 一项手动补触发，产品代码一律不动：
    //   ① cppTimer：QTimer::singleShot(50) —— 事件循环里的普通定时器；
    //   ② qmlTimer：同引擎 setData 创建 Timer{50}（onTriggered 写自身
    //      fired 属性），1500ms 与 finish 时各读一次；
    //   ③ 动画时钟：同款 setData 创建 Item + NumberAnimation on v，
    //      1500ms 与 finish 时各读一次；
    //   ④ 手动补触发：finish 前 1 秒 setProperty("active", true) 置
    //      coreLoader，finish 时复查迁移三件套。
    // 判读：②fired=false、③v=0 而 ① 正常 → 动画时钟没推进（届时查
    // Qt 6.10.3 iOS 动画驱动源码再定修法）；① 也无 → 事件循环本身有
    // 问题；三项都有而 startupTimer 仍不触发 → 问题在别处。④单独判读
    // （run 49799918429 已成立：迁移逻辑本身是好的）。
    // 3c) clock comparison experiment (run 49793541285's verdict input:
    // the QML Timer never fired; after run 49799918429, ②③ read QML
    // properties instead of relying on console.log / createQmlObject).
    // Qt docs qml-qtqml-timer.html: "The Timer type is synchronized with
    // the animation timer." — whether the animation clock advances is
    // unverified. Three comparisons plus one manual re-trigger; no
    // product code is touched:
    //   ① cppTimer: QTimer::singleShot(50) — an ordinary event-loop timer;
    //   ② qmlTimer: a Timer{50} via setData on the same engine
    //   (onTriggered writes its own fired property), read at 1500 ms and
    //   at finish; ③ an animation clock: the same setData route creating
    //   an Item + NumberAnimation on v, read at 1500 ms and at finish;
    //   ④ manual re-trigger: set coreLoader's active one second before
    //   finish, then re-check the migration trio at finish.
    // Verdict: ②fired=false and ③v=0 while ① fires → the animation clock
    // stalls (then consult the Qt 6.10.3 iOS animation-driver sources
    // before fixing); ① missing too → the event loop itself is broken;
    // all three present while startupTimer still does not fire → the
    // problem lies elsewhere. ④ is read separately (run 49799918429
    // already established the migration logic itself is sound).
    QQmlEngine *probe_engine = qmlEngine(root_object_of(root));
    if (probe_engine) {
        // ① cppTimer：50ms 与 WindowsSplitStartupTimer.interval 同值。
        // 设定时刻记入原子取证（run 49799918429 的"进得晚还是延后"判据）。
        // ① cppTimer: 50 ms, matching WindowsSplitStartupTimer.interval.
        // The setup instant goes into the atomic forensics (run
        // 49799918429's "enters late vs delayed" verdict input).
        g_cpp_timer_set_ms.store(probe_clock.elapsed());
        QTimer::singleShot(50, [] {
            if (g_probe_clock)
                g_cpp_timer_fired_ms.store(g_probe_clock->elapsed());
            std::printf("RUST_HOST_IOS probe=cppTimer fired elapsedMs=%lld\n",
                        static_cast<long long>(
                            g_probe_clock ? g_probe_clock->elapsed() : -1));
            std::fflush(stdout);
        });

        // ② qmlTimer：同引擎 setData 创建（父对象=根窗口，随窗口销毁）。
        // run 49799918429：console.log 一行都没有——不依赖消息转发链路，
        // 改为 onTriggered 直接给自身 property bool fired 赋值，1500ms
        // 与 finish 时各用 property("fired") 读一次。setData 后的组件
        // 打印 status() 与 errors()（isError/错误列表），create() 结果
        // 非空与否也打印。
        // ② qmlTimer: created via setData on the same engine (parented to
        // the root window, destroyed with it). Run 49799918429: not one
        // console.log line appeared — instead of relying on the message
        // forwarding chain, onTriggered writes the object's own
        // property bool fired; read it back with property("fired") at
        // 1500 ms and at finish. After setData, print status() and
        // errors() (isError/error list), and whether create() returned
        // non-null.
        QQmlComponent qml_timer_component(probe_engine);
        qml_timer_component.setData(QByteArray(
            "import QtQuick\n"
            "Timer { objectName: \"probeQmlTimer\"\n"
            "  property bool fired: false\n"
            "  interval: 50; running: true\n"
            "  onTriggered: fired = true }\n"),
            QUrl(QStringLiteral("inline")));
        std::printf("RUST_HOST_IOS probe=qmlTimer isError=%d\n",
                    qml_timer_component.isError() ? 1 : 0);
        if (qml_timer_component.isError()) {
            const QList<QQmlError> errors = qml_timer_component.errors();
            std::printf("RUST_HOST_IOS probe=qmlTimer errors=%d\n",
                        static_cast<int>(errors.size()));
            for (const QQmlError &error : errors)
                std::printf("RUST_HOST_IOS probe=qmlTimer errorText=%s\n",
                            error.toString().toUtf8().constData());
        }
        std::fflush(stdout);
        QObject *qml_timer_object = qml_timer_component.create();
        std::printf("RUST_HOST_IOS probe=qmlTimer created=%s\n",
                    qml_timer_object ? "OK" : "NULL");
        std::fflush(stdout);
        if (qml_timer_object)
            qml_timer_object->setParent(root_object_of(root));

        // ③ 动画时钟：与 ② 同款 setData（createQmlObject 路径在 run
        // 49799918429 报 no-qt-builtin，弃用）。Item 的 v 属性由
        // NumberAnimation on v 驱动；1500ms 与 finish 时各读一次。
        // ③ animation clock: the same setData route as ② (the
        // createQmlObject path reported no-qt-builtin in run 49799918429
        // and is dropped). The Item's v property is driven by
        // NumberAnimation on v; read it at 1500 ms and at finish.
        QQmlComponent anim_component(probe_engine);
        anim_component.setData(QByteArray(
            "import QtQuick\n"
            "Item { objectName: \"probeAnimHost\"\n"
            "  property real v: 0\n"
            "  NumberAnimation on v { from: 0; to: 1; duration: 200; running: true }\n"
            "}\n"),
            QUrl(QStringLiteral("inline")));
        std::printf("RUST_HOST_IOS probe=animation isError=%d\n",
                    anim_component.isError() ? 1 : 0);
        if (anim_component.isError()) {
            const QList<QQmlError> errors = anim_component.errors();
            std::printf("RUST_HOST_IOS probe=animation errors=%d\n",
                        static_cast<int>(errors.size()));
            for (const QQmlError &error : errors)
                std::printf("RUST_HOST_IOS probe=animation errorText=%s\n",
                            error.toString().toUtf8().constData());
        }
        std::fflush(stdout);
        QObject *anim_host = anim_component.create();
        std::printf("RUST_HOST_IOS probe=animation created=%s\n",
                    anim_host ? "OK" : "NULL");
        std::fflush(stdout);
        if (anim_host)
            anim_host->setParent(root_object_of(root));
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
                             // 首帧时刻与累计帧数（原子；finish 时打印）。
                             // First-frame instant and cumulative frame
                             // count (atomic; printed at finish).
                             const int count = ++g_frame_count;
                             if (count == 1) {
                                 if (g_probe_clock)
                                     g_first_frame_ms.store(g_probe_clock->elapsed());
                                 // 观察窗口从首帧起算（审查要求）。
                                 // The observe window starts at the first
                                 // frame (the review's requirement).
                                 if (g_observe_arm)
                                     g_observe_arm();
                             }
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

    // 3d/5) 观察窗口按条件结束（审查要求，run 49834321391 的混杂因素
    // 修正）：从首帧开始算，等到 startupTimer 自发触发
    // （windowsSplitStartupTimer 的 running 转 false）或首帧后满
    // kObserveMaxMs(8000)，两者先到为准；随后做手动补触发（④）与
    // finish 取证。固定 1500/2500ms 在慢 runner 上会让 basic 那类
    // "首帧晚、观察短"的启动被误判为失败。
    // 3d/5) the observe window ends on a condition (the review's request,
    // the confound from run 49834321391): from the first frame, wait for
    // startupTimer to fire on its own (windowsSplitStartupTimer's running
    // turning false) or for kObserveMaxMs (8000) after the first frame,
    // whichever comes first; then the manual re-trigger (④) and the finish
    // forensics. A fixed 1500/2500 ms window made late-first-frame runs
    // (the basic kind) look like failures on a slow runner.
    // 首帧后 200ms 轮询 startupTimer 是否自发触发（每 200ms 一次），
    // 并在首帧后 kObserveMaxMs 处兜底超时。两个排程都只在首帧后排一次。
    // Poll whether startupTimer fired every 200 ms after the first frame,
    // with a kObserveMaxMs backstop. Both schedules are armed once, from
    // the first frame.
    g_observe_arm = [root](void) {
        if (g_observe_scheduled.exchange(true))
            return;
        QTimer::singleShot(kObserveMaxMs, [root](void) {
            if (g_observe_done.exchange(true))
                return;
            finish_observe(root, 2);
        });
        // 递归用 shared_ptr 自捕获：std::function 的自引用捕获在初始化
        // 完成前不可见（g++ 实测 'poll' is not captured）。
        // Recursion captures itself through a shared_ptr: a std::function
        // capturing itself is not visible before initialization completes
        // (g++ reports 'poll' is not captured).
        auto poll = std::make_shared<std::function<void(int)>>();
        *poll = [root, poll](int tick) {
            QTimer::singleShot(200, [root, poll, tick](void) {
                if (g_observe_done.load())
                    return;
                if (startup_timer_fired(root_object_of(root))) {
                    if (g_observe_done.exchange(true))
                        return;
                    finish_observe(root, 1);
                    return;
                }
                (*poll)(tick + 1);
            });
        };
        (*poll)(0);
    };

    // Rust 侧 App::exec 即 QApplication::exec；退出码经 C 桥回传。
    // 进入 exec 前记录时刻（run 49799918429 的"进得晚还是延后"判据）。
    // The Rust-side App::exec IS QApplication::exec; the exit code crosses
    // the C bridge. Record the exec-entry instant (run 49799918429's
    // "enters late vs delayed" verdict input).
    if (g_probe_clock)
        g_exec_enter_ms.store(g_probe_clock->elapsed());
    const int code = static_cast<int>(prism_ios_probe_exec());
    std::fflush(stdout);
    return code;
}