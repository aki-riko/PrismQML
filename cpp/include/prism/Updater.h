// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Updater (镜像 Python core/updater.py)
// 基于 GitHub Releases 检测/下载更新, QNetworkAccessManager 异步, 信号回传
#pragma once

#include <QObject>
#include <QString>

class QNetworkAccessManager;
class QNetworkReply;
class QSaveFile;
class QTimer;

namespace prism {
namespace update_slots {
class Preparation;
}  // namespace update_slots

inline constexpr char kUpdaterApiBaseUrlEnvironment[] =
    "PRISMQML_UPDATER_API_BASE_URL";
inline constexpr char kDefaultUpdaterApiBaseUrl[] = "https://api.github.com";

// 安装策略字符串 (镜像 Python _validate_install_strategy 的接受集合)。
// Installer-strategy strings (mirroring Python's _validate_install_strategy).
inline constexpr char kInstallStrategyInPlace[] = "in_place";
inline constexpr char kInstallStrategyDualSlot[] = "dual_slot";

// 校验安装策略字符串是否属于接受集合 ("in_place"/"dual_slot")。
// Whether one installer-strategy string belongs to the accepted set.
bool validateInstallStrategy(const QString &value);

// GitHub tag 版本比较 (镜像 _parse_version/_is_newer): latest 是否比 current 新。
// 可选 v/V、可变长度点分主版本、预发布与忽略构建元数据的合同见 cpp/README.md。
bool versionIsNewer(const QString &latest, const QString &current);
QString resolveUpdaterApiBaseUrl(const QString &configured = QString());
QString latestReleaseApiUrl(const QString &repo,
                            const QString &apiBaseUrl = QString());

class Updater : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString apiBaseUrl READ apiBaseUrl WRITE setApiBaseUrl)
    Q_PROPERTY(QString repository READ repository CONSTANT)
    Q_PROPERTY(QString currentVersion READ currentVersion CONSTANT)
    Q_PROPERTY(bool requireArtifactDigest READ requireArtifactDigest CONSTANT)
public:
    explicit Updater(const QString &repo, const QString &currentVersion,
                     const QString &assetKeyword = QStringLiteral("Setup"),
                     QObject *parent = nullptr);
    Updater(const QString &repo, const QString &currentVersion,
            const QString &assetKeyword, const QString &apiBaseUrl,
            QObject *parent = nullptr);
    ~Updater() override;

    QString apiBaseUrl() const { return m_apiBaseUrl; }
    void setApiBaseUrl(const QString &apiBaseUrl);
    QString repository() const { return m_repo; }
    QString currentVersion() const { return m_currentVersion; }
    bool requireArtifactDigest() const { return m_requireArtifactDigest; }
    void setRequireArtifactDigest(bool required) { m_requireArtifactDigest = required; }

    // 安装策略 ("in_place" 或 "dual_slot",镜像 Python installStrategy 属性)。
    // 非法值告警并回退默认 "in_place" (Python 抛 ValueError)。宿主门面在构造
    // 更新器后立即设置。
    // The installer strategy ("in_place" or "dual_slot", mirroring Python's
    // installStrategy property). An invalid value warns and falls back to the
    // default "in_place". Host facades set it right after construction.
    QString installStrategy() const { return m_installStrategy; }
    void setInstallStrategy(const QString &strategy);

public slots:
    void checkForUpdate();
    void downloadUpdate(const QString &url);

    // 启动安装包并退出当前应用, 让安装包覆盖文件 (镜像 Python runInstallerAndQuit)。
    // Windows 用 ShellExecuteW open 动词 (安装包 manifest 标记需管理员权限时系统自动弹 UAC);
    // macOS 交给系统 open，Linux 按包类型打开或执行；移动端返回 false。
    // installerPath 通常是 downloadFinished 给出的 localPath;
    // silentArgs 为传给安装包的参数(空格分隔), 留空走可见安装向导。
    // 成功发起安装时本应用即将退出并返回 true; 文件不存在/启动失败返回 false 且不退出。
    bool runInstallerAndQuit(const QString &installerPath,
                             const QString &silentArgs = QString());

    // 用系统浏览器打开 URL (镜像 Python openInBrowser)。
    // 无匹配安装包资产时, AutoUpdater 门面据此跳转 GitHub Releases 页兜底。
    // url 为空返回 false; 否则委托 QDesktopServices::openUrl。
    bool openInBrowser(const QString &url);

    // 把安装包暂存进非活动 Windows 槽位供下次启动使用而不退出本进程
    // (镜像 Python stageInstallerForNextLaunch)。仅 dual_slot 策略可用;
    // in_place 下告警并返回 false。成功发起后台安装返回 true。
    // Stage an installer into the inactive Windows slot for the next launch
    // without quitting this process (mirroring Python's
    // stageInstallerForNextLaunch). Only valid under the dual_slot strategy;
    // under in_place this warns and returns false. Returns true when the
    // background installation was launched.
    bool stageInstallerForNextLaunch(const QString &installerPath,
                                     const QString &silentArgs = QString());

signals:
    void updateAvailable(const QString &version, const QString &notes,
                         const QString &downloadUrl, const QString &htmlUrl);
    void upToDate(const QString &currentVersion);
    void checkFailed(const QString &errorMessage);
    void downloadProgress(qint64 received, qint64 total);
    void downloadFinished(const QString &localPath);
    void downloadFailed(const QString &errorMessage);

    // 双槽准备完成/失败信号 (镜像 Python installPreparationFinished /
    // installPreparationFailed)。仅在 dual_slot 策略下由后台观察器发出。
    // Dual-slot preparation finished/failed signals (mirroring Python's
    // installPreparationFinished / installPreparationFailed), emitted by the
    // background observer only under the dual_slot strategy.
    void installPreparationFinished();
    void installPreparationFailed(const QString &reason);

private:
    void onCheckFinished(QNetworkReply *reply);
    bool openDownloadFile(const QString &url);
    void startDownloadRequest(const QString &url);
    void onDownloadReadyRead(QNetworkReply *reply);
    void onDownloadFinished(QNetworkReply *reply);
    QString finalizeDownload(QNetworkReply *reply);
    void failDownload(const QString &message);
    void cleanupDownloadArtifacts();
    void discardCompletedDownload(const QString &installerPath);
    // 仅在策略确为 dual_slot 后构建双槽观察器 (镜像 Python 的按需 _create_slot_preparation)。
    // Build the dual-slot observer only once the strategy is confirmed as
    // dual_slot (mirroring Python's lazy _create_slot_preparation).
    void ensureSlotPreparation();

    QString m_repo;
    QString m_currentVersion;
    QString m_assetKeyword;
    QString m_apiBaseUrl;
    bool m_requireArtifactDigest = true;
    QString m_installStrategy = QLatin1String(kInstallStrategyInPlace);
    update_slots::Preparation *m_slotPreparation = nullptr;
    QNetworkAccessManager *m_nam;
    QNetworkReply *m_checkReply = nullptr;
    QNetworkReply *m_downloadReply = nullptr;
    QSaveFile *m_downloadFile = nullptr;
    QString m_downloadPath;
    QString m_downloadError;
    QString m_expectedDownloadUrl;
    QString m_expectedDigest;
};

}  // namespace prism
