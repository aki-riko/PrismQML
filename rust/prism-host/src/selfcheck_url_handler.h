// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <QObject>
#include <QString>
#include <QUrl>

// Test-only QObject receiver for QDesktopServices URL interception.
// `QDesktopServices::setUrlHandler` requires a moc-registered slot, so this
// class is compiled through cxx-qt-build's moc support and only with the
// `selfcheck` feature.
// 测试专用的 QDesktopServices URL 拦截接收者。`setUrlHandler` 需要 moc 注册的
// slot；因此本类只在 `selfcheck` feature 下经 cxx-qt-build 的 moc 支持编译。
class PrismSelfcheckUrlHandler : public QObject {
    Q_OBJECT

public:
    explicit PrismSelfcheckUrlHandler(QObject *parent = nullptr);

    // Clear captured state between probe runs. 在探针各轮之间清空捕获状态。
    void reset();

    QString capturedUrl() const { return m_capturedUrl; }
    int invocationCount() const { return m_invocationCount; }

public slots:
    // Receives the URL passed to QDesktopServices::openUrl.
    // 接收 QDesktopServices::openUrl 传入的 URL。
    void handleUrl(const QUrl &url);

private:
    QString m_capturedUrl;
    int m_invocationCount = 0;
};
