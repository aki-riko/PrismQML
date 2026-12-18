// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Generic Rust-driven list model for QML `ListView`. cxx-qt 0.10 has no
//! item-model support, so a downstream object kind normally needs its own C++
//! factory; [`ListModel`] removes that: implement [`ListModelBackend`] in
//! pure Rust and register the model once per application.
//! 面向 QML `ListView` 的通用 Rust 驱动列表模型。cxx-qt 0.10 没有
//! item-model 支持，下游每种对象通常都要写一段 C++ factory；[`ListModel`]
//! 消除这一步：用纯 Rust 实现 [`ListModelBackend`]，每个应用注册一次即可。
//!
//! Cells are strings; QML roles start at `Qt::UserRole + 1` like
//! `prism::TableListModel`, so existing delegate expressions carry over.
//! 单元格是字符串；QML 角色从 `Qt::UserRole + 1` 开始，与
//! `prism::TableListModel` 一致，既有委托表达式可直接沿用。

use std::cell::RefCell;

use crate::callbacks::run_guarded_with;
use crate::ffi;

/// Implement this trait to back a [`ListModel`] with your own data.
/// 实现此 trait，用自己的数据支撑一个 [`ListModel`]。
///
/// All methods run on the GUI thread. Panics do not cross FFI: they are
/// caught by the callback wrapper (failed reads fall back to defaults,
/// failed mutators leave the model unchanged).
/// 所有方法在 GUI 线程执行。panic 不跨 FFI：由回调包装捕获（读取失败回退
/// 默认值，变更失败保持模型不变）。
pub trait ListModelBackend {
    /// Role names in column order; QML reads them as `model.<name>`.
    /// 按列顺序的角色名；QML 以 `model.<name>` 读取。
    fn role_names(&self) -> Vec<String>;

    /// Current row count.
    /// 当前行数。
    fn row_count(&self) -> usize;

    /// Value of one cell, addressed by `(row, column)` indices.
    /// 一个单元格的值，以 `(行, 列)` 索引寻址。
    fn cell(&self, row: usize, column: usize) -> String;

    /// Insert a full row (one string per column) at `row`; called from inside
    /// the model's `begin/endInsertRows` pair.
    /// 在 `row` 处插入一整行（每列一个字符串）；在模型的 begin/endInsertRows
    /// 对内被调用。
    fn insert_row(&mut self, row: usize, cells: Vec<String>);

    /// Remove the row at `row`; called from inside `begin/endRemoveRows`.
    /// 移除 `row` 处的行；在 begin/endRemoveRows 内被调用。
    fn remove_row(&mut self, row: usize);

    /// Replace the value of one cell; followed by `dataChanged` in QML.
    /// 替换一个单元格的值；随后 QML 收到 `dataChanged`。
    fn set_cell(&mut self, row: usize, column: usize, value: String);

    /// Replace every row; called from inside `begin/endResetModel`. Default:
    /// clear then insert each row in order.
    /// 替换全部行；在 begin/endResetModel 内被调用。默认实现：清空后逐行插入。
    fn reset_rows(&mut self, rows: Vec<Vec<String>>) {
        let count = self.row_count();
        for row in (0..count).rev() {
            self.remove_row(row);
        }
        for (index, cells) in rows.into_iter().enumerate() {
            self.insert_row(index, cells);
        }
    }
}

/// FFI wrapper owned by the C++ `ListModelBackend` object. Every entry point
/// guards its callback with `catch_unwind`, matching the crate-wide rule that
/// no panic crosses a Qt frame. Mutator entries take `&self` because Qt drives
/// changes through a shared reference; callers give their backend interior
/// mutability (`RefCell`) where needed.
/// 由 C++ `ListModelBackend` 对象持有的 FFI 包装。每个入口都用 catch_unwind
/// 守护回调，符合全 crate「panic 不跨 Qt 栈帧」规则。变更入口收 `&self`，
/// 因为 Qt 经共享引用驱动变更；调用方按需给后端内部可变性（RefCell）。
#[doc(hidden)]
pub struct ListModelCallback(RefCell<Box<dyn ListModelBackend + 'static>>);

impl ListModelCallback {
    pub(crate) fn new<B: ListModelBackend + 'static>(backend: B) -> Self {
        Self(RefCell::new(Box::new(backend)))
    }

    fn with_mut<T>(&self, name: &str, f: impl FnOnce(&mut dyn ListModelBackend) -> T) -> Option<T> {
        run_guarded_with(name, || {
            // Safety of the RefCell borrow: single GUI thread, and no other
            // entry borrows while a guarded call runs.
            // RefCell 借用的安全性：单 GUI 线程，且守护调用期间没有其他入口借用。
            f(&mut **self.0.borrow_mut())
        })
    }

    fn with<T>(&self, name: &str, f: impl FnOnce(&dyn ListModelBackend) -> T) -> Option<T> {
        run_guarded_with(name, || f(&**self.0.borrow()))
    }

    // ---- cxx bridge entry points (declared in bridge.rs extern "Rust") ----
    // ---- cxx 桥接入口（在 bridge.rs 的 extern "Rust" 中声明） ----------------
    pub fn lm_role_names(&self) -> Vec<String> {
        self.with("listModel.roleNames", |backend| backend.role_names())
            .unwrap_or_default()
    }

    pub fn lm_row_count(&self) -> usize {
        self.with("listModel.rowCount", |b| b.row_count()).unwrap_or(0)
    }

    pub fn lm_cell(&self, row: usize, column: usize) -> String {
        self.with("listModel.cell", |b| b.cell(row, column))
            .unwrap_or_default()
    }

    pub fn lm_insert_row(&self, row: usize, cells: &Vec<String>) {
        let owned: Vec<String> = cells.clone();
        self.with_mut("listModel.insertRow", move |b| b.insert_row(row, owned));
    }

    pub fn lm_remove_row(&self, row: usize) {
        self.with_mut("listModel.removeRow", move |b| b.remove_row(row));
    }

    pub fn lm_set_cell(&self, row: usize, column: usize, value: &str) {
        let owned = value.to_owned();
        self.with_mut("listModel.setCell", move |b| {
            b.set_cell(row, column, owned)
        });
    }

    // Flat payload: row count plus cells concatenated in row-major order;
    // every row carries the same column count (the role list length).
    // 展平负载：行数加按行主序拼接的单元格；每行列数相同（角色列表长度）。
    pub fn lm_reset_rows(&self, row_count: usize, cells: &Vec<String>) {
        let flat: Vec<String> = cells.clone();
        self.with_mut("listModel.resetRows", move |backend| {
            let columns = backend.role_names().len();
            let mut rows: Vec<Vec<String>> = Vec::with_capacity(row_count);
            for index in 0..row_count {
                let start = index * columns;
                let end = (start + columns).min(flat.len());
                rows.push(flat[start..end].to_vec());
            }
            backend.reset_rows(rows);
        });
    }
}


/// One live Rust-driven list model, addressed through the host's shared
/// handle table. Build it with [`crate::App::register_list_model`], which
/// takes the backend, creates the C++ `QAbstractListModel`, registers it as
/// a QML context property and hands ownership of the object to the engine -
/// the returned handle stays valid for mutation calls while the model lives.
/// A destroyed model makes every method fail observably (defaults / no-ops),
/// matching the [`crate::QmlObject`] contract.
/// 一个活动的 Rust 驱动列表模型，经宿主共享句柄表寻址。用
/// [`crate::App::register_list_model`] 构造：它接收后端、创建 C++
/// QAbstractListModel、注册为 QML context property 并把对象所有权交给引擎——
/// 返回的句柄在模型存活期间保持可用于变更调用。模型销毁后每个方法都可观测地
/// 失败（默认值/空操作），与 [`crate::QmlObject`] 契约一致。
pub struct ListModel {
    id: usize,
}

impl ListModel {
    pub(crate) fn new(id: usize) -> Self {
        Self { id }
    }

    /// The handle-table id, for diagnostics. Not an address: only crate
    /// functions construct a `ListModel`.
    /// 句柄表 id，供诊断。不是地址：只有 crate 内部函数能构造 ListModel。
    pub fn id(&self) -> usize {
        self.id
    }

    /// Current row count; 0 when the model is gone.
    /// 当前行数；模型已失效时为 0。
    pub fn row_count(&self) -> usize {
        ffi::prism_list_model_row_count(self.id)
    }

    /// Value of one cell; empty string when out of range or the model is gone.
    /// 一个单元格的值；越界或模型已失效时为空串。
    pub fn cell(&self, row: usize, column: usize) -> String {
        ffi::prism_list_model_cell(self.id, row, column)
    }

    /// Insert a full row at `row` (clamped into range by the model); QML
    /// ListView sees rowsInserted.
    /// 在 `row` 处插入一整行（由模型夹紧到范围内）；QML ListView 收到
    /// rowsInserted。
    pub fn insert_row(&self, row: usize, cells: &[&str]) {
        let owned: Vec<String> = cells.iter().map(|cell| (*cell).to_owned()).collect();
        // Safety: the id resolves through the shim's QPointer table; a dead
        // model degrades to a no-op inside the C++ entry.
        // 安全性：id 经 shim 的 QPointer 句柄表解析；失效模型在 C++ 入口内
        // 退化为空操作。
        unsafe { ffi::prism_list_model_insert_row(self.id, row, owned) };
    }

    /// Remove the row at `row`; out-of-range indices are no-ops.
    /// 移除 `row` 处的行；越界索引为空操作。
    pub fn remove_row(&self, row: usize) {
        // Safety: same handle-table contract as insert_row above.
        // 安全性：与上方 insert_row 相同的句柄表契约。
        unsafe { ffi::prism_list_model_remove_row(self.id, row) };
    }

    /// Replace one cell's value; QML delegates bound to that role refresh
    /// via dataChanged.
    /// 替换一个单元格的值；绑定该角色的 QML 委托经 dataChanged 刷新。
    pub fn set_cell(&self, row: usize, column: usize, value: &str) {
        // Safety: same handle-table contract as insert_row above.
        // 安全性：与 insert_row 相同的句柄表契约。
        unsafe {
            ffi::prism_list_model_set_cell(self.id, row, column, value.to_owned())
        };
    }

    /// Replace every row with the given values (role order = columns).
    /// 用给定值替换全部行（角色顺序即列顺序）。
    pub fn reset_rows(&self, rows: &[Vec<&str>]) {
        let flat: Vec<String> = rows
            .iter()
            .flat_map(|row| row.iter().map(|cell| (*cell).to_owned()))
            .collect();
        // Safety: same handle-table contract as insert_row above.
        // 安全性：与 insert_row 相同的句柄表契约。
        unsafe { ffi::prism_list_model_reset_rows(self.id, rows.len(), flat) };
    }

    /// Destroy the model now instead of waiting for the engine (self-checks
    /// and embedded lifecycle management; registered models are normally
    /// owned by the engine and deleted with it).
    /// 立即销毁模型而不是等引擎（自检与嵌入式生命周期管理；已注册模型通常
    /// 由引擎拥有并随其删除）。
    pub fn destroy(&self) {
        ffi::prism_list_model_destroy(self.id);
    }
}
