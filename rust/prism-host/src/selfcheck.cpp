// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"
#include "selfcheck_state.h"
#include "selfcheck_ui.h"
#include "selfcheck_attachment.h"

#include "prism/App.h"
#include "prism/Window.h"
#include "prism/Theme.h"

#include <QApplication>
#include <QCoreApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFile>
#include <QGuiApplication>
#include <QImage>
#include <QJSValue>
#include <QMetaObject>
#include <QPointer>
#include <QPixmap>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QScreen>
#include <QSet>
#include <QSysInfo>
#include <QTimer>
#include <QtGlobal>

#include <cstdio>
#include <iterator>

#if defined(Q_OS_WIN)
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#endif
// ==================== R1 self-check R1 自检 ====================

namespace {

// Context objects prism::registerTypes must inject (cpp/src/Registry.cpp).
// prism::registerTypes 必须注入的 context 对象（见 cpp/src/Registry.cpp）。
const char *const kContextObjects[] = {
    "ThemeManager", "ConfigManager", "ShadowManager", "MicaManager",
    "NativeWindow", "ClipboardHelper", "WindowHelper", "AcrylicHelper",
    "QRCodeGenerator", "ScreenEyedropperManager", "PlatformInfo",
};

constexpr int kSettleAfterFirstFrameMs = 1500;
constexpr int kSettleAfterClickMs = 300;
// Delay between issuing the allowed close and sampling its outcome, then the
// budget the sampling itself may spend waiting for the visibility change (see
// waitForWindowHidden). The macOS runner once sampled 1.6s after the allowed
// close and still read visible=1; 4s keeps a genuinely stuck close a failure
// instead of an ordinary one.
// 放行关闭到采样其结果之间的间隔，以及采样本身等待可见性变化的预算
// （见 waitForWindowHidden）。macOS runner 曾在放行后 1.6s 采样仍读到 visible=1；
// 4s 仍能真正把卡死的关闭判为失败而不会把偶发当常态。
constexpr int kSettleAfterCloseMs = 800;
constexpr int kCloseWaitBudgetMs = 4000;
constexpr int kProbeTimeoutMs = 20000;
constexpr int kPixelSampleStep = 8;
constexpr int kMinDistinctColors = 32;

const char *const kProbeWindowIcon =
    "qrc:/qt/qml/PrismQML/controls/icons/fluent/Settings.svg";
const char *const kProbeAppIcon =
    "qrc:/qt/qml/PrismQML/controls/icons/fluent/Apps.svg";

struct ProbeState {
    QQuickWindow *window = nullptr;
    QObject *backend = nullptr;
    QQmlContext *context = nullptr;
    QString artifactDir;
    // Model page adds one navigation row; skipped model checks expect 4.
    // 模型页贡献一行导航；跳过模型检查时预期 4 行。
    int expectedNavRows = 4;
    int failures = 0;
};

void check(ProbeState &state, const char *name, bool ok, const QString &detail);
QQuickItem *findItem(QQuickItem *root, const QString &name);

void settleEvents() {
    QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
}

// Pump the event loop until the window reports invisible, within a wall-clock
// budget. The accepted close only reaches QWindowPrivate::setVisible() after the
// QML collapse transition finished, the frame waiter armed and disarmed and
// WindowsCoreCloseLifecycle.completeAcceptedClose() called host.close(), and the
// duration of that chain depends on rendered frames, so no fixed settle interval
// can be the condition. QPointer guards against the close deleting the window.
// 泵事件循环直到窗口报告不可见，受墙钟预算约束。已接受的关闭要等收紧过渡收尾、
// 帧等待器布防与解除、以及 completeAcceptedClose() 调用 host.close() 之后才会走到
// QWindowPrivate::setVisible()；这条链的长度取决于真实渲染帧数，因此固定间隔不能当条件。
// QPointer 防止关闭删除窗口后继续解引用。
void waitForWindowHidden(const QPointer<QQuickWindow> &guarded, int budgetMs) {
    QElapsedTimer clock;
    clock.start();
    while (guarded && guarded->isVisible() && clock.elapsed() < budgetMs)
        QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
}

// Verify the example's Window feature calls reached the QML root.
// 验证示例调用的 Window 特性确实到达 QML 根对象。
void checkWindowFeatures(ProbeState &state, prism::App &app,
                         prism::Window &window) {
    QObject *root = window.rootObject();
    check(state, "window root object", root != nullptr,
          root ? QString::fromLatin1(root->metaObject()->className())
               : QStringLiteral("missing"));
    if (!root)
        return;

    check(state, "app icon set",
          app.applicationIcon() == QString::fromLatin1(kProbeAppIcon),
          QStringLiteral("icon=%1").arg(app.applicationIcon()));
    check(state, "window icon set",
          root->property("windowIcon").toString() ==
              QString::fromLatin1(kProbeWindowIcon),
          root->property("windowIcon").toString());
    check(state, "window icon colored",
          root->property("windowIconColored").toBool(),
          QStringLiteral("colored=%1")
              .arg(root->property("windowIconColored").toBool()));
    check(state, "caption action visible",
          root->property("captionActionVisible").toBool(),
          QStringLiteral("visible=%1")
              .arg(root->property("captionActionVisible").toBool()));
    check(state, "caption action icon",
          root->property("captionActionIcon").toString() ==
              QStringLiteral("Settings"),
          root->property("captionActionIcon").toString());

    const QJSValue navItems = root->property("navigationItems").value<QJSValue>();
    const int navCount = navItems.property("length").toInt();
    check(state, "navigation rows include group and child",
          navCount == state.expectedNavRows,
          QStringLiteral("rows=%1 expected=%2")
              .arg(navCount).arg(state.expectedNavRows));

    window.clearCaptionAction();
    settleEvents();
    check(state, "caption action cleared visible",
          !root->property("captionActionVisible").toBool(),
          QStringLiteral("visible=%1")
              .arg(root->property("captionActionVisible").toBool()));
    check(state, "caption action cleared icon",
          root->property("captionActionIcon").toString().isEmpty(),
          root->property("captionActionIcon").toString());
}

// Verify theme/skin/accent/reduce-motion setters through prism and QML.
// 通过 prism 与 QML 验证主题/皮肤/强调色/减少动效 setter。
void checkTheme(ProbeState &state, prism::App &app) {
    Q_UNUSED(app);
    auto *themeManager = qvariant_cast<QObject *>(
        state.context->contextProperty(QStringLiteral("ThemeManager")));
    check(state, "theme manager object", themeManager != nullptr,
          themeManager ? QString::fromLatin1(themeManager->metaObject()->className())
                       : QStringLiteral("missing"));
    if (!themeManager)
        return;

    const prism::Theme originalTheme = prism::getTheme();
    const prism::Skin originalSkin = prism::getSkin();
    const QString originalAccent = prism::getAccentColor();
    const bool originalReduceMotion = prism::isReduceMotion();

    const prism::Theme nextTheme = originalTheme == prism::Theme::Dark
                                       ? prism::Theme::Light
                                       : prism::Theme::Dark;
    prism::setTheme(nextTheme);
    settleEvents();
    check(state, "theme set/get", prism::getTheme() == nextTheme,
          QStringLiteral("value=%1").arg(int(prism::getTheme())));
    check(state, "theme reaches QML",
          themeManager->property("isDark").toBool() ==
              (nextTheme == prism::Theme::Dark),
          QStringLiteral("isDark=%1")
              .arg(themeManager->property("isDark").toBool()));
    prism::setTheme(originalTheme);
    settleEvents();
    check(state, "theme restored", prism::getTheme() == originalTheme,
          QStringLiteral("value=%1").arg(int(prism::getTheme())));

    const prism::Skin nextSkin = originalSkin == prism::Skin::Fluent
                                     ? prism::Skin::Neobrutalism
                                     : prism::Skin::Fluent;
    prism::setSkin(nextSkin);
    settleEvents();
    check(state, "skin set/get", prism::getSkin() == nextSkin,
          QStringLiteral("value=%1").arg(int(prism::getSkin())));
    check(state, "skin reaches QML",
          themeManager->property("skin").toString() ==
              prism::skinToString(nextSkin),
          themeManager->property("skin").toString());
    prism::setSkin(originalSkin);
    settleEvents();
    check(state, "skin restored", prism::getSkin() == originalSkin,
          QStringLiteral("value=%1").arg(int(prism::getSkin())));

    // Run the accent check under the original skin so Enums.accentColor is
    // the raw ThemeManager accent, not a skin-specific override.
    // 在原始皮肤下检查 accent，确保 Enums.accentColor 是 ThemeManager 的
    // 原始强调色，而不是皮肤覆盖值。
    const QString nextAccent =
        originalAccent.compare(QStringLiteral("#22cc88"), Qt::CaseInsensitive) == 0
            ? QStringLiteral("#0e5a9c")
            : QStringLiteral("#22cc88");
    prism::setAccentColor(nextAccent);
    settleEvents();
    const QColor expectedAccent(nextAccent);
    check(state, "accent set/get",
          prism::getAccentColor().compare(nextAccent, Qt::CaseInsensitive) == 0,
          prism::getAccentColor());
    check(state, "accent reaches ThemeManager",
          QColor(themeManager->property("accentColor").toString()) ==
              expectedAccent,
          themeManager->property("accentColor").toString());
    QQuickItem *swatch =
        findItem(state.window->contentItem(), QStringLiteral("probeAccentSwatch"));
    check(state, "accent reaches Enums binding",
          swatch && swatch->property("color").value<QColor>() == expectedAccent,
          swatch ? swatch->property("color").value<QColor>().name()
                 : QStringLiteral("swatch missing"));
    prism::setAccentColor(originalAccent);
    settleEvents();
    check(state, "accent restored",
          prism::getAccentColor().compare(originalAccent,
                                          Qt::CaseInsensitive) == 0,
          prism::getAccentColor());

    const bool nextReduceMotion = !originalReduceMotion;
    prism::setReduceMotion(nextReduceMotion);
    settleEvents();
    check(state, "reduce motion set/get",
          prism::isReduceMotion() == nextReduceMotion,
          QStringLiteral("value=%1").arg(prism::isReduceMotion()));
    check(state, "reduce motion reaches QML",
          themeManager->property("reduceMotion").toBool() == nextReduceMotion,
          QStringLiteral("value=%1")
              .arg(themeManager->property("reduceMotion").toBool()));
    prism::setReduceMotion(originalReduceMotion);
    settleEvents();
    check(state, "reduce motion restored",
          prism::isReduceMotion() == originalReduceMotion,
          QStringLiteral("value=%1").arg(prism::isReduceMotion()));
}

// Verify navigation history and goBack after the second page is shown. 第二页显示后验证导航历史与 goBack。
void checkWindowState(ProbeState &state, prism::Window &window,
                      int secondIndex) {
    QObject *root = window.rootObject();
    check(state, "current index after navigate",
          root && root->property("currentIndex").toInt() == secondIndex,
          root ? QStringLiteral("index=%1 expected=%2")
                     .arg(root->property("currentIndex").toInt())
                     .arg(secondIndex)
               : QStringLiteral("root missing"));
    check(state, "can go back after navigate", window.canGoBack(),
          QStringLiteral("canGoBack=%1").arg(window.canGoBack()));
    check(state, "has previous page after navigate",
          window.hasPreviousPage(),
          QStringLiteral("hasPreviousPage=%1").arg(window.hasPreviousPage()));

    const bool wentBack = window.goBack();
    settleEvents();
    check(state, "go back returns true", wentBack,
          QStringLiteral("returned=%1").arg(wentBack));
    check(state, "current index after go back",
          root && root->property("currentIndex").toInt() == 0,
          root ? QStringLiteral("index=%1")
                     .arg(root->property("currentIndex").toInt())
               : QStringLiteral("root missing"));
    check(state, "cannot go back at root", !window.canGoBack(),
          QStringLiteral("canGoBack=%1").arg(window.canGoBack()));
}

// Trigger the registered callbacks and verify they were reached. 触发已注册的回调并验证确实到达。
void checkCallbacks(ProbeState &state, prism::App &app,
                    prism::Window &window, int secondIndex) {
    QObject *root = window.rootObject();
    check(state, "callback root object", root != nullptr,
          root ? QString::fromLatin1(root->metaObject()->className())
               : QStringLiteral("missing"));
    if (!root)
        return;

    QMetaObject::invokeMethod(root, "bottomItemClicked", Q_ARG(int, 0));
    settleEvents();
    check(state, "bottom callback invoked", g_bottomHits == 1,
          QStringLiteral("hits=%1").arg(g_bottomHits));

    QMetaObject::invokeMethod(root, "captionActionTriggered");
    settleEvents();
    check(state, "caption callback invoked", g_captionHits == 1,
          QStringLiteral("hits=%1").arg(g_captionHits));
    check(state, "callback panic contained", g_captionHits == 1,
          QStringLiteral("process alive after panic; hits=%1")
              .arg(g_captionHits));

    // Navigate through the real NavigationBar signal so the QML
    // currentPageChanged signal, and with it the host callback, fires.
    // 通过真实的 NavigationBar 信号切页，使 QML currentPageChanged 与宿主回调触发。
    QQuickItem *navigationBar =
        findItem(state.window->contentItem(), QStringLiteral("navigationBar"));
    check(state, "navigation bar present", navigationBar != nullptr,
          navigationBar ? navigationBar->objectName()
                        : QStringLiteral("missing"));
    const int pageHitsBefore = g_currentPageHits;
    const bool navEmitted = navigationBar &&
        QMetaObject::invokeMethod(navigationBar, "itemClicked",
                                  Q_ARG(int, secondIndex));
    settleEvents();
    check(state, "current page callback invoked",
          navEmitted && g_currentPageHits == pageHitsBefore + 1,
          QStringLiteral("emitted=%1 hits=%2 before=%3")
              .arg(navEmitted).arg(g_currentPageHits).arg(pageHitsBefore));
    check(state, "current page callback index",
          g_currentPageIndex == secondIndex,
          QStringLiteral("index=%1 expected=%2")
              .arg(g_currentPageIndex).arg(secondIndex));

    QMetaObject::invokeMethod(app.qapp(), "applicationStateChanged",
                              Q_ARG(Qt::ApplicationState,
                                    Qt::ApplicationSuspended));
    settleEvents();
    QMetaObject::invokeMethod(app.qapp(), "applicationStateChanged",
                              Q_ARG(Qt::ApplicationState, Qt::ApplicationActive));
    settleEvents();
    check(state, "pause callback invoked", g_pauseHits > 0,
          QStringLiteral("hits=%1").arg(g_pauseHits));
    check(state, "resume callback invoked", g_resumeHits > 0,
          QStringLiteral("hits=%1").arg(g_resumeHits));
}

// First close request panics and must fail closed; the second is ignored;
// the third is allowed.
// 第一次关闭请求 panic 必须 fail-closed；第二次被取消；第三次放行。
void checkClosing(ProbeState &state, prism::Window &window,
                  const QPointer<QQuickWindow> &guarded) {
    QObject *root = window.rootObject();
    check(state, "closing root object", root != nullptr,
          root ? QString::fromLatin1(root->metaObject()->className())
               : QStringLiteral("missing"));
    if (!root)
        return;

    // requestClose() only starts an accepted close when closeRequestAccepted
    // stays true, so the property is the decision itself; visibility alone
    // would still read true while the close animation runs.
    // requestClose() 仅在 closeRequestAccepted 保持 true 时开始已接受的关闭，
    // 该属性就是关闭决定本身；只看可见性在收尾动画期间仍会读到 true。
    QMetaObject::invokeMethod(root, "requestClose");
    settleEvents();
    const bool panicRefused = !root->property("closeRequestAccepted").toBool();
    check(state, "closing panic fails closed",
          g_closingIgnoreHits == 1 && panicRefused && guarded && guarded->isVisible(),
          guarded ? QStringLiteral("hits=%1 accepted=%2 visible=%3")
                        .arg(g_closingIgnoreHits)
                        .arg(!panicRefused)
                        .arg(guarded->isVisible())
                  : QStringLiteral("window deleted"));

    QMetaObject::invokeMethod(root, "requestClose");
    settleEvents();
    check(state, "closing ignore invoked", g_closingIgnoreHits == 2,
          QStringLiteral("hits=%1").arg(g_closingIgnoreHits));
    check(state, "window visible after ignore", guarded && guarded->isVisible(),
          guarded ? QStringLiteral("visible=%1").arg(guarded->isVisible())
                  : QStringLiteral("window deleted"));

    QMetaObject::invokeMethod(root, "requestClose");
    settleEvents();
    check(state, "closing allow invoked", g_closingAllowHits == 1,
          QStringLiteral("hits=%1").arg(g_closingAllowHits));
}

// Reports how long the allowed close actually took before sampling visibility,
// so a slow macOS close stays visible in the log instead of only as a failure.
// The clock starts when the allowed close is issued, not here.
// 报告放行关闭到采样可见性之间的真实耗时，让 macOS 上的慢关闭留在日志里而不是只表现为失败。
// 计时从放行关闭那一刻启动, 不是在这里。
void checkClosingAfterAllow(ProbeState &state,
                            const QPointer<QQuickWindow> &guarded,
                            const QElapsedTimer &allowClock) {
    waitForWindowHidden(guarded, kCloseWaitBudgetMs);
    const qint64 elapsedMs = allowClock.isValid() ? allowClock.elapsed() : -1;
    const bool closed = !guarded || !guarded->isVisible();
    check(state, "window closed after allow", closed,
          guarded ? QStringLiteral("visible=%1 waited=%2ms")
                         .arg(guarded->isVisible()).arg(elapsedMs)
                  : QStringLiteral("window deleted waited=%1ms").arg(elapsedMs));
}

void check(ProbeState &state, const char *name, bool ok, const QString &detail) {
    if (!ok)
        ++state.failures;
    std::printf("CHECK %-28s %s  %s\n", name, ok ? "PASS" : "FAIL",
                detail.toLocal8Bit().constData());
    std::fflush(stdout);
}

QQuickItem *findItem(QQuickItem *root, const QString &name) {
    if (!root)
        return nullptr;
    if (root->objectName() == name)
        return root;
    const auto children = root->childItems();
    for (QQuickItem *child : children) {
        if (QQuickItem *hit = findItem(child, name))
            return hit;
    }
    return nullptr;
}

int distinctColors(const QImage &image) {
    QSet<QRgb> colors;
    for (int y = 0; y < image.height(); y += kPixelSampleStep) {
        for (int x = 0; x < image.width(); x += kPixelSampleStep)
            colors.insert(image.pixel(x, y));
    }
    return colors.size();
}

// A background process cannot take foreground activation, so the probe pins
// itself topmost (no activation needed) before grabbing the screen.
// 后台进程拿不到前台激活权，探针在抓屏前把自己置顶（无需激活）。
void pinProbeTopmost(QQuickWindow *window) {
#if defined(Q_OS_WIN)
    ::SetWindowPos(reinterpret_cast<HWND>(window->winId()), HWND_TOPMOST, 0, 0, 0, 0,
                   SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
#else
    Q_UNUSED(window);
#endif
}

bool inheritsQmlType(const QObject *object, const char *typeName) {
    const QByteArray prefix = QByteArray(typeName) + "_QML";
    for (const QMetaObject *meta = object ? object->metaObject() : nullptr; meta;
         meta = meta->superClass()) {
        const QByteArray name(meta->className());
        if (name == typeName || name.startsWith(prefix))
            return true;
    }
    return false;
}

// Phase 1: host wiring, backend, static resources, Windows shell. 阶段 1：宿主装配。
void checkWiring(ProbeState &state) {
    for (const char *name : kContextObjects) {
        QObject *object = qvariant_cast<QObject *>(
            state.context->contextProperty(QString::fromLatin1(name)));
        check(state, name, object != nullptr,
              object ? QString::fromLatin1(object->metaObject()->className())
                     : QStringLiteral("missing"));
    }

    const bool resourceLinked = QFile::exists(QStringLiteral(":/qt/qml/PrismQML/qmldir"));
    check(state, "embedded qrc resource", resourceLinked,
          QStringLiteral(":/qt/qml/PrismQML/qmldir"));

    const bool expectedAsync = !(QSysInfo::productType() == QLatin1String("windows") &&
                                 QLatin1String(qVersion()) == QLatin1String("6.11.1"));
    const QVariant asyncFlag =
        state.context->contextProperty(QStringLiteral("PrismQmlAsynchronousPageLoaderEnabled"));
    check(state, "async page loader flag", asyncFlag.toBool() == expectedAsync,
          QStringLiteral("value=%1 expected=%2 qt=%3 platform=%4")
              .arg(asyncFlag.toBool()).arg(expectedAsync)
              .arg(QLatin1String(qVersion())).arg(QSysInfo::productType()));

    QSGRendererInterface *renderer = state.window->rendererInterface();
    const int graphicsApi = renderer ? int(renderer->graphicsApi()) : -1;
#ifdef Q_OS_WIN
    check(state, "graphics api Direct3D11",
          graphicsApi == int(QSGRendererInterface::Direct3D11),
          QStringLiteral("api=%1").arg(graphicsApi));
#else
    // Other platforms use the Qt default backend (cpp/src/App.cpp); the
    // helper prints the informational line. 其他平台用 Qt 默认后端
    // (cpp/src/App.cpp), 信息行由 helper 打印。
    prism_host_print_graphics_backend_info(graphicsApi);
#endif

    check(state, "root is WindowsCore", inheritsQmlType(state.window, "WindowsCore"),
          QString::fromLatin1(state.window->metaObject()->className()));

    QQuickItem *label = findItem(state.window->contentItem(), QStringLiteral("probeHostLabel"));
    check(state, "QML reads Rust property",
          label && label->property("text").toString().contains(QLatin1String("rust")),
          label ? label->property("text").toString() : QStringLiteral("label missing"));

    QQuickItem *button = findItem(state.window->contentItem(), QStringLiteral("probeButton"));
    const bool emitted = button && QMetaObject::invokeMethod(button, "clicked");
    check(state, "emit Fluent.Button clicked", emitted,
          button ? QString::fromLatin1(button->metaObject()->className())
                 : QStringLiteral("button missing"));
}

// Phase 2: QML -> Rust invokable result and navigation. 阶段 2：invokable 结果与导航。
void checkInvokable(ProbeState &state) {
    const int clicks = state.backend->property("clicks").toInt();
    QQuickItem *label = findItem(state.window->contentItem(), QStringLiteral("probeClicksLabel"));
    const QString text = label ? label->property("text").toString() : QString();
    check(state, "Rust invokable + notify", clicks == 1 && text.endsWith(QLatin1String("1")),
          QStringLiteral("clicks=%1 label=\"%2\"").arg(clicks).arg(text));
}

// Phase 3: second page, screen pixels, warning count. 阶段 3：第二页、屏幕像素、告警数。
void checkFinalFrame(ProbeState &state) {
    QQuickItem *second = findItem(state.window->contentItem(), QStringLiteral("probeSecondPage"));
    check(state, "navigate to page 1", second && second->isVisible(),
          second ? QStringLiteral("visible=%1").arg(second->isVisible())
                 : QStringLiteral("page missing"));

    // Scene readback proves the rendered frame is not blank. 场景回读证明渲染帧不是空白。
    const QImage scene = state.window->grabWindow();
    const QString scenePath =
        QDir(state.artifactDir).filePath(QStringLiteral("scene.png"));
    const bool sceneSaved = !scene.isNull() && scene.save(scenePath);
    const int sceneColors = sceneSaved ? distinctColors(scene) : 0;
    check(state, "scene grab non-blank", sceneSaved && sceneColors >= kMinDistinctColors,
          QStringLiteral("colors=%1 file=%2").arg(sceneColors).arg(scenePath));

    // CI runners may have no reliable foreground desktop; these two checks are
    // screen-pixel based and can be opted out without weakening the rest.
    // CI runner 可能没有可靠的前台桌面；这两项基于屏幕像素，可单独跳过而不削弱其余检查。
    if (qEnvironmentVariableIsSet("PRISM_HOST_SELFCHECK_SKIP_PIXELS")) {
        for (const char *name : {"window on top at center", "screen grab non-blank"})
            std::printf("CHECK %-28s SKIP  PRISM_HOST_SELFCHECK_SKIP_PIXELS\n", name);
        return;
    }

    // A screen grab only counts when the probe window really owns those pixels.
    // 只有探针窗口确实占据那片屏幕像素时，屏幕抓图才算数。
#ifdef Q_OS_WIN
    // Hit-test the center in physical pixels (Qt geometry is logical).
    const QRect windowRect = state.window->geometry();
    const HWND hwnd = reinterpret_cast<HWND>(state.window->winId());
    QString hitDetail;
    bool onTop = false;
    RECT rect{};
    if (::GetWindowRect(hwnd, &rect)) {
        const POINT center{(rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2};
        const HWND hit = ::WindowFromPoint(center);
        const HWND root = hit ? ::GetAncestor(hit, GA_ROOT) : nullptr;
        wchar_t title[128] = {};
        if (root && root != hwnd)
            ::GetWindowTextW(root, title, int(std::size(title)));
        onTop = root == hwnd;
        hitDetail = QStringLiteral("physical center=%1,%2 hitIsProbe=%3%4")
                        .arg(center.x).arg(center.y).arg(onTop)
                        .arg(onTop ? QString() :
                            QStringLiteral(" coveredBy=\"%1\"")
                                .arg(QString::fromWCharArray(title)));
    } else {
        hitDetail = QStringLiteral("GetWindowRect failed");
    }
    check(state, "window on top at center", onTop, hitDetail);
    QScreen *screen = state.window->screen();
    const QRect screenRect = screen ? screen->geometry() : QRect();
    const QPixmap shot = (screen && onTop)
        ? screen->grabWindow(0, windowRect.x() - screenRect.x(), windowRect.y() - screenRect.y(),
                             windowRect.width(), windowRect.height())
        : QPixmap();
    const QString shotPath =
        QDir(state.artifactDir).filePath(QStringLiteral("screen.png"));
    const bool saved = !shot.isNull() && shot.save(shotPath);
    const int colors = saved ? distinctColors(shot.toImage()) : 0;
    check(state, "screen grab non-blank", saved && colors >= kMinDistinctColors,
          onTop ? QStringLiteral("colors=%1 file=%2").arg(colors).arg(shotPath)
                : QStringLiteral("skipped: another window covers the probe"));
#endif
}

}  // namespace

int prism_host_run_selfcheck(prism::App &app, prism::Window &window,
                             int secondIndex, int modelIndex,
                             const QString &artifactDir,
                             const QString &backendName,
                             bool secondAppRejected) {
    prism_host_set_warning_log_dir(artifactDir);
    prism_host_install_message_handler();
    // Closing the probe window must not end the event loop before the final
    // visibility check runs.
    // 关闭探针窗口不能让事件循环在最终可见性检查前结束。
    QGuiApplication::setQuitOnLastWindowClosed(false);
    prism_host_reset_callback_counters();

    ProbeState state;
    state.artifactDir = artifactDir;
    state.expectedNavRows = modelIndex >= 0 ? 5 : 4;

    // Every timer and connection below uses this object as its context. It is
    // destroyed when this function returns, so a probe that exits through the
    // timeout path can never fire a callback that captures the stack state.
    // 下面所有定时器与连接都以本对象为上下文；函数返回时它被销毁，因此经超时
    // 路径退出的探针不会再触发捕获栈上 state 的回调。
    QObject probeContext;

    // Before show() the window has no QML root yet.
    // show() 之前窗口还没有 QML 根对象。
    check(state, "window invalid before show", !window.isValid(),
          QStringLiteral("valid=%1").arg(window.isValid()));
    window.show();

    state.window = qobject_cast<QQuickWindow *>(window.rootObject());
    state.context = app.engine()->rootContext();
    state.backend = qvariant_cast<QObject *>(
        state.context->contextProperty(backendName));

    if (!state.window) {
        std::printf("HOST_SELFCHECK_FAIL window root is not a QQuickWindow\n");
        return 2;
    }
    if (!state.backend) {
        std::printf("HOST_SELFCHECK_FAIL backend context property missing\n");
        return 2;
    }

    check(state, "window valid after show", window.isValid(),
          QStringLiteral("valid=%1").arg(window.isValid()));
    check(state, "second App::new rejected", secondAppRejected,
          QStringLiteral("rejected=%1").arg(secondAppRejected));

    bool finished = false;
    QObject::connect(state.window, &QQuickWindow::frameSwapped, &probeContext, [&]() {
        QTimer::singleShot(kSettleAfterFirstFrameMs, &probeContext, [&]() {
            checkWiring(state);
            checkWindowFeatures(state, app, window);
            checkTheme(state, app);
            checkCallbacks(state, app, window, secondIndex);
            QTimer::singleShot(kSettleAfterClickMs, &probeContext, [&]() {
                checkInvokable(state);
#ifdef Q_OS_WIN
                // Window-outside notifications depend on native attachment.
                // 窗口外通知依赖原生附着, 仅 Windows 宿主覆盖。
                state.failures += run_window_outside_notification_checks(
                    state.window, state.artifactDir);
#else
                std::printf("CHECK %-28s SKIP  native attachment is Win32 only\n",
                            "window outside notification");
#endif
                // Programmatic navigation must reach the host callback exactly
                // once, like Python's setCurrentIndex() -> currentIndexChanged,
                // and must not double-dispatch through the QML signal path.
                // 编程式导航必须与 Python setCurrentIndex() -> currentIndexChanged
                // 一致地送达宿主回调, 且恰好一次, 不得经 QML 信号路径重复分发。
                const int programmaticHitsBefore = g_currentPageHits;
                window.navigateTo(secondIndex);
                pinProbeTopmost(state.window);
                QTimer::singleShot(kSettleAfterFirstFrameMs, &probeContext,
                                   [&, programmaticHitsBefore]() {
                    check(state, "programmatic navigateTo current page callback",
                          g_currentPageHits == programmaticHitsBefore + 1,
                          QStringLiteral("hits=%1 before=%2")
                              .arg(g_currentPageHits)
                              .arg(programmaticHitsBefore));
                    check(state, "programmatic navigateTo current page index",
                          g_currentPageIndex == secondIndex,
                          QStringLiteral("index=%1 expected=%2")
                              .arg(g_currentPageIndex).arg(secondIndex));
                    checkFinalFrame(state);
                    checkWindowState(state, window, secondIndex);
                    state.failures +=
                        run_ui_checks(state.window, state.artifactDir);
                    auto finishWindowChecks = [&]() {
                        check(state, "no device lost", g_deviceLostCount.load() == 0,
                              QStringLiteral("deviceLost=%1").arg(g_deviceLostCount.load()));
                        // Check warnings before closing; window destruction
                        // after the close is out of scope. 关闭后窗口销毁不在范围内。
                        check(state, "no Qt/QML warnings", g_warningCount.load() == 0,
                              QStringLiteral("warnings=%1").arg(g_warningCount.load()));
                        QPointer<QQuickWindow> guarded(state.window);
                        checkClosing(state, window, guarded);
                        QElapsedTimer allowClock;
                        allowClock.start();
                        QTimer::singleShot(kSettleAfterCloseMs, &probeContext,
                                           [&, guarded, allowClock]() {
                            checkClosingAfterAllow(state, guarded, allowClock);
                            // Phase-0 attribution: final count + raw warning
                            // text. 阶段 0 归因：打印计数与告警原文。
                            const int closingWarnings = g_warningCount.load();
                            check(state, "closing phase warnings", closingWarnings == 0,
                                  QStringLiteral("warnings=%1").arg(closingWarnings));
                            if (closingWarnings != 0)
                                prism_host_dump_warning_log(state.artifactDir, closingWarnings);
                            finished = true;
                            QCoreApplication::quit();
                        });
                    };
                    if (modelIndex >= 0) {
                        // 导航到模型页，等 QML 创建委托后再检查。
                        // Navigate to the model page and let QML create its
                        // delegates before checking them.
                        // 导航到模型页，等 QML 创建委托后再检查。
                        window.navigateTo(modelIndex);
                        QTimer::singleShot(kSettleAfterFirstFrameMs, &probeContext,
                                           [&, finishWindowChecks]() {
                                               state.failures +=
                                                   prism_host_run_model_checks(
                                                       state.window);
                                               finishWindowChecks();
                                           });
                    } else {
                        finishWindowChecks();
                    }
                });
            });
        });
    }, Qt::SingleShotConnection);

    QTimer::singleShot(kProbeTimeoutMs, &probeContext, []() {
        std::printf("HOST_SELFCHECK_FAIL timeout\n");
        QCoreApplication::exit(4);
    });

    const int execCode = app.exec();
    const bool ok = finished && execCode == 0 && state.failures == 0;
    std::printf("%s failures=%d exec=%d\n",
                ok ? "HOST_SELFCHECK_OK" : "HOST_SELFCHECK_FAIL",
                state.failures, execCode);
    std::fflush(stdout);
    return ok ? 0 : 1;
}
