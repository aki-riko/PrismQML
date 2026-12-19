// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Updater 安装策略与双槽暂存实现 (镜像 Python install_strategy)
// 从 Updater.cpp 按职责拆分, 保持单文件低于 700 行硬上限。
#include "prism/Updater.h"
#include "UpdateSlots_p.h"

#include <QCoreApplication>
#include <QDebug>

namespace prism {

// ==================== 安装策略与双槽暂存 (镜像 Python install_strategy) ====================

bool validateInstallStrategy(const QString &value) {
    return value == QLatin1String(kInstallStrategyInPlace) ||
           value == QLatin1String(kInstallStrategyDualSlot);
}

void Updater::setInstallStrategy(const QString &strategy) {
    if (validateInstallStrategy(strategy)) {
        if (m_installStrategy != strategy)
            m_slotPreparation = nullptr;  // 重建时旧观察器随旧策略作废 (镜像 Python 构造期一次性创建)。
                                            // Reset the observer when the strategy changes so it is
                                            // rebuilt under the new one (Python creates it once at construction).
        m_installStrategy = strategy;
        ensureSlotPreparation();
        return;
    }
    qWarning() << "[Updater] 未知安装策略,回退 in_place:" << strategy;
    m_slotPreparation = nullptr;
    m_installStrategy = QLatin1String(kInstallStrategyInPlace);
}

void Updater::ensureSlotPreparation() {
    if (m_installStrategy != QLatin1String(kInstallStrategyDualSlot))
        return;
    if (m_slotPreparation)
        return;
    m_slotPreparation = new update_slots::Preparation(this);
    connect(m_slotPreparation, &update_slots::Preparation::finished, this,
            &Updater::installPreparationFinished);
    connect(m_slotPreparation, &update_slots::Preparation::failed, this,
            &Updater::installPreparationFailed);
}

// 把安装包暂存进非活动槽位而不退出本进程 (镜像 Python stageInstallerForNextLaunch)。
// Stage an installer into the inactive slot without quitting this process.
bool Updater::stageInstallerForNextLaunch(const QString &installerPath,
                                          const QString &silentArgs) {
    if (m_installStrategy != QLatin1String(kInstallStrategyDualSlot)) {
        qWarning() << "[Updater] 当前更新器未启用 Windows 双槽策略";
        return false;
    }
    ensureSlotPreparation();
    if (!m_slotPreparation) {
        qCritical() << "[Updater] Windows 双槽准备器未初始化";
        return false;
    }
    const QString executable = QCoreApplication::applicationFilePath();
    if (!m_slotPreparation->stage(installerPath, silentArgs, executable)) {
        discardCompletedDownload(installerPath);
        return false;
    }
    return true;
}
}  // namespace prism
