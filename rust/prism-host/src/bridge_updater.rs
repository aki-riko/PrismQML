// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Third cxx-qt bridge carrying the Updater surface. Split from `bridge.rs`
//! so both stay under the 700-line hard limit; cxx merges every module of a
//! crate into one C++ translation unit, so the generated prototypes agree.
//! Every opaque type used here is re-declared inside this module because cxx
//! gives each declaration its own Rust type per module — importing another
//! module's type fails with "unsupported type" at a parameter position.
//! 第三个 cxx-qt 桥接，承载 Updater 接口面。从 `bridge.rs` 拆出使两者都低于
//! 700 行硬上限；cxx 把一个 crate 的所有模块合并进同一个 C++ 翻译单元，因此
//! 生成的原型一致。此处用到的每个不透明类型都在本模块内重新声明，因为 cxx 为
//! 每模块的每条声明生成各自的 Rust 类型——在参数位置导入另一模块的类型会报
//! "unsupported type"。

// cxx gives every bridge module its own Rust type per declaration, so the
// opaque types used here must be this module's own; the typed facades pass
// raw addresses across instead of these references. See README.
// cxx 为每个桥接模块的每条声明生成各自的 Rust 类型，因此此处用到的不透明类型
// 必须属于本模块；类型化门面改以裸地址过界而非传这些引用。见 README。

#[allow(unused_imports)]
use std::pin::Pin;

// The callback structs live with the typed Updater facade; importing them here
// is what makes the bridge's `super::` lookup resolve for this module.
// 回调结构体与类型化 Updater 门面同处；在此导入即让本模块桥接的 `super::`
// 查找得以解析。
use crate::updater::{
    CheckFailedCallback, DownloadFailedCallback, DownloadFinishedCallback,
    DownloadProgressCallback, PreparationFailedCallback, PreparationFinishedCallback,
    UpdateAvailableCallback, UpToDateCallback,
};

#[cxx_qt::bridge]
pub(crate) mod ffi_updater {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        // Both opaque types are declared by their own module and aliased in
        // here, because a bare re-declaration would hand this module a second
        // Rust type for the same C++ class and every typed call would then
        // fail to match ("expected `ffi_updater::App`, found `bridge::ffi::App`").
        // 两个不透明类型由各自的模块声明并在此取别名，因为重新裸声明会让本模块
        // 为同一 C++ 类得到第二个 Rust 类型，随后每次类型化调用都无法匹配
        // （"expected `ffi_updater::App`, found `bridge::ffi::App`"）。
        include!("prism/App.h");
        #[namespace = "prism"]
        type App;

        include!("prism/Updater.h");
        #[namespace = "prism"]
        type Updater;
        include!("prism_host_shim.h");

        // The App arrives as a raw address: cxx gives each bridge module its
        // own Rust type for prism::App, so sharing this module's declaration
        // with the App facade in bridge.rs would need a cast at every call
        // site, while an address needs none. Same convention as the
        // application-root bridge (bridge_root.rs).
        // App 以裸地址传入：cxx 为每个桥接模块生成各自的 prism::App Rust 类型，
        // 因此与本模块共享 bridge.rs 中 App 门面的声明会在每个调用点都需要一次
        // 转换，而地址不需要。与应用根桥接（bridge_root.rs）同一惯例。
        unsafe fn prism_app_enable_auto_update(
            app_address: usize,
            repo: &QString,
            current_version: &QString,
            asset_keyword: &QString,
        ) -> *mut Updater;
        fn prism_updater_set_api_base_url(updater: Pin<&mut Updater>, url: &QString);
        fn prism_updater_api_base_url(updater: &Updater) -> QString;
        fn prism_updater_repository(updater: &Updater) -> QString;
        fn prism_updater_current_version(updater: &Updater) -> QString;
        fn prism_updater_require_artifact_digest(updater: &Updater) -> bool;
        // Write the digest policy (prism::Updater::setRequireArtifactDigest),
        // mirroring Python's set_require_artifact_digest.
        // 写入摘要策略（prism::Updater::setRequireArtifactDigest），镜像 Python
        // 的 set_require_artifact_digest。
        fn prism_updater_set_require_artifact_digest(
            updater: Pin<&mut Updater>,
            required: bool,
        );
        fn prism_updater_check_for_update(updater: Pin<&mut Updater>);
        fn prism_updater_download_update(updater: Pin<&mut Updater>, url: &QString);
        fn prism_updater_open_in_browser(updater: Pin<&mut Updater>, url: &QString) -> bool;
        fn prism_updater_run_installer_and_quit(
            updater: Pin<&mut Updater>,
            installer_path: &QString,
            silent_args: &QString,
        ) -> bool;
        fn prism_updater_set_update_available_callback(
            updater: &Updater,
            callback: Box<UpdateAvailableCallback>,
        ) -> bool;
        fn prism_updater_set_up_to_date_callback(
            updater: &Updater,
            callback: Box<UpToDateCallback>,
        ) -> bool;
        fn prism_updater_set_check_failed_callback(
            updater: &Updater,
            callback: Box<CheckFailedCallback>,
        ) -> bool;
        fn prism_updater_set_download_progress_callback(
            updater: &Updater,
            callback: Box<DownloadProgressCallback>,
        ) -> bool;
        fn prism_updater_set_download_finished_callback(
            updater: &Updater,
            callback: Box<DownloadFinishedCallback>,
        ) -> bool;
        fn prism_updater_set_download_failed_callback(
            updater: &Updater,
            callback: Box<DownloadFailedCallback>,
        ) -> bool;

        // Install-strategy support (stage-2 parity): validate one strategy
        // string, set it on the updater, stage an installer into the inactive
        // slot for the next launch, and listen to the dual-slot preparation
        // signals. Implemented over prism::Updater / update_slots in
        // shim_services.cpp.
        // 安装策略支持（阶段 2 对齐）：校验策略字符串、在更新器上设置策略、
        // 把安装包暂存进非活动槽供下次启动，以及监听双槽准备信号。实现位于
        // shim_services.cpp，构建在 prism::Updater / update_slots 之上。
        fn prism_updater_install_strategy(strategy: &QString) -> bool;
        fn prism_updater_get_install_strategy(updater: &Updater) -> QString;
        fn prism_updater_set_install_strategy(updater: &Updater, strategy: &QString);
        fn prism_updater_stage_installer_for_next_launch(
            updater: &Updater,
            installer_path: &QString,
            silent_args: &QString,
        ) -> bool;
        fn prism_updater_set_preparation_finished_callback(
            updater: &Updater,
            callback: Box<PreparationFinishedCallback>,
        ) -> bool;
        fn prism_updater_set_preparation_failed_callback(
            updater: &Updater,
            callback: Box<PreparationFailedCallback>,
        ) -> bool;

        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_install_browser_handler() -> bool;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_uninstall_browser_handler();
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_captured_browser_url() -> QString;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_browser_handler_invocations() -> i32;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_browser_handler_installed() -> bool;
        #[cfg(feature = "selfcheck")]
        fn prism_host_selfcheck_post_updater_check(updater: Pin<&mut Updater>) -> bool;

    }

    extern "Rust" {
        type UpdateAvailableCallback;
        fn call(
            self: &UpdateAvailableCallback,
            version: &QString,
            notes: &QString,
            download_url: &QString,
            html_url: &QString,
        );
        type UpToDateCallback;
        fn call(self: &UpToDateCallback, current_version: &QString);

        type CheckFailedCallback;
        fn call(self: &CheckFailedCallback, error: &QString);

        type DownloadProgressCallback;
        fn call(self: &DownloadProgressCallback, received: i64, total: i64);

        type DownloadFinishedCallback;
        fn call(self: &DownloadFinishedCallback, local_path: &QString);

        type DownloadFailedCallback;
        fn call(self: &DownloadFailedCallback, error: &QString);

        type PreparationFinishedCallback;
        fn call(self: &PreparationFinishedCallback);

        type PreparationFailedCallback;
        fn call(self: &PreparationFailedCallback, reason: &QString);
    }
}
