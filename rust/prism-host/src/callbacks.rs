// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Rust callback wrappers passed to prism's `std::function` members.
//! 传给 prism `std::function` 成员的 Rust 回调包装。
//!
//! Each wrapper owns a boxed closure and is passed to C++ as `rust::Box<T>`.
//! C++ stores it in a `std::shared_ptr` captured by the `std::function`, so
//! the closure is dropped when the owning Window/App destroys that function,
//! or when the callback is replaced.
//! 每个包装持有 boxed 闭包，以 `rust::Box<T>` 传给 C++。C++ 把它放进
//! `std::function` 捕获的 `std::shared_ptr`；Window/App 销毁该 function 或
//! 替换回调时，闭包被释放。

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::Pin;

use crate::bridge_services::ffi_services as ffi;

#[doc(hidden)]
pub struct BottomClickedCallback(Box<dyn Fn(i32) + 'static>);

impl BottomClickedCallback {
    pub(crate) fn new<F: Fn(i32) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, index: i32) {
        run_guarded("onBottomItemClicked", || (self.0)(index));
    }
}

#[doc(hidden)]
pub struct CurrentPageChangedCallback(Box<dyn Fn(i32) + 'static>);

impl CurrentPageChangedCallback {
    pub(crate) fn new<F: Fn(i32) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, index: i32) {
        run_guarded("onCurrentPageChanged", || (self.0)(index));
    }
}

#[doc(hidden)]
pub struct CaptionActionCallback(Box<dyn Fn() + 'static>);

impl CaptionActionCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("onCaptionActionTriggered", || (self.0)());
    }
}

/// Cancellable close event passed to `Window::on_closing`.
/// 传给 `Window::on_closing` 的可取消关闭事件。
pub struct CloseEvent {
    ptr: *mut ffi::WindowCloseEvent,
}

impl CloseEvent {
    /// Cancel this close and keep the window alive.
    /// 取消本次关闭，让窗口继续存活。
    pub fn ignore(&mut self) {
        // Safety: the pointer is the live event supplied by prism for the
        // duration of the callback.
        // 安全性：指针是回调期间由 prism 提供的活动事件对象。
        unsafe {
            crate::bridge_services::ffi_services::prism_close_event_ignore(Pin::new_unchecked(&mut *self.ptr));
        }
    }

    /// Let this accepted close hide the window instead of destroying it.
    /// 让本次已接受的关闭以隐藏窗口收尾，而不是销毁。
    pub fn request_hide_on_close(&mut self) {
        // Safety: same live event as `ignore`.
        // 安全性：与 `ignore` 相同的活动事件对象。
        unsafe {
            crate::bridge_services::ffi_services::prism_close_event_request_hide(Pin::new_unchecked(&mut *self.ptr));
        }
    }
}

#[doc(hidden)]
pub struct ClosingCallback(Box<dyn Fn(&mut CloseEvent) + 'static>);

impl ClosingCallback {
    pub(crate) fn new<F: Fn(&mut CloseEvent) + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, event: Pin<&mut ffi::WindowCloseEvent>) {
        // Safety: the event pointer is valid for the callback body; `CloseEvent`
        // never escapes the closure.
        // 安全性：事件指针在回调体内有效；`CloseEvent` 不会逃出闭包。
        let ptr = unsafe { event.get_unchecked_mut() as *mut ffi::WindowCloseEvent };
        let mut event = CloseEvent { ptr };
        // A panicking host callback must fail closed like prism's own C++
        // exception path (Window::dispatchClose calls ignore()); otherwise the
        // contained panic would let the close through.
        // panic 的宿主回调必须与 prism C++ 异常路径一样 fail-closed
        // （Window::dispatchClose 会调用 ignore()），否则被捕获的 panic 会放行关闭。
        if run_guarded_with("onClosing", || (self.0)(&mut event)).is_none() {
            event.ignore();
        }
    }
}

#[doc(hidden)]
pub struct PauseCallback(Box<dyn Fn() + 'static>);

impl PauseCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("onPause", || (self.0)());
    }
}

#[doc(hidden)]
pub struct ResumeCallback(Box<dyn Fn() + 'static>);

impl ResumeCallback {
    pub(crate) fn new<F: Fn() + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self) {
        run_guarded("onResume", || (self.0)());
    }
}

// A panic must never unwind across the FFI boundary; log it and keep running.
// panic 绝不能跨 FFI 边界展开；记录日志后继续运行。
pub(crate) fn run_guarded<F: FnOnce()>(name: &str, callback: F) {
    let _ = run_guarded_with(name, callback);
}

// Value-returning variant for callbacks that must produce a result at the FFI
// boundary. `None` means the callback panicked; callers must fall back to a
// neutral value instead of propagating the panic.
// 需要返回值的版本，用于必须在 FFI 边界产出结果的回调。`None` 表示回调发生
// panic；调用方必须回退到中性值，而不是传播 panic。
pub(crate) fn run_guarded_with<T, F: FnOnce() -> T>(name: &str, callback: F) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(callback)) {
        Ok(value) => Some(value),
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("non-string panic payload");
            eprintln!("prism-host: callback `{name}` panicked: {message}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::run_guarded_with;

    // The closing callback relies on `None` meaning "panicked" to fail closed.
    // 关闭回调依赖 `None` 表示“发生 panic”，以便 fail-closed。
    #[test]
    fn panic_is_contained_and_reported() {
        assert_eq!(run_guarded_with("test.ok", || 7), Some(7));
        assert_eq!(
            run_guarded_with("test.panic", || -> i32 { panic!("boom") }),
            None
        );
    }
}
