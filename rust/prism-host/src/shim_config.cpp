// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// ConfigManager facade for the Rust host: typed reads/writes over the process
// singleton plus the persistence-wait boundary used by restart probes.
// Rust 宿主的 ConfigManager 门面：在进程单例上做类型化读写，并暴露重启探针
// 所需的持久化等待边界。

#include "prism_host_shim.h"

#include "prism/ConfigManager.h"

// The singleton is created here (or re-attached when the path and appearance
// flag match the running App). A conflicting second initialization is fatal by
// prism's own contract; callers must pass the same values the App was built with.
// 单例在这里创建（路径与外观开关和运行中的 App 一致时则复用）。第二次初始化
// 若参数冲突，prism 自身会按契约终止进程；调用方必须传入与 App 一致的参数。
void prism_config_initialize(const QString &configPath, bool persistAppearance) {
    prism::ConfigManager::initialize(configPath, persistAppearance);
}

QString prism_config_path() {
    return prism::ConfigManager::instance()->getConfigPath();
}

bool prism_config_appearance_persistence_enabled() {
    return prism::ConfigManager::instance()->appearancePersistenceEnabled();
}

bool prism_config_persistence_pending() {
    return prism::ConfigManager::instance()->persistencePending();
}

bool prism_config_wait_for_persistence(int timeoutMs) {
    return prism::ConfigManager::instance()->waitForPersistence(timeoutMs);
}

QString prism_config_theme() {
    return prism::ConfigManager::instance()->theme();
}

void prism_config_set_theme(const QString &value) {
    prism::ConfigManager::instance()->setTheme(value);
}

bool prism_config_lazy_loading() {
    return prism::ConfigManager::instance()->lazyLoading();
}

void prism_config_set_lazy_loading(bool value) {
    prism::ConfigManager::instance()->setLazyLoading(value);
}

QString prism_config_accent_color() {
    return prism::ConfigManager::instance()->accentColor();
}

void prism_config_set_accent_color(const QString &value) {
    prism::ConfigManager::instance()->setAccentColor(value);
}
