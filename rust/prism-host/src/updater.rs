// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facade over `prism::Updater`.
//! `prism::Updater` 的类型化门面。
//!
//! Signal listeners are attached with `QObject::connect` on the C++ side and
//! live until the updater (owned by the App) is destroyed. Registering the
//! same signal again adds another listener, matching Qt signal semantics.
//! 信号监听通过 C++ 侧 `QObject::connect` 挂接，存活到 App 拥有的更新器被
//! 销毁；重复注册同一信号会追加监听器，与 Qt 信号语义一致。

use std::cell::RefCell;
use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt_lib::QString;

use crate::app::App;
use crate::callbacks::run_guarded;

/// Typed facade over `prism::Updater`. The handle borrows the App, so it cannot
/// outlive it, and it is neither `Send` nor `Sync`.
/// `prism::Updater` 的类型化门面；句柄借用 App，不能比 App 活得久，且既不是
/// `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::Updater<'static>>();
/// ```
pub struct Updater<'a> {
    app: &'a mut App,
    ptr: usize,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl<'a> Updater<'a> {
    pub(crate) fn new(app: &'a mut App, ptr: usize, install_strategy: &str) -> Self {
        // Push the validated strategy onto the C++ updater before the handle
        // is handed back; the C++ side owns the strategy from here on.
        // 在交回句柄前把已校验的策略写到 C++ 更新器上；此后策略归 C++ 侧所有。
        crate::bridge_updater::ffi_updater::prism_updater_set_install_strategy(
            unsafe {
                &*(ptr as *const crate::bridge_updater::ffi_updater::Updater)
            },
            &QString::from(install_strategy),
        );
        Self {
            app,
            ptr,
            _not_send_sync: PhantomData,
        }
    }

    fn pin(&mut self) -> Pin<&mut crate::bridge_updater::ffi_updater::Updater> {
        assert!(self.ptr != 0, "prism::Updater pointer is null");
        // Safety: the pointer comes from prism::App::enableAutoUpdate and the
        // App is borrowed by this handle for its whole lifetime. The two
        // bridge modules each declare their own zero-sized Rust type over the
        // same C++ class (cxx gives every module a private type per
        // declaration), so the cast bridges them.
        // 安全性：指针来自 prism::App::enableAutoUpdate，且本句柄在其整个生命
        // 周期内借用着 App。两个桥接模块各自为同一 C++ 类声明自己的零大小
        // Rust 类型（cxx 为每模块的每条声明生成私有类型），因此该转换在两者间
        // 转接。
        unsafe {
            Pin::new_unchecked(&mut *(self.ptr
                as *mut crate::bridge_updater::ffi_updater::Updater))
        }
    }

    fn raw(&self) -> &crate::bridge_updater::ffi_updater::Updater {
        assert!(self.ptr != 0, "prism::Updater pointer is null");
        // Safety: same live object as `pin`, borrowed immutably; see the cast
        // note there.
        // 安全性：与 `pin` 相同的活动对象，此处为共享借用；转换说明见上。
        unsafe { &*(self.ptr as *const crate::bridge_updater::ffi_updater::Updater) }
    }

    /// Run the App event loop while keeping the updater handle.
    /// 在持有更新器句柄的同时运行 App 事件循环。
    pub fn exec(&mut self) -> i32 {
        self.app.exec_inner()
    }

    /// API base URL, already normalized (trailing slashes removed).
    /// 已规范化的 API 基址（去掉末尾斜杠）。
    pub fn api_base_url(&self) -> String {
        crate::bridge_updater::ffi_updater::prism_updater_api_base_url(self.raw()).to_string()
    }

    /// Override the API base URL (defaults to GitHub; may also come from the
    /// `PRISMQML_UPDATER_API_BASE_URL` environment variable).
    /// 覆盖 API 基址（默认 GitHub；也可来自 `PRISMQML_UPDATER_API_BASE_URL`）。
    pub fn set_api_base_url(&mut self, api_base_url: &str) {
        crate::bridge_updater::ffi_updater::prism_updater_set_api_base_url(self.pin(), &QString::from(api_base_url));
    }

    /// Repository in `owner/name` form.
    /// `owner/name` 形式的仓库。
    pub fn repository(&self) -> String {
        crate::bridge_updater::ffi_updater::prism_updater_repository(self.raw()).to_string()
    }

    /// The version passed at construction.
    /// 构造时传入的当前版本。
    pub fn current_version(&self) -> String {
        crate::bridge_updater::ffi_updater::prism_updater_current_version(self.raw()).to_string()
    }

    /// Whether download digests are mandatory (defaults to true).
    /// 是否强制校验下载摘要（默认 true）。
    pub fn require_artifact_digest(&self) -> bool {
        crate::bridge_updater::ffi_updater::prism_updater_require_artifact_digest(self.raw())
    }

    /// Set whether download digests are mandatory, mirroring Python's
    /// `set_require_artifact_digest` (trusted host code only, like Python).
    /// 设置是否强制校验下载摘要，镜像 Python 的 `set_require_artifact_digest`
    /// （仅可信宿主代码设置，与 Python 一致）。
    pub fn set_require_artifact_digest(&mut self, required: bool) {
        crate::bridge_updater::ffi_updater::prism_updater_set_require_artifact_digest(self.pin(), required);
    }

    /// The installer strategy this updater runs under, mirroring Python's
    /// `installStrategy` property (`"in_place"` or `"dual_slot"`). Stored on
    /// the C++ `prism::Updater` itself.
    /// 本更新器使用的安装策略，镜像 Python 的 `installStrategy` 属性
    /// （`"in_place"` 或 `"dual_slot"`）。存放在 C++ 的 `prism::Updater` 本体上。
    pub fn install_strategy(&self) -> String {
        crate::bridge_updater::ffi_updater::prism_updater_get_install_strategy(self.raw())
            .to_string()
    }

    /// Stage an installer into the inactive slot for the next launch without
    /// quitting this process (Windows only). Mirrors Python's
    /// `stageInstallerForNextLaunch`: returns false with a warning while the
    /// updater runs under `"in_place"`, exactly like Python when
    /// `install_strategy != "dual_slot"`. The C++ updater owns the
    /// dual-slot rules (one shared implementation for both hosts).
    /// 把安装包暂存到非活动槽位供下次启动使用而不退出本进程（仅 Windows）。
    /// 镜像 Python 的 `stageInstallerForNextLaunch`：更新器运行在
    /// `"in_place"` 下时告警并返回 false，与 Python 在
    /// `install_strategy != "dual_slot"` 时的行为一致。双槽规则由 C++ 更新器
    /// 本体持有（两个宿主共用同一实现）。
    pub fn stage_installer_for_next_launch(
        &mut self,
        installer_path: &str,
        silent_args: &str,
    ) -> bool {
        crate::bridge_updater::ffi_updater::prism_updater_stage_installer_for_next_launch(
            self.raw(),
            &QString::from(installer_path),
            &QString::from(silent_args),
        )
    }

    /// Whether the host implements release caching (ETag conditional requests
    /// plus a local cache file), mirroring Python's
    /// `supports_release_cache = True` class attribute. The C++ `prism`
    /// updater performs neither, so this reports `false`; Python hosts report
    /// `true`.
    /// 宿主是否实现了发布缓存（ETag 条件请求加本地缓存文件），镜像 Python 的
    /// 类属性 `supports_release_cache = True`。C++ 的 `prism` 更新器两者都不
    /// 做，因此这里报告 `false`；Python 宿主报告 `true`。
    pub fn supports_release_cache(&self) -> bool {
        // The C++ updater performs neither ETag conditional requests nor a
        // local cache file, unlike Python's ReleaseCache; report the honest
        // capability.
        // 与 Python 的 ReleaseCache 不同，C++ 更新器既不做 ETag 条件请求也没有
        // 本地缓存文件；如实报告该能力。
        false
    }

    /// Start an asynchronous release check.
    /// 发起异步版本检查。
    pub fn check_for_update(&mut self) {
        crate::bridge_updater::ffi_updater::prism_updater_check_for_update(self.pin());
    }

    /// Start an asynchronous download of the given asset URL.
    /// 发起给定资产 URL 的异步下载。
    pub fn download_update(&mut self, url: &str) {
        crate::bridge_updater::ffi_updater::prism_updater_download_update(self.pin(), &QString::from(url));
    }

    /// Open a URL in the system browser. The selfcheck runtime probe
    /// intercepts the `https` scheme, so verification never opens a browser.
    /// 用系统浏览器打开 URL。selfcheck 运行时探针会拦截 `https` scheme，因此
    /// 验证过程不会打开浏览器。
    pub fn open_in_browser(&mut self, url: &str) -> bool {
        crate::bridge_updater::ffi_updater::prism_updater_open_in_browser(self.pin(), &QString::from(url))
    }

    /// Launch an installer and quit. The selfcheck runtime probe exercises it
    /// with a fake installer that writes a marker file.
    /// 启动安装包并退出。selfcheck 运行时探针用写入标记文件的假安装包验证它。
    pub fn run_installer_and_quit(&mut self, installer_path: &str, silent_args: &str) -> bool {
        crate::bridge_updater::ffi_updater::prism_updater_run_installer_and_quit(
            self.pin(),
            &QString::from(installer_path),
            &QString::from(silent_args),
        )
    }

    /// Raw handle for the selfcheck runtime probe. It stays valid while this
    /// `Updater` borrows the `App`; the probe uses it from a `'static` signal
    /// callback, where the facade itself cannot be borrowed.
    /// 供 selfcheck 运行时探针使用的原始句柄。本 `Updater` 借用 `App` 期间句柄
    /// 有效；探针在 `'static` 信号回调里使用它，因为那时无法借用门面本身。
    #[cfg(feature = "selfcheck")]
    pub fn selfcheck_handle(&self) -> usize {
        self.ptr
    }

    /// Queue `check_for_update` so it runs inside the event loop. Probe only.
    /// 把 `check_for_update` 排入事件循环。仅探针使用。
    #[cfg(feature = "selfcheck")]
    pub(crate) fn selfcheck_schedule_check(&mut self) -> bool {
        crate::bridge_updater::ffi_updater::prism_host_selfcheck_post_updater_check(self.pin())
    }

    pub fn on_update_available<F>(&self, callback: F) -> bool
    where
        F: Fn(&str, &str, &str, &str) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_update_available_callback(
            self.raw(),
            Box::new(UpdateAvailableCallback::new(callback)),
        )
    }

    pub fn on_up_to_date<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_up_to_date_callback(
            self.raw(),
            Box::new(UpToDateCallback::new(callback)),
        )
    }

    pub fn on_check_failed<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_check_failed_callback(
            self.raw(),
            Box::new(CheckFailedCallback::new(callback)),
        )
    }

    pub fn on_download_progress<F>(&self, callback: F) -> bool
    where
        F: Fn(i64, i64) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_download_progress_callback(
            self.raw(),
            Box::new(DownloadProgressCallback::new(callback)),
        )
    }

    pub fn on_download_finished<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_download_finished_callback(
            self.raw(),
            Box::new(DownloadFinishedCallback::new(callback)),
        )
    }

    pub fn on_download_failed<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_download_failed_callback(
            self.raw(),
            Box::new(DownloadFailedCallback::new(callback)),
        )
    }

    /// Listen for dual-slot preparation finishing: the next launch will
    /// switch to the newly installed slot. Mirrors Python's
    /// `installPreparationFinished` signal.
    /// 监听双槽准备完成：下次启动将切换到新装的槽位。镜像 Python 的
    /// `installPreparationFinished` 信号。
    pub fn on_install_preparation_finished<F>(&self, callback: F) -> bool
    where
        F: FnMut() + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_preparation_finished_callback(
            self.raw(),
            Box::new(PreparationFinishedCallback::new(callback)),
        )
    }

    /// Listen for a dual-slot preparation failing, with the reason. Mirrors
    /// Python's `installPreparationFailed` signal.
    /// 监听双槽准备失败并给出原因。镜像 Python 的
    /// `installPreparationFailed` 信号。
    pub fn on_install_preparation_failed<F>(&self, callback: F) -> bool
    where
        F: FnMut(&str) + 'static,
    {
        crate::bridge_updater::ffi_updater::prism_updater_set_preparation_failed_callback(
            self.raw(),
            Box::new(PreparationFailedCallback::new(callback)),
        )
    }
}

#[doc(hidden)]
pub struct UpdateAvailableCallback(
    Box<dyn Fn(&str, &str, &str, &str) + 'static>,
);

impl UpdateAvailableCallback {
    pub(crate) fn new<F: Fn(&str, &str, &str, &str) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(
        &self,
        version: &QString,
        notes: &QString,
        download_url: &QString,
        html_url: &QString,
    ) {
        let version = version.to_string();
        let notes = notes.to_string();
        let download_url = download_url.to_string();
        let html_url = html_url.to_string();
        run_guarded("updater.updateAvailable", || {
            (self.0)(&version, &notes, &download_url, &html_url)
        });
    }
}

#[doc(hidden)]
pub struct UpToDateCallback(Box<dyn Fn(&str) + 'static>);

impl UpToDateCallback {
    pub(crate) fn new<F: Fn(&str) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, current_version: &QString) {
        let current_version = current_version.to_string();
        run_guarded("updater.upToDate", || (self.0)(&current_version));
    }
}

#[doc(hidden)]
pub struct CheckFailedCallback(Box<dyn Fn(&str) + 'static>);

impl CheckFailedCallback {
    pub(crate) fn new<F: Fn(&str) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, error: &QString) {
        let error = error.to_string();
        run_guarded("updater.checkFailed", || (self.0)(&error));
    }
}

#[doc(hidden)]
pub struct DownloadProgressCallback(Box<dyn Fn(i64, i64) + 'static>);

impl DownloadProgressCallback {
    pub(crate) fn new<F: Fn(i64, i64) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, received: i64, total: i64) {
        run_guarded("updater.downloadProgress", || (self.0)(received, total));
    }
}

#[doc(hidden)]
pub struct DownloadFinishedCallback(Box<dyn Fn(&str) + 'static>);

impl DownloadFinishedCallback {
    pub(crate) fn new<F: Fn(&str) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, local_path: &QString) {
        let local_path = local_path.to_string();
        run_guarded("updater.downloadFinished", || (self.0)(&local_path));
    }
}

#[doc(hidden)]
pub struct DownloadFailedCallback(Box<dyn Fn(&str) + 'static>);

impl DownloadFailedCallback {
    pub(crate) fn new<F: Fn(&str) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, error: &QString) {
        let error = error.to_string();
        run_guarded("updater.downloadFailed", || (self.0)(&error));
    }
}

#[doc(hidden)]
pub struct PreparationFinishedCallback(RefCell<Box<dyn FnMut() + 'static>>);

impl PreparationFinishedCallback {
    pub(crate) fn new<F: FnMut() + 'static>(callback: F) -> Self {
        Self(RefCell::new(Box::new(callback)))
    }

    pub(crate) fn call(&self) {
        let mut callback = self.0.borrow_mut();
        run_guarded("updater.installPreparationFinished", || (*callback)());
    }
}

#[doc(hidden)]
pub struct PreparationFailedCallback(RefCell<Box<dyn FnMut(&str) + 'static>>);

impl PreparationFailedCallback {
    pub(crate) fn new<F: FnMut(&str) + 'static>(callback: F) -> Self {
        Self(RefCell::new(Box::new(callback)))
    }

    pub(crate) fn call(&self, reason: &QString) {
        let reason = reason.to_string();
        let mut callback = self.0.borrow_mut();
        run_guarded("updater.installPreparationFailed", || (*callback)(&reason));
    }
}
