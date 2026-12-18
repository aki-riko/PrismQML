// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Probe backend shared by basic.rs's Rust-list-model checks.
//! basic.rs 的 Rust 列表模型自检共用的探针后端。

use prismqml::RustListModelBackend;
use prismqml::StoreValue;

/// File-change rows behind the Rust-driven list model probe.
/// Rust 驱动列表模型探针背后的文件变更行数据。
#[derive(Clone)]
pub struct ProbeFileChange {
    pub path: String,
    pub status: String,
    pub staged: bool,
}

/// Backend for the Rust-driven QAbstractListModel probe (R5-B): the C++
/// self-check drives insert/remove/dataChanged through the registered
/// context object and asserts the QML delegates follow.
/// Rust 驱动 QAbstractListModel 探针的后端（R5-B）：C++ 自检经注册的 context
/// 对象驱动增删与 dataChanged，并断言 QML 委托跟随变化。
pub struct ProbeFilesBackend(pub std::rc::Rc<std::cell::RefCell<Vec<ProbeFileChange>>>);


impl RustListModelBackend for ProbeFilesBackend {
    fn row_count(&self) -> i32 {
        self.0.borrow().len() as i32
    }

    fn role_names(&self) -> Vec<String> {
        vec!["path".to_owned(), "status".to_owned(), "staged".to_owned()]
    }

    fn data(&self, row: i32, role: usize) -> StoreValue {
        let rows = self.0.borrow();
        match rows.get(row as usize) {
            None => StoreValue::Null,
            Some(change) => match role {
                0 => StoreValue::String(change.path.clone()),
                1 => StoreValue::String(change.status.clone()),
                _ => StoreValue::Bool(change.staged),
            },
        }
    }
}

