// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Windows A/B 更新槽解析 (镜像 python/core/update_slots.py)
// 内部头文件: 仅 cpp/ 内的宿主代码使用, 不属于公开 API 面。
#pragma once

#include <QElapsedTimer>
#include <QObject>
#include <QString>
#include <QStringList>

class QTimer;

namespace prism {
namespace update_slots {

inline constexpr char kSlotStateFilename[] = "prism-update-slot.ini";

// ==================== Pure rules 纯规则 ====================
// Each mirrors one Python helper in update_slots.py.
// 每条都镜像 update_slots.py 里的一个 Python 辅助函数。

QString normalizeSlot(QString value);
QString currentUpdateSlot(const QString &executablePath);
QString updateRoot(const QString &executablePath);
QString slotStatePath(const QString &executablePath);
QString executableForSlot(const QString &slot, const QString &executablePath);
QString oppositeSlot(const QString &slot);
QString readLaunchSlot(const QString &executablePath);

// Launch the slot executable detached and forward the arguments. Mirrors
// Python's _start_slot_executable (DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP,
// cwd set to the target slot directory). Returns false on launch failure.
// 分离启动槽可执行文件并转发参数。镜像 Python 的 _start_slot_executable
// （DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP，工作目录设为目标槽目录）。
// 启动失败返回 false。
bool startSlotExecutable(const QString &targetPath, const QStringList &arguments);

// ==================== Entrypoint hook 入口钩子 ====================

// Start the installer-selected slot when the running executable sits in a
// different one; returns true when the caller must exit without starting the
// app. Mirrors Python's redirect_to_active_update_slot; non-Windows always
// returns false. On Windows the state file is looked up relative to argv[0],
// mirroring Python's sys.executable default.
// 当运行中的可执行文件位于另一槽时切换到安装器选定的槽；返回 true 表示调用方
// 必须直接退出而不启动应用。镜像 Python 的 redirect_to_active_update_slot；
// 非 Windows 恒返回 false。Windows 上状态文件按 argv[0] 相对定位，对应 Python
// 的 sys.executable 默认值。
bool redirectToActiveUpdateSlot(const QStringList &arguments,
                                const QString &argv0Path);

// ==================== Preparation observer 准备观察器 ====================

// Launches and observes one inactive-slot installation, mirroring Python's
// SlotUpdatePreparation. finished fires when the state file names the target
// slot and its executable exists; failed(reason) fires on timeout. Polling
// interval and timeout match Python's constants.
// 启动并观察一次非活动槽安装，镜像 Python 的 SlotUpdatePreparation。目标槽
// 状态就绪时发出 finished；超时发出 failed(reason)。轮询间隔与超时常量与
// Python 一致。
class Preparation : public QObject {
    Q_OBJECT
public:
    explicit Preparation(QObject *parent = nullptr);
    ~Preparation() override;

    // Stage installerPath into the inactive slot without quitting. Returns
    // false (with a warning) when the platform or arguments do not allow it,
    // mirroring Python's SlotUpdatePreparation.stage. The installer launch
    // itself goes through updaterLaunch which defaults to ShellExecuteW open
    // (same contract as prism::Updater::runInstallerAndQuit); tests override
    // it via setUpdaterLaunch.
    // 把安装包暂存进非活动槽且不退出进程。平台或参数不允许时告警并返回
    // false，镜像 Python 的 SlotUpdatePreparation.stage。安装包启动经
    // updaterLaunch（默认为 ShellExecuteW open，契约同
    // prism::Updater::runInstallerAndQuit）；测试用 setUpdaterLaunch 覆盖。
    bool stage(const QString &installerPath, const QString &silentArgs,
               const QString &executablePath);

signals:
    void finished();
    void failed(QString reason);

    // Test-only seam replacing the installer launch (ShellExecuteW by
    // default), so contract tests can assert arguments without running an
    // installer. Same access level as the slots above.
    // 仅测试用的接缝，替换安装包启动（默认为 ShellExecuteW），使合同测试能在
    // 不真的运行安装包的情况下断言参数。与上方槽同一访问级别。
public:
    using Launcher = bool (*)(const QString &path, const QStringList &args);
    void setUpdaterLaunch(Launcher launcher) { m_launcher = launcher; }

private:
    static bool defaultLaunch(const QString &path, const QStringList &args);

private slots:
    void poll();

private:
    static constexpr int kPreparationPollMs = 500;
    static constexpr int kPreparationTimeoutMs = 15 * 60 * 1000;

    Launcher m_launcher = &defaultLaunch;
    QTimer *m_timer = nullptr;
    QElapsedTimer m_clock;
    bool m_preparing = false;
    bool m_nextLaunchPrepared = false;
    QString m_targetSlot;
    QString m_executablePath;
};

}  // namespace update_slots
}  // namespace prism