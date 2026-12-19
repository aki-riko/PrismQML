// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Stage-2 queued page creation acceptance for the `basic` self-check. Split
//! out of `basic.rs` to keep that example inside the AGENTS.md 5.1 line limit.
//! `basic` 自检的阶段二排队建页验收。从 `basic.rs` 拆出，使该示例留在
//! AGENTS.md 5.1 的行数上限之内。
//!
//! The load-bearing assertion is that the page object really comes to live
//! inside its `page_N` container: a boolean return value on its own proves
//! nothing. Returns the failure count.
//! 承载结论的断言是页面对象真的活在它的 `page_N` 容器里：单独的布尔返回值什么也
//! 没证明。返回失败计数。

use prismqml::Window;

pub fn check_queued_page_creation(window: &mut Window<'_>, index: i32) -> usize {
    let mut failures = 0;
    window.set_lazy_loading(true);
    let queued = window.queue_page_creation(index);
    let reported = window.queued_page_creation_state();
    if !queued || !reported.queued().contains(&index) {
        eprintln!(
            "CHECK queue page creation          FAIL  accepted={queued} queued={:?}",
            reported.queued()
        );
        failures += 1;
    } else {
        println!("CHECK queue page creation          PASS  index={index}");
    }

    // The C++ host creates the page; pump events through the window's own borrow
    // of the App until its object shows up under the shell.
    // C++ 宿主负责建页；经窗口自身对 App 的借用来泵送事件，直到其对象出现在外壳之下。
    let container_name = format!("page_{index}");
    let mut created = false;
    for _ in 0..40 {
        window.pump_events(50);
        if let Some(root) = window.root_object() {
            if let Some(container) = root.find_child_by_name(container_name.as_str()) {
                if container.child_count() > 0 {
                    created = true;
                    break;
                }
            }
        }
    }
    let child_count = window
        .root_object()
        .and_then(|root| root.find_child_by_name(container_name.as_str()))
        .map(|container| container.child_count())
        .unwrap_or(-1);
    println!(
        "CHECK queued page exists               {}  container={container_name} pages={child_count}",
        if created { "PASS" } else { "FAIL" }
    );
    if !created {
        failures += 1;
    }

    // A queued index leaves the queue only when its page exists.
    // 索引恰在其页面存在时才离开队列。
    let flushed = window.flush_queued_page_creation();
    let still_queued = window
        .queued_page_creation_state()
        .queued()
        .contains(&index);
    let created_now = window.has_page_created(index);
    println!(
        "CHECK flush leaves queue empty         {}  created={flushed} hasPage={created_now}",
        if created_now && !still_queued { "PASS" } else { "FAIL" }
    );
    if !created_now || still_queued {
        failures += 1;
    }

    // Cancelling an index whose page already exists reports nothing to cancel.
    // 取消一个页面已存在的索引报告无可取消。
    let cancel_after_create = window.cancel_queued_page_creation(index);
    println!(
        "CHECK cancel after creation           {}  returned={cancel_after_create}",
        if cancel_after_create { "FAIL" } else { "PASS" }
    );
    if cancel_after_create {
        failures += 1;
    }
    failures
}