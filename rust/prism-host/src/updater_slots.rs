// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Installer-strategy support for the Rust host's `Updater` facade. The C++
//! `prism::Updater` carries no strategy concept and no dual-slot staging, so
//! this module owns the Python-parity pieces that live outside it: strategy
//! validation, the release-cache capability answer, and the
//! `stage_installer_for_next_launch` entry point. Staging itself mirrors
//! Python's `SlotUpdatePreparation.stage` contract (install into the inactive
//! slot without quitting) and is implemented for Windows in
//! `updater_slots_windows`; other platforms warn and return false, the same
//! platform split Python has.
//! Rust 宿主 `Updater` 门面的安装策略支持。C++ 的 `prism::Updater` 既无策略
//! 概念也无双槽暂存，因此本模块持有位于其外的 Python 对齐部分：策略校验、
//! 发布缓存能力答复，以及 `stage_installer_for_next_launch` 入口。暂存本身
//! 镜像 Python 的 `SlotUpdatePreparation.stage` 契约（装进非活动槽位而不退出
//! 进程），Windows 实现在 `updater_slots_windows`；其余平台告警并返回 false，
//! 与 Python 相同的平台划分。

/// Default strategy string, matching Python's `"in_place"` default.
/// 默认策略字符串，与 Python 的 `"in_place"` 默认值一致。
pub(crate) const INSTALL_STRATEGY_IN_PLACE: &str = "in_place";

/// Dual-slot strategy string, matching Python's `"dual_slot"`.
/// 双槽策略字符串，与 Python 的 `"dual_slot"` 一致。
pub(crate) const INSTALL_STRATEGY_DUAL_SLOT: &str = "dual_slot";

/// Validate one strategy string against Python's accepted set.
/// 按 Python 接受的集合校验一个策略字符串。
pub(crate) fn validate_install_strategy(value: &str) -> bool {
    value == INSTALL_STRATEGY_IN_PLACE || value == INSTALL_STRATEGY_DUAL_SLOT
}

thread_local! {
    /// The strategy of the updater currently being staged. `App::new` allows
    /// only one App per process, so a single thread-local slot is exact.
    /// 当前正在暂存的更新器策略。`App::new` 每进程只允许一个 App，因此单个
    /// 线程本地槽位是精确的。
    static ACTIVE_STRATEGY: std::cell::RefCell<String> =
        const { std::cell::RefCell::new(String::new()) };
}

pub(crate) fn set_active_strategy(strategy: &str) {
    ACTIVE_STRATEGY.with(|slot| *slot.borrow_mut() = strategy.to_owned());
}

pub(crate) fn active_strategy() -> String {
    ACTIVE_STRATEGY.with(|slot| slot.borrow().clone())
}

/// The C++ updater performs neither ETag conditional requests nor a local
/// cache file, unlike Python's ReleaseCache; report the honest capability.
/// 与 Python 的 ReleaseCache 不同，C++ 更新器既不做 ETag 条件请求也没有本地
/// 缓存文件；如实报告该能力。
pub(crate) fn supports_release_cache() -> bool {
    false
}

/// Stage an installer for the next launch. Mirrors Python's
/// `Updater.stageInstallerForNextLaunch`: when the strategy is not
/// `"dual_slot"` it warns and returns false without touching anything; the
/// dual-slot preparation itself is Windows-only.
/// 把安装包暂存到下次启动。镜像 Python 的
/// `Updater.stageInstallerForNextLaunch`：策略不是 `"dual_slot"` 时告警并直接
/// 返回 false、不做任何事；双槽准备只有 Windows 实现。
pub(crate) fn stage_installer(installer_path: &str, silent_args: &str) -> bool {
    let strategy = active_strategy();
    if strategy != INSTALL_STRATEGY_DUAL_SLOT {
        eprintln!(
            "prism-host: updater warning: stage_installer_for_next_launch \
             requires install_strategy \"dual_slot\" (current: {strategy})"
        );
        return false;
    }
    #[cfg(windows)]
    {
        crate::updater_slots_windows::stage_windows_installer(installer_path, silent_args)
    }
    #[cfg(not(windows))]
    {
        let _ = (installer_path, silent_args);
        eprintln!(
            "prism-host: updater warning: dual-slot staging is Windows-only"
        );
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Strategy validation must accept exactly Python's two values.
    // 策略校验必须恰好接受 Python 的两个取值。
    #[test]
    fn validates_python_strategy_set() {
        assert!(validate_install_strategy(INSTALL_STRATEGY_IN_PLACE));
        assert!(validate_install_strategy(INSTALL_STRATEGY_DUAL_SLOT));
        assert!(!validate_install_strategy(""));
        assert!(!validate_install_strategy("InPlace"));
        assert!(!validate_install_strategy("triple_slot"));
    }

    // In-place updaters refuse staging with a warning instead of launching.
    // in_place 更新器拒绝暂存并告警，而不是启动安装器。
    #[test]
    fn in_place_stage_is_refused() {
        set_active_strategy(INSTALL_STRATEGY_IN_PLACE);
        assert!(!stage_installer("does-not-matter.exe", ""));
        set_active_strategy(INSTALL_STRATEGY_DUAL_SLOT);
        assert_eq!(active_strategy(), INSTALL_STRATEGY_DUAL_SLOT);
        set_active_strategy(INSTALL_STRATEGY_IN_PLACE);
    }

    // The honest release-cache answer for the C++ updater.
    // C++ 更新器的如实发布缓存答复。
    #[test]
    fn release_cache_capability_is_false() {
        assert!(!supports_release_cache());
    }
}