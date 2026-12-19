// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Window 实现 (镜像 _window_builder.py; 导航与页面见 WindowNavigation.cpp)
#include "prism/Window.h"
#include "prism/Platform.h"
#include "prism/ConfigManager.h"
#include "prism/WindowHelper.h"

#include <QQmlEngine>
#include <QQmlComponent>
#include <QObject>
#include <QUrl>
#include <QDir>
#include <QDebug>
#include <exception>
#include <functional>

namespace prism {

void NavBridge::onChanged(int index) {
    if (m_owner)
        m_owner->handleCurrentPageChanged(index);
}

void NavBridge::onBottomItemClicked(int index) {
    if (m_owner)
        m_owner->handleBottomItemClicked(index);
}

void NavBridge::onCaptionActionTriggered() {
    if (m_owner)
        m_owner->handleCaptionActionTriggered();
}

Window::Window(QQmlEngine *engine, const QString &importPath, WindowType type)
    : m_engine(engine), m_importPath(importPath), m_type(type) {}

void WindowCloseEvent::requestHideOnClose() {
    // Python WindowCloseEvent.requestHideOnClose 同样强制 accepted=true: 隐藏式
    // 关闭仍然是一次「被接受的关闭」, QML 才会走已接受关闭的动画链。
    m_accepted = true;
    m_hideOnClose = true;
}

void Window::onClosing(std::function<void(WindowCloseEvent &)> cb) {
    m_onClosing = std::move(cb);
}

// dispatchClose - 写回 QML 关闭决定 (镜像 Python _on_close_requested)。
// 只写 closeRequestHideOnly=true: 写入它会同步触发 QML 的 onClosing, 而该处理器
// 会把「任何」真正的关闭请求重新分发成带动画收尾的已接受关闭; 因此对普通关闭必须
// 一个属性都不写, 既有的两步分发(先拒绝本次原生请求, 再发带动画的已接受关闭)保持
// 不变, 也就保住了动画与视觉。
bool Window::dispatchClose(WindowCloseEvent &event) {
    if (m_onClosing) {
        try {
            m_onClosing(event);
        } catch (const std::exception &exc) {
            qWarning() << "prism::Window close handler threw:" << exc.what();
            event.ignore();  // 与 Python 一致: 回调异常时 fail-closed 为拒绝关闭
        } catch (...) {
            qWarning() << "prism::Window close handler threw an unknown exception";
            event.ignore();
        }
    }

    if (m_root) {
        if (!event.isAccepted()) {
            // 取消关闭。QML 的 onClosing 自己也会因 closeRequestAccepted=false 拒绝
            // 本次原生请求; 这里写回是为访客代码(requestClose() 路径)提供同一契约。
            m_root->setProperty("closeRequestAccepted", false);
        } else if (event.hideOnCloseRequested()) {
            m_root->setProperty("closeRequestHideOnly", true);
        }
    }
    return event.isAccepted();
}

Window::~Window() {
    // Abort async page creations while the engine is still alive; the
    // incubators must not outlive this Window or report into freed memory.
    // 在引擎仍存活时取消异步建页; 孵化器不得比本 Window 活得更久或回调已释放内存。
    cancelPendingPageCreations();
    // m_root and its child NavBridge survive until the deferred delete runs; cut
    // the bridge's back pointer first so queued slots and timers stop here.
    // m_root 及其子对象 NavBridge 要等延迟删除才释放; 先切断桥接的回指, 让排队中的槽函数
    // 与定时器到此为止。
    if (m_navBridge)
        m_navBridge->detachOwner();
    if (m_root) {
        m_root->deleteLater();
        m_root = nullptr;  // 置空使所有 if(m_root) 防御生效(裸指针删后不自动变 null)
    }
}

// 镜像 Python _escape_qml
QString Window::escapeQml(const QString &text) {
    QString t = text;
    t.replace(QLatin1String("\\"), QLatin1String("\\\\"));
    t.replace(QLatin1String("\""), QLatin1String("\\\""));
    t.replace(QLatin1String("\n"), QLatin1String("\\n"));
    t.replace(QLatin1String("\r"), QLatin1String("\\r"));
    t.replace(QLatin1String("\t"), QLatin1String("\\t"));
    t.replace(QLatin1String("{"), QLatin1String("\\u007B"));
    t.replace(QLatin1String("}"), QLatin1String("\\u007D"));
    return t;
}

QString Window::qmlTextExpression(const QString &text, bool translated) {
    if (translated && !text.isEmpty())
        return QStringLiteral("Translator.tr(\"%1\", Translator._v)").arg(escapeQml(text));
    return QStringLiteral("\"%1\"").arg(escapeQml(text));
}

QString Window::qmlComponentName(WindowType type) {
    switch (type) {
        case WindowType::Split:  return QStringLiteral("WindowsSplit");
        case WindowType::Bar:    return QStringLiteral("WindowsBar");
        case WindowType::LeftNavigation:
            return QStringLiteral("WindowsLeftNavigation");
    }
    return QStringLiteral("WindowsBar");
}

// Navigation rows, page slots, history and lazy pages: WindowNavigation.cpp.
// 导航行、页面槽位、历史与懒加载页面见 WindowNavigation.cpp。

void Window::setSplash(bool enabled, const QString &icon,
                       const QString &title, const QString &subtitle) {
    m_splashEnabled = enabled;
    m_splashIcon = icon;
    m_splashTitle = title;
    m_splashSubtitle = subtitle;
    m_splashTitleTranslated = false;
    m_splashSubtitleTranslated = false;
}

void Window::setTranslatedSplash(bool enabled, const QString &icon,
                                 const QString &titleKey,
                                 const QString &subtitleKey) {
    if (m_built) {
        qWarning() << "prism::Window: setTranslatedSplash 必须在 show() 之前调用";
        return;
    }
    m_splashEnabled = enabled;
    m_splashIcon = icon;
    m_splashTitle = titleKey;
    m_splashSubtitle = subtitleKey;
    m_splashTitleTranslated = !titleKey.isEmpty();
    m_splashSubtitleTranslated = !subtitleKey.isEmpty();
}

// 只切换开关，不动已记录的三项。镜像 Python setSplashEnabled：它同样只写
// _splash_enabled，其余值留给常规绑定路径。
// Toggle the switch only, leaving the three recorded values alone. Mirrors
// Python's setSplashEnabled, which likewise writes only _splash_enabled and
// leaves the rest to the regular binding path.
void Window::setSplashEnabled(bool enabled) {
    m_splashEnabled = enabled;
}

// 非空才覆盖对应项，因此可以逐字段改 branding 而不清掉其余项——正是 Python 的
// `if icon:` / `if title:` / `if subtitle:` 所做的。
// Overwrite each field only when non-empty, so one field can change at a time
// without wiping the others — exactly what Python's `if icon:` / `if title:` /
// `if subtitle:` checks do. The translation flags follow the value they describe:
// an argument replacing a previously translated key is a literal, and build()
// renders it through qmlTextExpression(), which would otherwise emit
// Translator.tr("新标题") instead of the literal string.
void Window::showSplash(const QString &icon, const QString &title,
                        const QString &subtitle) {
    if (!icon.isEmpty())
        m_splashIcon = icon;
    if (!title.isEmpty()) {
        m_splashTitle = title;
        m_splashTitleTranslated = false;
    }
    if (!subtitle.isEmpty()) {
        m_splashSubtitle = subtitle;
        m_splashSubtitleTranslated = false;
    }
    m_splashEnabled = true;
}

void Window::onBottomItemClicked(std::function<void(int)> cb) {
    m_onBottomItemClicked = std::move(cb);
}

void Window::onCaptionActionTriggered(std::function<void()> cb) {
    m_onCaptionActionTriggered = std::move(cb);
}

void Window::onCurrentPageChanged(std::function<void(int)> cb) {
    m_onCurrentPageChanged = std::move(cb);
}

void Window::dispatchCurrentPageChanged(int index) {
    if (!m_onCurrentPageChanged)
        return;
    try {
        m_onCurrentPageChanged(index);
    } catch (const std::exception &exc) {
        qWarning() << "prism::Window current-page handler threw:" << exc.what();
    } catch (...) {
        qWarning() << "prism::Window current-page handler threw an unknown exception";
    }
}

void Window::handleCaptionActionTriggered() {
    if (m_onCaptionActionTriggered)
        m_onCaptionActionTriggered();
}

void Window::setWindowTitle(const QString &title) {
    m_title = title;
    m_titleTranslated = false;
    if (m_root)
        m_root->setProperty("windowTitle", title);
}

void Window::setTranslatedWindowTitle(const QString &translationKey) {
    if (m_built) {
        qWarning() << "prism::Window: setTranslatedWindowTitle 必须在 show() 之前调用";
        return;
    }
    m_title = translationKey;
    m_titleTranslated = !translationKey.isEmpty();
}

void Window::setWindowIcon(const QString &iconUrl, bool colored) {
    m_windowIcon = iconUrl;
    m_windowIconColored = colored;
    if (m_root) {
        m_root->setProperty("windowIcon", iconUrl);
        m_root->setProperty("windowIconColored", colored);
    }
    // 双保险(镜像 Python window_core.py): 宿主侧直接设 QGuiApplication 任务栏/Alt-Tab
    // 图标, 不只依赖 QML onWindowIconChanged 回调那一条路。
    if (!iconUrl.isEmpty())
        WindowHelper::instance()->setAppIcon(iconUrl);
}

void Window::setCaptionAction(const QString &icon, const QString &toolTip,
                              bool enabled, bool visible) {
    m_captionActionIcon = icon;
    m_captionActionToolTip = toolTip;
    m_captionActionEnabled = enabled;
    m_captionActionVisible = visible && !icon.isEmpty();
    if (m_root) {
        m_root->setProperty("captionActionVisible", m_captionActionVisible);
        m_root->setProperty("captionActionIcon", m_captionActionIcon);
        m_root->setProperty("captionActionToolTip", m_captionActionToolTip);
        m_root->setProperty("captionActionEnabled", m_captionActionEnabled);
    }
}

void Window::clearCaptionAction() {
    setCaptionAction(QString(), QString(), true, false);
}

void Window::resize(int width, int height) {
    m_width = width;
    m_height = height;
    if (m_root) {
        m_root->setProperty("width", width);
        m_root->setProperty("height", height);
    }
}

void Window::build() {
    // Mobile: m_importPath is the standard qrc import root; desktop uses disk.
    // 移动端使用标准 qrc 导入根；桌面端使用磁盘路径。
    // 桌面: m_importPath 为磁盘路径 → file:/// 前缀
    const bool isQrc = m_importPath.startsWith(QStringLiteral("qrc:"));
    QString qmlDir;
    QString importPrefix;
    if (isQrc) {
        qmlDir = m_importPath;
        if (!qmlDir.endsWith(QLatin1Char('/')))
            qmlDir += QLatin1Char('/');
        qmlDir += QStringLiteral("PrismQML");
        importPrefix = QString();  // qrc: 路径直接用, 无 file:/// 前缀
    } else {
        qmlDir = QDir(m_importPath).filePath(QStringLiteral("PrismQML"));
        qmlDir = QDir::fromNativeSeparators(qmlDir);
        importPrefix = QStringLiteral("file:///");
    }
    const QString component = qmlComponentName(m_type);

    // 顶部导航项索引 0..N-1, 底部导航项索引接续 (与 page_N 容器一致)
    // indexOffset 用页面槽位数而非列表长度: 分组头不占页面槽位。
    // indexOffset uses the page-slot count, not the list length: headers hold
    // no page slot.
    const int topPageSlots = pageSlotCount(m_navItems);
    const QString navJson = navItemsJson(m_navItems, 0);
    const QString bottomJson = navItemsJson(m_bottomNavItems, topPageSlots, /*isBottom=*/true);

    // 为每个携带页面的行生成 page_N 占位容器 (镜像 _window_builder page_items)
    const int total = topPageSlots + pageSlotCount(m_bottomNavItems);
    QString pagesQml;
    for (int i = 0; i < total; ++i) {
        pagesQml += QStringLiteral(
            "    Item { id: page_%1; objectName: \"page_%1\"; "
            "width: parent ? parent.width : 0; height: parent ? parent.height : 0 }\n")
            .arg(i);
    }

    // windowIcon: 标题栏 app 图标。未显式设则回退内置 Apps.svg(镜像 Python, 保证
    // windowIcon 永远非空 → 触发 onWindowIconChanged → 任务栏图标也有)。
    // 必须拼进 QML 字面量(同 windowTitle), 因 m_root 在 show()->build() 时才创建。
    QString effectiveIcon = m_windowIcon;
    if (effectiveIcon.isEmpty()) {
        effectiveIcon = (isQrc ? qmlDir + QStringLiteral("/controls/icons/fluent/Apps.svg")
                               : importPrefix + qmlDir + QStringLiteral("/controls/icons/fluent/Apps.svg"));
    }
    const QString iconQml =
        QStringLiteral("    windowIcon: \"%1\"\n    windowIconColored: %2\n")
            .arg(escapeQml(effectiveIcon),
                 m_windowIconColored ? QStringLiteral("true") : QStringLiteral("false"));

    // 消费 ConfigManager 设置 (镜像 Python _window_builder): 懒加载、Mica 与 DWM 阴影。
    auto *cfg = ConfigManager::instance();
    const QString lazyLoadingQml = QStringLiteral("    lazyLoading: %1\n")
                                       .arg(cfg->lazyLoading()
                                                 ? QStringLiteral("true")
                                                 : QStringLiteral("false"));
    const QString lazyLoadingStyleQml =
        QStringLiteral("    lazyLoadingStyle: %1\n").arg(cfg->lazyLoadingStyle());
    const QString micaQml = QStringLiteral("    micaEnabled: %1\n")
                                .arg(cfg->micaEnabled() ? QStringLiteral("true") : QStringLiteral("false"));
    // shadowMode: dwmShadow=false → mode_none(3, 跨平台禁用); dwmShadow=true →
    // Windows 用 DWM 原生阴影 mode_native(1), 非 Windows 用 mode_auto(0) 让组件自决
    // (强制 native 在非 Windows 无 DWM 会导致完全无阴影)。
    int shadowMode;
    if (!cfg->dwmShadow())
        shadowMode = 3;  // mode_none
    else
#ifdef Q_OS_WIN
        shadowMode = 1;  // mode_native
#else
        shadowMode = 0;  // mode_auto
#endif
    const QString shadowQml = QStringLiteral("    shadowMode: %1\n").arg(shadowMode);
    QString effectiveSplashIcon = m_splashIcon;
    if (!effectiveSplashIcon.isEmpty()
        && !effectiveSplashIcon.contains(QLatin1Char('/'))
        && !effectiveSplashIcon.contains(QLatin1Char('\\'))
        && !effectiveSplashIcon.startsWith(QStringLiteral("qrc:"))
        && !effectiveSplashIcon.contains(QStringLiteral("://"))) {
        effectiveSplashIcon = (
            isQrc ? qmlDir + QStringLiteral("/controls/icons/fluent/")
                  : importPrefix + qmlDir + QStringLiteral("/controls/icons/fluent/")
        ) + effectiveSplashIcon + QStringLiteral(".svg");
    }
    const QString splashQml = QStringLiteral(
        "    splashEnabled: %1\n"
        "    splashIcon: \"%2\"\n"
        "    splashTitle: %3\n"
        "    splashSubtitle: %4\n"
    ).arg(
        m_splashEnabled ? QStringLiteral("true") : QStringLiteral("false"),
        escapeQml(effectiveSplashIcon),
        qmlTextExpression(m_splashTitle, m_splashTitleTranslated),
        qmlTextExpression(m_splashSubtitle, m_splashSubtitleTranslated)
    );
    const QString captionActionQml = QStringLiteral(
        "    captionActionVisible: %1\n"
        "    captionActionIcon: \"%2\"\n"
        "    captionActionToolTip: \"%3\"\n"
        "    captionActionEnabled: %4\n"
    ).arg(
        m_captionActionVisible ? QStringLiteral("true") : QStringLiteral("false"),
        escapeQml(m_captionActionIcon),
        escapeQml(m_captionActionToolTip),
        m_captionActionEnabled ? QStringLiteral("true") : QStringLiteral("false")
    );
    const QString extraQml =
        iconQml + captionActionQml + lazyLoadingQml + lazyLoadingStyleQml +
        micaQml + shadowQml + splashQml;

    const QString qml = QStringLiteral(
        "import QtQuick\n"
        "import \"%1\"\n"
        "import \"%1/_internal\"\n"
        "\n"
        "%2 {\n"
        "    id: window\n"
        "    objectName: \"mainWindow\"\n"
        "    width: %3\n"
        "    height: %4\n"
        "    windowTitle: %5\n"
        "%9"
        "    navigationItems: [%6]\n"
        "    bottomNavigationItems: [%7]\n"
        "%8"
        "}\n"
    ).arg(importPrefix + qmlDir, component)
     .arg(m_width).arg(m_height)
     .arg(qmlTextExpression(m_title, m_titleTranslated), navJson, bottomJson, pagesQml)
     .arg(extraQml);

    auto *comp = new QQmlComponent(m_engine);
    comp->setData(qml.toUtf8(), QUrl(QStringLiteral("inline-prism-window")));
    if (comp->isError()) {
        qWarning() << "prism::Window 加载失败:";
        for (const auto &e : comp->errors())
            qWarning().noquote() << "  " << e.toString();
        comp->deleteLater();
        return;
    }
    m_root = comp->create();
    if (!m_root) {
        qWarning() << "prism::Window create() 返回空";
        for (const auto &e : comp->errors())
            qWarning().noquote() << "  " << e.toString();
        comp->deleteLater();
        return;
    }
    comp->setParent(m_root);
    m_built = true;

    // 连接 currentPageChanged 信号 -> 懒加载页面 (镜像 _on_nav_changed)
    // QML 定义的信号无 C++ PMF, 用 NavBridge(带 slot 的 QObject)中转。
    if (!m_navBridge)
        m_navBridge = new NavBridge(this, m_root);
    QObject::connect(m_root, SIGNAL(currentPageChanged(int)),
                     m_navBridge, SLOT(onChanged(int)));
    // 底部导航项点击(含纯功能项 selectable=false) -> 用户回调
    QObject::connect(m_root, SIGNAL(bottomItemClicked(int)),
                     m_navBridge, SLOT(onBottomItemClicked(int)));
    // 通用标题栏动作点击 -> 宿主回调
    QObject::connect(m_root, SIGNAL(captionActionTriggered()),
                     m_navBridge, SLOT(onCaptionActionTriggered()));
    // 返回键/关闭请求 -> NavBridge::onClosing (移动端返回键弹栈)
    QObject::connect(m_root, SIGNAL(closing(QQuickCloseEvent*)),
                     m_navBridge, SLOT(onClosing(QQuickCloseEvent*)));
    // QML requestClose()/animatedClose() -> 同一条宿主关闭回调
    QObject::connect(m_root, SIGNAL(closeRequested()),
                     m_navBridge, SLOT(onCloseRequested()));

    // Create page 0 (the default page) now. Its page_0 container is still staged
    // in the shell's `pages` list here; ensurePageCreated resolves it there and
    // the shell carries the page along when it moves the container in.
    // 立即创建第 0 页(默认显示页)。此时 page_0 容器仍暂存在外壳的 pages 列表里;
    // ensurePageCreated 从那里取到它, 外壳迁入容器时页面随之进入可视树。
    // 初始压入导航历史(外壳自带历史时由外壳记录)。
    if (total > 0) {
        ensurePageCreated(0);
        recordVisit(0);
    }
}

// QQuickCloseEvent 公开头只做前向声明, 故这里只经 QObject* 用 setProperty 设置
// accepted(它是 Q_PROPERTY), 不依赖私有头。
void NavBridge::onClosing(QQuickCloseEvent *event) {
    if (!m_owner)
        return;

#if PRISM_MOBILE
    // Mobile back key triggers window closing: intercept if goBack is possible,
    // otherwise let it through (exit). 移动端返回键触发关闭: 能 goBack 则拦截(不关窗), 否则放行退出。
    // 返回键拦截与关闭收尾无关, 必须在关闭门之前判定, 否则关闭期间按返回键会丢失弹栈。
    if (m_owner->hasPreviousPage()) {
        if (event)
            reinterpret_cast<QObject *>(event)->setProperty("accepted", false);
        return;
    }
#endif

    // 已接受关闭的收尾会用 window.close() 交付真正的关闭, 那次投递会再次跑进这里; 而
    // QML 对「关闭中」的投递只登记 nativeCloseAccepted, 不再是一次新的关闭请求。宿主
    // 回调因此必须以同一道门过滤, 否则一次关闭会向宿主交付两次关闭请求。QML 的
    // requestClose() 与 onClosing 本身就以 _closeInProgress 挡重复请求, 这里沿用同一道门。
    if (!m_owner->rootObject())
        return;
    if (m_owner->rootObject()->property("_closeInProgress").toBool())
        return;

    // Route the close request through the host callback and mirror the Python
    // bridge (WindowCore._on_close_requested): ignore() cancels this close and
    // leaves the window alive, requestHideOnClose() arms the animated hide.
    // 把关闭请求交给宿主回调, 并对齐 Python 桥接(WindowCore._on_close_requested):
    // ignore() 取消本次关闭并保留窗口, requestHideOnClose() 让本次关闭以带动画隐藏收尾。
    WindowCloseEvent closeEvent;
    m_owner->dispatchClose(closeEvent);
}

// QML requestClose()/animatedClose() 走的是 closeRequested 信号, 不会产生原生关闭
// 事件; 这里补上同一条宿主回调 (镜像 Python 对 closeRequested 的信号连接)。
//
// 关闭收尾会用 window.close() 交付真正的关闭, 那次投递会再次跑进 QML 的 onClosing,
// 而它又会访问 closeRequested 信号; 若不拦, 一次关闭会向宿主交付两次回调。QML 的
// requestClose() 本身以 _closeInProgress 挡住关闭期间的重复请求, 这里沿用同一道门。
void NavBridge::onCloseRequested() {
    if (!m_owner || !m_owner->rootObject())
        return;
    if (m_owner->rootObject()->property("_closeInProgress").toBool())
        return;
    WindowCloseEvent closeEvent;
    m_owner->dispatchClose(closeEvent);
}

void Window::show() {
    if (!m_built)
        build();
    if (!m_root)
        return;
#if PRISM_MOBILE
    // 移动端: 全屏单窗口 (无边框/标题栏概念)
    // QWindow::Visibility::FullScreen = 5
    m_root->setProperty("visibility", 5);
#else
    m_root->setProperty("visible", true);
#endif
}

}  // namespace prism
