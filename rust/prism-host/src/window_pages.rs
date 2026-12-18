// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Lazy-loading state and the queued page-creation queue behind
//! [`crate::Window`]'s page methods. Kept apart from the window facade so the
//! scheduling behaviour has one home.
//! [`crate::Window`] 页面方法背后的懒加载状态与排队建页队列。与窗口门面分开存放，
//! 使调度行为只有一个归属地。

use std::pin::Pin;

// The Window handle this queue hands over is the same one window.rs holds,
// and prism_window_ensure_page / prism_window_has_page are declared in
// bridge.rs, so both resolve through that module.
// 本队列交出的 Window 句柄与 window.rs 所持为同一类型，而
// prism_window_ensure_page / prism_window_has_page 声明在 bridge.rs 中，
// 故两者都经该模块解析。
use crate::ffi;

/// Whether lazy page loading is on. Host-side mirror of the shell's
/// `lazyLoading` property; gates [`QueuedPages::queue`].
/// 懒加载是否开启。外壳 `lazyLoading` 属性的宿主侧镜像；为
/// [`QueuedPages::queue`] 把关。
pub(crate) struct LazyLoadingState {
    pub enabled: bool,
    /// Indices waiting for creation, in queue order. 等待创建的索引，按队列顺序。
    pub queue: Vec<i32>,
}

impl Default for LazyLoadingState {
    fn default() -> Self {
        Self { enabled: false, queue: Vec::new() }
    }
}

/// Diagnostic view of the queued-page list, returned by
/// [`crate::Window::queued_page_creation_state`].
/// 排队页面列表的诊断视图，由 [`crate::Window::queued_page_creation_state`] 返回。
pub struct QueuedPageCreationState<'a> {
    lazy_loading: bool,
    queued: &'a [i32],
}

impl QueuedPageCreationState<'_> {
    /// Whether lazy loading is enabled. 懒加载是否启用。
    pub fn lazy_loading(&self) -> bool {
        self.lazy_loading
    }

    /// The queued indices in queue order. 按队列顺序的已排队索引。
    pub fn queued(&self) -> &[i32] {
        self.queued
    }
}

impl LazyLoadingState {
    /// Diagnostic view of this state: whether lazy loading is on and which
    /// indices are queued, in queue order.
    /// 本状态的诊断视图：懒加载是否开启，以及按队列顺序的已排队索引。
    pub(crate) fn state_view(&self) -> QueuedPageCreationState<'_> {
        QueuedPageCreationState {
            lazy_loading: self.enabled,
            queued: &self.queue,
        }
    }
}

/// Everything the window facade does with lazy loading and the queue. It holds
/// the window as a raw address rather than a `Pin<&mut _>` so each method can
/// reach the C++ host through the same FFI the facade uses while still mutating
/// its own state; none of them reads the App. The caller keeps the `prism::Window`
/// alive for as long as this borrow lives, exactly as the facade's own `pin()`
/// contract requires.
/// 窗口门面对懒加载与队列所做的一切。它以裸地址而非 `Pin<&mut _>` 持有窗口，因此
/// 每个方法都能经门面所用的同一 FFI 到达 C++ 宿主，同时仍能改自己的状态；它们都
/// 不读 App。调用方须让 `prism::Window` 在本借用存活期间保持有效，正如门面自身
/// `pin()` 的契约所要求。
pub(crate) struct QueuedPages<'w> {
    state: &'w mut LazyLoadingState,
    window_ptr: usize,
    current_index: i32,
}

impl<'w> QueuedPages<'w> {
    pub(crate) fn new(
        state: &'w mut LazyLoadingState,
        window_ptr: usize,
        current_index: i32,
    ) -> Self {
        Self { state, window_ptr, current_index }
    }

    /// One FFI call against the C++ window. Safety: `window_ptr` comes from the
    /// facade's `create_window`, which owns the object for the whole borrow.
    /// 对 C++ 窗口发起一次 FFI 调用。安全性：`window_ptr` 来自门面的
    /// `create_window`，它在整个借用期间持有该对象。
    unsafe fn call<T>(&self, f: impl FnOnce(Pin<&mut ffi::Window>) -> T) -> T {
        // Safety: the reference is created fresh for this call and never outlives
        // it; no other code holds the window across the FFI function.
        // 安全性：该引用为本次调用新建且绝不活过它；FFI 函数期间没有其他地方
        // 持有这个窗口。
        f(Pin::new_unchecked(&mut *(self.window_ptr as *mut ffi::Window)))
    }

    /// Enable or disable lazy page loading, mirroring Python's
    /// `Window.setLazyLoading` (property write plus host-side state used by
    /// the queue gate below).
    /// 启用或停用页面懒加载，镜像 Python 的 `Window.setLazyLoading`（属性写入
    /// 加上宿主侧状态，供下方队列门槛使用）。
    pub fn set_enabled(&mut self, enabled: bool) {
        self.state.enabled = enabled;
    }

    /// Queue one page for creation without navigating to it. The C++ host
    /// performs the creation (`prism::Window::ensurePageVisible`) on the next
    /// event-loop turn — see [`crate::Window::pump_events`]; there is no
    /// frame-budget scheduler here, so a queued index is not held under a timed
    /// budget the way Python holds it. See the README difference table and
    /// docs/rust-host-plan.md for the follow-up. Refused (false) while lazy
    /// loading is off, for the current page, for an already created page, or
    /// for an index still queued.
    /// 把一个页面排队创建而不导航过去。C++ 宿主在下一轮事件循环执行创建
    /// （`prism::Window::ensurePageVisible`）——见 [`crate::Window::pump_events`]；
    /// 这里没有帧预算调度器，因此排队索引不会像 Python 那样受定时预算保护。
    /// 后续统一见 README 差异表与 docs/rust-host-plan.md。懒加载关闭时、当前页、
    /// 已创建的页面或仍在队列中的索引被拒绝（false）。
    pub fn queue(&mut self, index: i32) -> bool {
        if !self.state.enabled || index < 0 || index == self.current_index {
            return false;
        }
        if unsafe { self.call(|window| ffi::prism_window_has_page(window, index)) }
            || self.state.queue.contains(&index)
        {
            return false;
        }
        self.state.queue.push(index);
        true
    }

    /// Remove one queued page before it is created; false when the index is
    /// not queued. Covers Python's `cancelPagePrewarm` queued case only.
    /// 在页面被创建前把其移出队列；索引未排队时为 false。只覆盖 Python 的
    /// `cancelPagePrewarm` 的排队情形。
    pub fn cancel(&mut self, index: i32) -> bool {
        let before = self.state.queue.len();
        self.state.queue.retain(|queued| *queued != index);
        self.state.queue.len() < before
    }

    /// Whether a page has already been created for this index. Mirrors the
    /// `_pages` membership Python checks before queuing; false for a row that
    /// holds no page.
    /// 该索引的页面是否已创建。镜像 Python 排队前检查的 `_pages` 成员关系；
    /// 该行不携带页面时为 false。
    pub fn is_created(&mut self, index: i32) -> bool {
        unsafe { self.call(|window| ffi::prism_window_has_page(window, index)) }
    }

    /// Create one queued page now instead of waiting for the next event-loop
    /// turn: the index leaves the queue exactly when its page comes into
    /// existence. False when the index was not queued or creation failed.
    /// 立即创建一个已排队的页面而不等下一轮事件循环：索引恰在其页面真的存在
    /// 时离开队列。索引未排队或创建失败时为 false。
    pub fn create_now(&mut self, index: i32) -> bool {
        if !self.state.queue.contains(&index) {
            return false;
        }
        if !unsafe { self.call(|window| ffi::prism_window_ensure_page(window, index)) } {
            return false;
        }
        self.state.queue.retain(|queued| *queued != index);
        true
    }

    /// Create every queued page whose shell container exists, in queue order,
    /// and report how many were created. Indices whose page slot has no
    /// container yet stay queued for a later turn. This is what makes the
    /// queue observable from outside: after it returns, the created indices
    /// have their page object inside the shell's `page_N` container.
    /// 按队列顺序创建容器已就绪的全部已排队页面，并报告建成的数量。页面槽位
    /// 尚无容器的索引留到之后某轮再建。这条使队列可被外部观测：它返回后，
    /// 已建成的索引其页面对象就在外壳的 `page_N` 容器内。
    pub fn flush(&mut self) -> usize {
        let mut created = 0usize;
        let mut remaining = Vec::with_capacity(self.state.queue.len());
        for index in std::mem::take(&mut self.state.queue) {
            if unsafe { self.call(|window| ffi::prism_window_ensure_page(window, index)) } {
                created += 1;
            } else {
                remaining.push(index);
            }
        }
        self.state.queue = remaining;
        created
    }
}