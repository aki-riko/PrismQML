// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"

#include "prism/App.h"
#include "prism/Window.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QImage>
#include <QMetaObject>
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
#include <memory>
#include <optional>

#if defined(Q_OS_WIN)
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#endif

// ==================== Typed host facade 类型化宿主门面 ====================

std::unique_ptr<prism::App> prism_app_new(const QString &importPath,
                                          const QString &configPath,
                                          bool persist,
                                          bool hasPersist) {
    // prism::App takes argv by reference; the probe process name is enough.
    // prism::App 以引用接收 argv；使用进程名即可。
    static int argc = 1;
    static char appName[] = "prism-host";
    static char *argv[] = {appName, nullptr};
    const std::optional<bool> persistValue =
        hasPersist ? std::optional<bool>(persist) : std::nullopt;
    return std::make_unique<prism::App>(argc, argv, importPath, true,
                                        configPath, persistValue);
}

std::size_t prism_app_create_window(prism::App &app, int kind) {
    prism::Window &window =
        app.createWindow(static_cast<prism::WindowType>(kind));
    return reinterpret_cast<std::size_t>(&window);
}

int prism_app_exec(prism::App &app) { return app.exec(); }

bool prism_app_register_object(prism::App &app, const QString &name,
                               QObject &object) {
    auto *engine = app.engine();
    if (!engine)
        return false;

    // Ownership transfers to the engine; the caller must not delete the object
    // after registration (documented as `# Safety` on App::register_object).
    // 所有权交给引擎；注册后调用方不得删除对象（见 App::register_object 的
    // `# Safety` 契约）。
    object.setParent(engine);
    engine->rootContext()->setContextProperty(name, &object);
    return true;
}

void prism_window_set_title(prism::Window &window, const QString &title) {
    window.setWindowTitle(title);
}

void prism_window_resize(prism::Window &window, int width, int height) {
    window.resize(width, height);
}

void prism_window_set_splash(prism::Window &window, bool enabled,
                             const QString &icon, const QString &title,
                             const QString &subtitle) {
    window.setSplash(enabled, icon, title, subtitle);
}

int prism_window_add_page(prism::Window &window, const QString &url,
                          const QString &icon, const QString &text,
                          int position, bool selectable, bool visible,
                          const QString &parentText) {
    return window.addPage(url, icon, text,
                          static_cast<prism::NavPosition>(position),
                          selectable, visible, parentText);
}

void prism_window_navigate_to(prism::Window &window, int index) {
    window.navigateTo(index);
}

void prism_window_show(prism::Window &window) { window.show(); }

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
constexpr int kProbeTimeoutMs = 20000;
constexpr int kPixelSampleStep = 8;
constexpr int kMinDistinctColors = 32;

int g_warningCount = 0;
QtMessageHandler g_previousHandler = nullptr;

void countingMessageHandler(QtMsgType type, const QMessageLogContext &context,
                            const QString &message) {
    if (type != QtDebugMsg && type != QtInfoMsg)
        ++g_warningCount;
    if (g_previousHandler)
        g_previousHandler(type, context, message);
    else
        std::fprintf(stderr, "%s\n", message.toLocal8Bit().constData());
}

struct ProbeState {
    QQuickWindow *window = nullptr;
    QObject *backend = nullptr;
    QQmlContext *context = nullptr;
    QString artifactDir;
    int failures = 0;
};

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

// Hit-test the window center in physical pixels (Qt geometry is logical).
// 按物理像素命中测试窗口中心（Qt 的 geometry 是逻辑坐标）。
bool probeWindowOwnsCenter(QQuickWindow *window, QString *detail) {
#if defined(Q_OS_WIN)
    const HWND hwnd = reinterpret_cast<HWND>(window->winId());
    RECT rect{};
    if (!::GetWindowRect(hwnd, &rect)) {
        *detail = QStringLiteral("GetWindowRect failed");
        return false;
    }
    const POINT center{(rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2};
    const HWND hit = ::WindowFromPoint(center);
    const HWND root = hit ? ::GetAncestor(hit, GA_ROOT) : nullptr;
    wchar_t title[128] = {};
    if (root && root != hwnd)
        ::GetWindowTextW(root, title, int(std::size(title)));
    *detail = QStringLiteral("physical center=%1,%2 hitIsProbe=%3%4")
                  .arg(center.x).arg(center.y).arg(root == hwnd)
                  .arg(root == hwnd ? QString()
                                    : QStringLiteral(" coveredBy=\"%1\"")
                                          .arg(QString::fromWCharArray(title)));
    return root == hwnd;
#else
    Q_UNUSED(window);
    *detail = QStringLiteral("unsupported platform");
    return false;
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
          QStringLiteral("value=%1 expected=%2 qt=%3")
              .arg(asyncFlag.toBool()).arg(expectedAsync).arg(QLatin1String(qVersion())));

    QSGRendererInterface *renderer = state.window->rendererInterface();
    const bool d3d11 = renderer &&
        renderer->graphicsApi() == QSGRendererInterface::Direct3D11;
    check(state, "graphics api Direct3D11", d3d11,
          QStringLiteral("api=%1").arg(renderer ? int(renderer->graphicsApi()) : -1));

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

    // Scene readback proves the D3D11 frame itself is not blank.
    // 场景回读证明 D3D11 帧本身不是空白。
    const QImage scene = state.window->grabWindow();
    const QString scenePath = QDir(state.artifactDir).filePath(QStringLiteral("scene.png"));
    const bool sceneSaved = !scene.isNull() && scene.save(scenePath);
    const int sceneColors = sceneSaved ? distinctColors(scene) : 0;
    check(state, "scene grab non-blank", sceneSaved && sceneColors >= kMinDistinctColors,
          QStringLiteral("colors=%1 file=%2").arg(sceneColors).arg(scenePath));

    // A screen grab only counts when the probe window really owns those pixels.
    // 只有探针窗口确实占据那片屏幕像素时，屏幕抓图才算数。
    const QRect windowRect = state.window->geometry();
    QString hitDetail;
    const bool onTop = probeWindowOwnsCenter(state.window, &hitDetail);
    check(state, "window on top at center", onTop, hitDetail);

    QScreen *screen = state.window->screen();
    const QRect screenRect = screen ? screen->geometry() : QRect();
    const QPixmap shot = (screen && onTop)
        ? screen->grabWindow(0, windowRect.x() - screenRect.x(), windowRect.y() - screenRect.y(),
                             windowRect.width(), windowRect.height())
        : QPixmap();
    const QString shotPath = QDir(state.artifactDir).filePath(QStringLiteral("screen.png"));
    const bool saved = !shot.isNull() && shot.save(shotPath);
    const int colors = saved ? distinctColors(shot.toImage()) : 0;
    check(state, "screen grab non-blank", saved && colors >= kMinDistinctColors,
          onTop ? QStringLiteral("colors=%1 file=%2").arg(colors).arg(shotPath)
                : QStringLiteral("skipped: another window covers the probe"));

    check(state, "no Qt/QML warnings", g_warningCount == 0,
          QStringLiteral("warnings=%1").arg(g_warningCount));
}

}  // namespace

int prism_host_run_selfcheck(prism::App &app, prism::Window &window,
                             int secondIndex, const QString &artifactDir,
                             const QString &backendName) {
    g_previousHandler = qInstallMessageHandler(countingMessageHandler);

    ProbeState state;
    state.window = qobject_cast<QQuickWindow *>(window.rootObject());
    state.context = app.engine()->rootContext();
    state.backend = qvariant_cast<QObject *>(
        state.context->contextProperty(backendName));
    state.artifactDir = artifactDir;

    if (!state.window) {
        std::printf("HOST_SELFCHECK_FAIL window root is not a QQuickWindow\n");
        return 2;
    }
    if (!state.backend) {
        std::printf("HOST_SELFCHECK_FAIL backend context property missing\n");
        return 2;
    }

    bool finished = false;
    QObject::connect(state.window, &QQuickWindow::frameSwapped, state.window, [&]() {
        QTimer::singleShot(kSettleAfterFirstFrameMs, state.window, [&]() {
            checkWiring(state);
            QTimer::singleShot(kSettleAfterClickMs, state.window, [&]() {
                checkInvokable(state);
                window.navigateTo(secondIndex);
                pinProbeTopmost(state.window);
                QTimer::singleShot(kSettleAfterFirstFrameMs, state.window, [&]() {
                    checkFinalFrame(state);
                    finished = true;
                    QCoreApplication::quit();
                });
            });
        });
    }, Qt::SingleShotConnection);

    QTimer::singleShot(kProbeTimeoutMs, state.window, []() {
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
