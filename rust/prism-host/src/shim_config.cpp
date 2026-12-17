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
#include "prism/ConfigContracts.h"

// Resolve exactly like prism::App's constructor does (cpp/src/App.cpp:85):
// an empty configured path goes through resolveConfigFilePath, which lands
// on the home-directory config (or PRISM_CONFIG_FILE_PATH). Re-resolving
// here is what makes the path match the App's, so ConfigManager::initialize
// sees an identical pair instead of a fatal conflict (its comparison is on
// the raw string, not the resolved path).
// 与 prism::App 构造（cpp/src/App.cpp:85）一致地解析：空配置路径经
// resolveConfigFilePath 落到主目录配置（或 PRISM_CONFIG_FILE_PATH）。
// 在这里重新解析才能与 App 的路径一致，使 ConfigManager::initialize
// 看到相同的一组参数而不是致命冲突（它比较的是原始字符串而非解析后路径）。
void prism_config_initialize_resolved(const QString &configPath, bool persistAppearance) {
    prism::ConfigManager::initialize(
        prism::resolveConfigFilePath(configPath), persistAppearance);
}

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

// Window type read for hosts that create their window from the config, like
// the C++ gallery. Prism stores 0/1/2; the Rust facade maps it to
// crate::WindowType (see config.rs).
// 供按配置创建窗口的宿主（如 C++ gallery 的 Rust 版）读取窗口类型。prism 存
// 0/1/2；Rust 门面在 config.rs 映射为 crate::WindowType。
int prism_config_window_type() {
    return prism::ConfigManager::instance()->windowType();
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
