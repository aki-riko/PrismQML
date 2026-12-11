// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"

#include "selfcheck_url_handler.h"

#include "prism/Updater.h"

#include <QDesktopServices>
#include <QMetaObject>
#include <QString>
#include <QUrl>

#include <memory>

// Runtime verification helpers for Updater::openInBrowser and
// Updater::runInstallerAndQuit. Compiled only with the `selfcheck` feature, so
// default builds never link this test-only code.
// Updater::openInBrowser 与 Updater::runInstallerAndQuit 的运行时验证助手。
// 仅在 `selfcheck` feature 下编译，默认构建不会链接这些测试专用代码。

PrismSelfcheckUrlHandler::PrismSelfcheckUrlHandler(QObject *parent)
    : QObject(parent) {}

void PrismSelfcheckUrlHandler::reset() {
    m_capturedUrl.clear();
    m_invocationCount = 0;
}

void PrismSelfcheckUrlHandler::handleUrl(const QUrl &url) {
    m_capturedUrl = url.toString();
    ++m_invocationCount;
}

namespace {

// Owns the receiver for the probe process. Uninstalling unregisters the scheme
// before destroying it, as QDesktopServices requires.
// 在探针进程内持有接收者；卸载时先注销 scheme 再销毁，符合 QDesktopServices
// 的要求。
std::unique_ptr<PrismSelfcheckUrlHandler> g_browserHandler;

}  // namespace

bool prism_host_selfcheck_install_browser_handler() {
    if (!g_browserHandler)
        g_browserHandler = std::make_unique<PrismSelfcheckUrlHandler>();
    g_browserHandler->reset();
    // Qt 6's setUrlHandler returns void; registration is tracked by our own
    // receiver, which the probe installs before calling openInBrowser.
    // Qt 6 的 setUrlHandler 无返回值；注册状态由我们自己的接收者跟踪，探针在
    // 调用 openInBrowser 之前安装。
    QDesktopServices::setUrlHandler(QStringLiteral("https"),
                                    g_browserHandler.get(), "handleUrl");
    return g_browserHandler != nullptr;
}

void prism_host_selfcheck_uninstall_browser_handler() {
    if (!g_browserHandler)
        return;
    QDesktopServices::unsetUrlHandler(QStringLiteral("https"));
    g_browserHandler.reset();
}

QString prism_host_selfcheck_captured_browser_url() {
    return g_browserHandler ? g_browserHandler->capturedUrl() : QString();
}

int prism_host_selfcheck_browser_handler_invocations() {
    return g_browserHandler ? g_browserHandler->invocationCount() : 0;
}

bool prism_host_selfcheck_browser_handler_installed() {
    return g_browserHandler != nullptr;
}

bool prism_host_selfcheck_post_updater_check(prism::Updater &updater) {
    // Queue checkForUpdate() so it only runs after the event loop is entered:
    // QCoreApplication::quit() before exec() is a documented no-op.
    // 把 checkForUpdate() 排队到进入事件循环之后再执行：exec() 之前调用
    // QCoreApplication::quit() 按 Qt 文档是空操作。
    return QMetaObject::invokeMethod(&updater, &prism::Updater::checkForUpdate,
                                     Qt::QueuedConnection);
}
