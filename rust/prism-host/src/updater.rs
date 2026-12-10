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

use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt_lib::QString;

use crate::app::App;
use crate::callbacks::run_guarded;
use crate::ffi;

/// Typed facade over `prism::Updater`. The handle borrows the App, so it cannot
/// outlive it, and it is neither `Send` nor `Sync`.
/// `prism::Updater` 的类型化门面；句柄借用 App，不能比 App 活得久，且既不是
/// `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prism_host::Updater<'static>>();
/// ```
pub struct Updater<'a> {
    app: &'a mut App,
    ptr: usize,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl<'a> Updater<'a> {
    pub(crate) fn new(app: &'a mut App, ptr: usize) -> Self {
        Self {
            app,
            ptr,
            _not_send_sync: PhantomData,
        }
    }

    fn pin(&mut self) -> Pin<&mut ffi::Updater> {
        assert!(self.ptr != 0, "prism::Updater pointer is null");
        // Safety: the pointer comes from prism::App::enableAutoUpdate and the
        // App is borrowed by this handle for its whole lifetime.
        // 安全性：指针来自 prism::App::enableAutoUpdate，且本句柄在其整个生命
        // 周期内借用着 App。
        unsafe { Pin::new_unchecked(&mut *(self.ptr as *mut ffi::Updater)) }
    }

    fn raw(&self) -> &ffi::Updater {
        assert!(self.ptr != 0, "prism::Updater pointer is null");
        // Safety: same live object as `pin`, borrowed immutably.
        // 安全性：与 `pin` 相同的活动对象，此处为共享借用。
        unsafe { &*(self.ptr as *const ffi::Updater) }
    }

    /// Run the App event loop while keeping the updater handle.
    /// 在持有更新器句柄的同时运行 App 事件循环。
    pub fn exec(&mut self) -> i32 {
        self.app.exec_inner()
    }

    /// API base URL, already normalized (trailing slashes removed).
    /// 已规范化的 API 基址（去掉末尾斜杠）。
    pub fn api_base_url(&self) -> String {
        ffi::prism_updater_api_base_url(self.raw()).to_string()
    }

    /// Override the API base URL (defaults to GitHub; may also come from the
    /// `PRISMQML_UPDATER_API_BASE_URL` environment variable).
    /// 覆盖 API 基址（默认 GitHub；也可来自 `PRISMQML_UPDATER_API_BASE_URL`）。
    pub fn set_api_base_url(&mut self, api_base_url: &str) {
        ffi::prism_updater_set_api_base_url(self.pin(), &QString::from(api_base_url));
    }

    /// Repository in `owner/name` form.
    /// `owner/name` 形式的仓库。
    pub fn repository(&self) -> String {
        ffi::prism_updater_repository(self.raw()).to_string()
    }

    /// The version passed at construction.
    /// 构造时传入的当前版本。
    pub fn current_version(&self) -> String {
        ffi::prism_updater_current_version(self.raw()).to_string()
    }

    /// Whether download digests are mandatory (defaults to true).
    /// 是否强制校验下载摘要（默认 true）。
    pub fn require_artifact_digest(&self) -> bool {
        ffi::prism_updater_require_artifact_digest(self.raw())
    }

    /// Start an asynchronous release check.
    /// 发起异步版本检查。
    pub fn check_for_update(&mut self) {
        ffi::prism_updater_check_for_update(self.pin());
    }

    /// Start an asynchronous download of the given asset URL.
    /// 发起给定资产 URL 的异步下载。
    pub fn download_update(&mut self, url: &str) {
        ffi::prism_updater_download_update(self.pin(), &QString::from(url));
    }

    /// Open a URL in the system browser. Bound but not exercised by the probe.
    /// 用系统浏览器打开 URL。已绑定，但探针不调用。
    pub fn open_in_browser(&mut self, url: &str) -> bool {
        ffi::prism_updater_open_in_browser(self.pin(), &QString::from(url))
    }

    /// Launch an installer and quit. Bound but not exercised by the probe.
    /// 启动安装包并退出。已绑定，但探针不调用。
    pub fn run_installer_and_quit(&mut self, installer_path: &str, silent_args: &str) -> bool {
        ffi::prism_updater_run_installer_and_quit(
            self.pin(),
            &QString::from(installer_path),
            &QString::from(silent_args),
        )
    }

    pub fn on_update_available<F>(&self, callback: F) -> bool
    where
        F: Fn(&str, &str, &str, &str) + 'static,
    {
        ffi::prism_updater_set_update_available_callback(
            self.raw(),
            Box::new(UpdateAvailableCallback::new(callback)),
        )
    }

    pub fn on_up_to_date<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        ffi::prism_updater_set_up_to_date_callback(
            self.raw(),
            Box::new(UpToDateCallback::new(callback)),
        )
    }

    pub fn on_check_failed<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        ffi::prism_updater_set_check_failed_callback(
            self.raw(),
            Box::new(CheckFailedCallback::new(callback)),
        )
    }

    pub fn on_download_progress<F>(&self, callback: F) -> bool
    where
        F: Fn(i64, i64) + 'static,
    {
        ffi::prism_updater_set_download_progress_callback(
            self.raw(),
            Box::new(DownloadProgressCallback::new(callback)),
        )
    }

    pub fn on_download_finished<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        ffi::prism_updater_set_download_finished_callback(
            self.raw(),
            Box::new(DownloadFinishedCallback::new(callback)),
        )
    }

    pub fn on_download_failed<F>(&self, callback: F) -> bool
    where
        F: Fn(&str) + 'static,
    {
        ffi::prism_updater_set_download_failed_callback(
            self.raw(),
            Box::new(DownloadFailedCallback::new(callback)),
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
