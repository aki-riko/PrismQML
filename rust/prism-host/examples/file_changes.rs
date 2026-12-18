// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! File-change list example driven entirely from Rust (`RustListModel`).
//! 完全由 Rust 驱动的文件变更列表示例（`RustListModel`）。
//!
//! Mirrors Gitora's `FileChangeListModel`: three roles (path, status, staged)
//! shown in a QML `ListView`, with rows inserted, removed and edited from the
//! Rust side. cxx-qt 0.10 ships no item-model type, so every other backend
//! needs a hand-written C++ factory; this example needs none.
//! 仿 Gitora 的 `FileChangeListModel`：三个角色（路径、状态、暂存标志）显示在
//! QML `ListView` 中，行从 Rust 侧增、删、改。cxx-qt 0.10 没有 item-model
//! 类型，其它后端都要手写 C++ factory；本示例一个都不需要。

use std::cell::RefCell;
use std::rc::Rc;

use prismqml::{App, NavPosition, RustListModel, RustListModelBackend, StoreValue, WindowType};

/// One row of the example table. 示例表格的一行。
#[derive(Clone)]
struct FileChange {
    path: String,
    status: String,
    staged: bool,
}

/// Shared state behind the [`RustListModelBackend`] implementation.
/// [`RustListModelBackend`] 实现背后的共享状态。
struct FileChanges {
    rows: RefCell<Vec<FileChange>>,
}

impl RustListModelBackend for FileChanges {
    fn row_count(&self) -> i32 {
        self.rows.borrow().len() as i32
    }

    fn role_names(&self) -> Vec<String> {
        vec!["path".to_owned(), "status".to_owned(), "staged".to_owned()]
    }

    fn data(&self, row: i32, role: usize) -> StoreValue {
        let rows = self.rows.borrow();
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

fn main() {
    let mut app = App::new(None, None, None).expect("prism::App construction failed");

    let changes = Rc::new(FileChanges {
        rows: RefCell::new(vec![
            FileChange { path: "src/main.rs".to_owned(), status: "modified".to_owned(), staged: false },
            FileChange { path: "src/lib.rs".to_owned(), status: "modified".to_owned(), staged: true },
            FileChange { path: "README.md".to_owned(), status: "added".to_owned(), staged: false },
        ]),
    });

    // Mutate before registering: register_list_model consumes the handle, the
    // same contract as register_table_model.
    // 注册前变更：register_list_model 按值消费句柄，与 register_table_model
    // 相同的契约。
    let mut model =
        RustListModel::new(clone_backend(&changes)).expect("RustListModel construction failed");
    // Insert one row at index 1, then edit and remove — the QML ListView sees
    // each step through begin/endInsertRows and dataChanged notifications.
    // 在下标 1 插入一行，再编辑并删除——QML ListView 经 begin/endInsertRows
    // 与 dataChanged 通知看到每一步。
    changes.rows.borrow_mut().insert(
        1,
        FileChange { path: "docs/readme.md".to_owned(), status: "renamed".to_owned(), staged: false },
    );
    model.insert_rows(1, 1);
    changes.rows.borrow_mut()[3].staged = true;
    model.emit_data_changed(3, 0);

    if !app.register_list_model("fileChanges", model) {
        eprintln!("FILECHANGES_FAIL registration failed");
        std::process::exit(2);
    }

    let mut window = app.create_window(WindowType::Bar);
    window.set_window_title("PrismQML Rust host - file changes");
    window.resize(900, 600);
    window.add_page(
        "",
        "Folder",
        "Changes",
        NavPosition::Top,
        true,
        true,
        "",
    );
    window.show();
    window.navigate_to(0);

    let code = window.exec();
    drop(app);
    std::process::exit(code);
}

// The example keeps the live state in an Rc shared with the backend; the
// shim's callback trait object needs its own handle, so wrap the same Rc.
// 示例把活状态放在与后端共享的 Rc 里；shim 回调 trait object 需要自己的
// 句柄，因此包装同一个 Rc。
fn clone_backend(changes: &Rc<FileChanges>) -> SharedBackend {
    SharedBackend(Rc::clone(changes))
}

struct SharedBackend(Rc<FileChanges>);

impl RustListModelBackend for SharedBackend {
    fn row_count(&self) -> i32 {
        self.0.row_count()
    }
    fn role_names(&self) -> Vec<String> {
        self.0.role_names()
    }
    fn data(&self, row: i32, role: usize) -> StoreValue {
        self.0.data(row, role)
    }
}