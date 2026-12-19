// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - App 实现 (镜像 Python window/app.py)
#include "prism/App.h"
#include "prism/ConfigManager.h"
#include "prism/ConfigContracts.h"
#include "prism/Registry.h"
#include "prism/ShadowManager.h"
#include "prism/Updater.h"
#include "prism/WindowHelper.h"
#include "QmlIncubationController.h"

#include <QApplication>
#include <QCoreApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QQmlExtensionPlugin>
#include <QObject>
#include <QDebug>

// Static QML plugin registration 静态 QML 插件注册
//
// 资源模块的 qmldir (CMake 生成的 prismqml_runtime_qmldir) 声明了
// `plugin prismqmlruntimeplugin`, 而该插件以 QT_STATICPLUGIN 编进 libprism。磁盘模块
// (桌面/PySide) 用的是无插件 qmldir, 所以只有 qrc 资源模块 (Android) 需要这一步;
// 缺少它时资源模块加载会报 `module "PrismQML" plugin "prismqmlruntimeplugin" not found`,
// 根窗口创建失败。这里显式导入, 保证任何链接 libprism 的宿主都注册该静态插件。
// The resource-module qmldir declares the plugin, and the plugin is compiled into
// libprism as a static plugin; the disk module (desktop/PySide) uses a plugin-free
// qmldir, so only the qrc resource module (Android) needs this import.
Q_IMPORT_QML_PLUGIN(PrismQMLRuntimePlugin)

namespace prism {

// 中转 Qt applicationStateChanged 信号到 App 的 onPause/onResume 回调
class AppLifecycleBridge : public QObject {
    Q_OBJECT
public:
    AppLifecycleBridge(App *owner, QApplication *app, QObject *parent = nullptr)
        : QObject(parent), m_owner(owner) {
        connect(app, &QApplication::applicationStateChanged,
                this, &AppLifecycleBridge::onStateChanged);
    }
public slots:
    void onStateChanged(Qt::ApplicationState state) {
        // Active=前台; Suspended/Hidden/Inactive=后台 (移动端切走/锁屏)
        if (state == Qt::ApplicationActive) {
            if (m_owner->m_onResume) m_owner->m_onResume();
        } else if (state == Qt::ApplicationSuspended || state == Qt::ApplicationHidden) {
            if (m_owner->m_onPause) m_owner->m_onPause();
        }
    }
private:
    App *m_owner;
};

App *App::s_instance = nullptr;

void configureQmlEnvironment(bool allowFileRead) {
    qputenv(kQmlXhrAllowFileReadEnvironment, allowFileRead ? "1" : "0");
    QQuickWindow::setDefaultAlphaBuffer(true);
}

App::App(int &argc, char **argv, const QString &importPath,
         bool allowQmlFileRead, const QString &configFilePath,
         std::optional<bool> persistAppearance) {
    if (s_instance != nullptr) {
        qFatal("prism::App already exists. Only one instance allowed.");
    }
    s_instance = this;

    // Translator 用 XMLHttpRequest 加载 i18n/*.json；App 构造是显式初始化边界。
    configureQmlEnvironment(allowQmlFileRead);

    // 高 DPI 透传 (镜像 Python: PassThrough); 静态方法继承自 QGuiApplication
    QApplication::setHighDpiScaleFactorRoundingPolicy(
        Qt::HighDpiScaleFactorRoundingPolicy::PassThrough);

    const bool hasExplicitConfig = !configFilePath.isEmpty() ||
        !qEnvironmentVariable(kConfigFilePathEnvironment).isEmpty();
    const bool shouldPersistAppearance =
        persistAppearance.value_or(hasExplicitConfig);
    const QString resolvedConfigPath = resolveConfigFilePath(configFilePath);

    // 固定 DPI 缩放配置 (必须在 QApplication 创建前; 镜像 Python applyDpiScale)
    applyDpiScaleBeforeApplication(resolvedConfigPath);

#if defined(Q_OS_WIN)
    // Use the only supported Windows graphics backend. 使用唯一受支持的 Windows 图形后端。
    // Keep the C++ host aligned with the Python main entry. 与 Python 主入口保持一致。
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);
#endif

    m_app = std::make_unique<QApplication>(argc, argv);
    ConfigManager::initialize(resolvedConfigPath, shouldPersistAppearance);
    m_engine = std::make_unique<QQmlApplicationEngine>();

    m_importPath = resolveImportPath(importPath);

    // 注入装配 (镜像 Python register_types(engine))
    registerTypes(m_engine.get(), m_importPath);

    // Sliced QML incubation for lazy page creation; Windows Qt 6.11.1 keeps
    // synchronous creation (see QmlIncubationController.cpp).
    // 懒加载页面分片孵化; Windows Qt 6.11.1 保持同步创建。
    if (asynchronousPageLoaderEnabled()) {
        m_incubationController = std::make_unique<PrismIncubationController>();
        m_incubationController->installOn(m_engine.get());
    }

    // 安装 DWM 同步过滤器 (镜像 Python app.py: installDwmSyncFilter())。
    // 消除无边框窗口 resize 撕裂; 非 Windows 内部 no-op。
    ShadowManager::installDwmSyncFilter();

    // 移动端生命周期: 监听应用状态变化 (前台/后台)
    m_lifecycle = std::make_unique<AppLifecycleBridge>(this, m_app.get());
}

App::~App() {
    if (!ConfigManager::instance()->waitForPersistence())
        qWarning() << "App 析构前配置持久化等待超时";
    // QML 托盘菜单依赖 m_engine，必须先于引擎销毁。
    m_systemTrays.clear();
    s_instance = nullptr;
    // Destroy QML windows before the engine while the engine and QApplication
    // are still alive: ~Window only defers root deletion via deleteLater, so
    // without flushing here QQmlApplicationEngine is destructed with live QML
    // trees and the V4 final GC sweep deletes a parentless QQuickShaderEffect
    // while re-entering QML bindings -> SIGSEGV.
    // 在引擎与 QApplication 仍存活时先销毁 QML 窗口: ~Window 只发 deleteLater,
    // 不冲刷会让 QQmlApplicationEngine 在 QML 树仍存活时析构, V4 终结 sweep
    // 删除无父对象的 QQuickShaderEffect 并重入 QML 绑定导致 SIGSEGV。
    m_windows.clear();
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    // Detach and drop the incubation controller before the engine goes away;
    // windows cancelled their pending incubators above.
    // 引擎销毁前先摘除并释放孵化控制器; 窗口已在上面取消各自待完成的孵化。
    m_incubationController.reset();
}

void App::onPause(std::function<void()> cb) { m_onPause = std::move(cb); }
void App::onResume(std::function<void()> cb) { m_onResume = std::move(cb); }

Updater *App::enableAutoUpdate(const QString &repo,
                              const QString &currentVersion,
                              const QString &assetKeyword) {
    return enableAutoUpdateWithStrategy(repo, currentVersion, assetKeyword,
                                        QStringLiteral("in_place"));
}

Updater *App::enableAutoUpdateWithStrategy(const QString &repo,
                                           const QString &currentVersion,
                                           const QString &assetKeyword,
                                           const QString &installStrategy) {
    if (!m_engine) {
        qWarning() << "App::enableAutoUpdate: 引擎未就绪，无法启用自动更新";
        return nullptr;
    }
    // 以最后一次调用为准，重建底层 Updater。
    // App 非 QObject，故 parent 传 nullptr，所有权由 m_updater(unique_ptr) 独占。
    m_updater = std::make_unique<Updater>(repo, currentVersion, assetKeyword, nullptr);
    m_updater->setRequireArtifactDigest(true);
    m_updater->setInstallStrategy(installStrategy);
    m_engine->rootContext()->setContextProperty(QStringLiteral("appUpdater"),
                                                m_updater.get());
    return m_updater.get();
}

void App::setApplicationIcon(const QString &icon, bool colored) {
    if (icon.isEmpty()) {
        qWarning() << "App::setApplicationIcon: 图标来源不能为空";
        return;
    }
    m_applicationIcon = icon;
    m_applicationIconColored = colored;
    WindowHelper::instance()->setAppIcon(icon);
    for (const auto &window : m_windows)
        window->setWindowIcon(icon, colored);
}

Window &App::createWindow(WindowType type) {
    m_windows.push_back(
        std::make_unique<Window>(m_engine.get(), m_importPath, type));
    if (!m_applicationIcon.isEmpty())
        m_windows.back()->setWindowIcon(m_applicationIcon,
                                        m_applicationIconColored);
    return *m_windows.back();
}

SystemTrayIcon &App::createSystemTrayIcon(const QString &icon,
                                          const QString &toolTip,
                                          bool menuOnLeftClick) {
    const QString effectiveIcon = icon.isEmpty() ? m_applicationIcon : icon;
    m_systemTrays.push_back(std::make_unique<SystemTrayIcon>(
        effectiveIcon, toolTip, nullptr, m_engine.get(), menuOnLeftClick));
    return *m_systemTrays.back();
}

int App::exec() {
    const int result = m_app->exec();
    if (!ConfigManager::instance()->waitForPersistence())
        qWarning() << "App 退出前配置持久化等待超时";
    return result;
}

}  // namespace prism

#include "App.moc"
