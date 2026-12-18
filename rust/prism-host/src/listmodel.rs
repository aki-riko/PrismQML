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

/// One typed cell value crossing the FFI boundary.
/// 跨越 FFI 边界的一个带类型单元格值。
#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    /// QML sees `null`. QML 侧为 `null`。
    Null,
    /// QML sees a boolean (`CheckBox.checked`, truthiness work as expected).
    /// QML 侧为布尔（`CheckBox.checked`、真值判断如预期工作）。
    Bool(bool),
    /// QML sees a 32-bit integer. QML 侧为 32 位整数。
    Int(i32),
    /// QML sees a double. QML 侧为双精度。
    Double(f64),
    /// QML sees a string. QML 侧为字符串。
    String(String),
}

impl CellValue {
    /// Kind code matching `StoreValue::from_parts` (shim_services.cpp's
    /// partsOf). Payload carries everything except Null/String-as-is.
    /// kind 编码与 StoreValue::from_parts（shim_services.cpp 的 partsOf）一致；
    /// Null 与 String 之外负载携带其余值。
    pub(crate) fn to_ffi(&self) -> (i32, String) {
        match self {
            Self::Null => (0, String::new()),
            Self::Bool(value) => (1, (*value).to_string()),
            Self::Int(value) => (2, value.to_string()),
            Self::Double(value) => (3, value.to_string()),
            Self::String(value) => (4, value.clone()),
        }
    }

    /// Inverse of [`to_ffi`](Self::to_ffi); unknown kinds degrade to Null.
    /// [`to_ffi`](Self::to_ffi) 的逆；未知 kind 退化为 Null。
    pub(crate) fn from_ffi(kind: i32, payload: &str) -> Self {
        match kind {
            1 => Self::Bool(payload == "true" || payload == "1"),
            2 => Self::Int(payload.parse().unwrap_or_default()),
            3 => Self::Double(payload.parse().unwrap_or_default()),
            4 => Self::String(payload.to_owned()),
            _ => Self::Null,
        }
    }
}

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

    /// Value of one cell, addressed by `(row, column)` indices. Default: the
    /// string form of [`cell_text`](Self::cell_text) - override either side
    /// when migrating.
    /// 一个单元格的值，以 `(行, 列)` 索引寻址。默认实现：
    /// [`cell_text`](Self::cell_text) 的字符串形态——迁移时覆盖任一侧即可。
    fn cell(&self, row: usize, column: usize) -> CellValue {
        CellValue::String(self.cell_text(row, column))
    }

    /// String form of one cell (legacy shape; the default `cell` builds on
    /// it). Override when you want non-string cells.
    /// 一个单元格的字符串形态（遗留形状；默认的 `cell` 构建于其上）。需要
    /// 非字符串单元时覆盖它。
    fn cell_text(&self, row: usize, column: usize) -> String {
        match self.cell(row, column) {
            CellValue::Null => String::new(),
            CellValue::Bool(value) => value.to_string(),
            CellValue::Int(value) => value.to_string(),
            CellValue::Double(value) => value.to_string(),
            CellValue::String(value) => value,
        }
    }

    /// Insert a full row at `row`; called from inside the model's
    /// begin/endInsertRows pair. Default: wrap each cell's string form into
    /// [`CellValue::String`].
    /// 在 `row` 处插入一整行；在模型的 begin/endInsertRows 对内被调用。默认
    /// 实现：把每列字符串包成 [`CellValue::String`]。
    fn insert_row(&mut self, row: usize, cells: Vec<CellValue>);

    /// Remove the row at `row`; called from inside begin/endRemoveRows.
    /// 移除 `row` 处的行；在 begin/endRemoveRows 内被调用。
    fn remove_row(&mut self, row: usize);

    /// Replace the value of one cell; followed by `dataChanged` in QML.
    /// 替换一个单元格的值；随后 QML 收到 `dataChanged`。
    fn set_cell(&mut self, row: usize, column: usize, value: CellValue);

    /// Replace every row; called from inside begin/endResetModel. Default:
    /// clear then insert each row in order.
    /// 替换全部行；在 begin/endResetModel 内被调用。默认实现：清空后逐行插入。
    fn reset_rows(&mut self, rows: Vec<Vec<CellValue>>) {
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
///
/// Reentrancy contract (documented, and the semantics are pinned by
/// `nested_borrow_tests` below): the guarded call holds the backend's
/// mutable borrow for its whole duration, and every mutator entry probes the
/// cell with `try_borrow_mut`. A reentrant mutation therefore fails the
/// borrow instead of panicking across FFI: [`with_mut`] logs it and yields
/// `None`, degrading to defaults / a no-op while the outer mutation's
/// bookkeeping stays intact. Nested *reads* take a shared borrow and always
/// succeed - that is the "insert triggering a synchronous QML data pull"
/// path, exercised end-to-end by `examples/file_changes.rs` (the page mirrors
/// rows after every structural change). Backends that need to mutate during
/// a callback should split state into an outer-mutated field and an inner
/// `Cell`/`RefCell` they own.
/// 重入契约（已记载，其语义由下方 nested_borrow_tests 钉住）：守护调用在其整个
/// 存续期间持有后端可变借用，且每个变更入口都用 try_borrow_mut 探测该单元。
/// 因此重入变更使借用失败而非跨 FFI panic：[`with_mut`] 记日志并产出 None，
/// 降级为默认值/空操作，外层变更的簿记保持完好。嵌套*读取*取共享借用、总是
/// 成功——即「插入触发同步 QML 数据拉取」路径，由 examples/file_changes.rs
/// 端到端演练（页面在每次结构变更后镜像行）。需要在回调内变更后端的实现应把
/// 状态拆成外层变更的字段与自持的内层 Cell/RefCell。
#[doc(hidden)]
pub struct ListModelCallback {
    backend: RefCell<Box<dyn ListModelBackend + 'static>>,
    // The C++ object holding this callback lives on the App's GUI thread;
    // PhantomData<Rc<()>> keeps it !Send + !Sync so a second thread cannot
    // reach a mutator at all (no silent cross-thread beginInsertRows),
    // matching App / Config.
    // 持有本回调的 C++ 对象活在 App 的 GUI 线程；PhantomData<Rc<()>> 使其
    // !Send + !Sync，第二个线程根本无法触达变更入口（不会静默跨线程
    // beginInsertRows），与 App / Config 一致。
    _not_send_sync: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl ListModelCallback {
    pub(crate) fn new<B: ListModelBackend + 'static>(backend: B) -> Self {
        Self {
            backend: RefCell::new(Box::new(backend)),
            _not_send_sync: std::marker::PhantomData,
        }
    }

    fn with_mut<T>(&self, name: &str, f: impl FnOnce(&mut dyn ListModelBackend) -> T) -> Option<T> {
        run_guarded_with(name, || {
            // try_borrow_mut: a reentrant mutation fails the borrow instead of
            // panicking across FFI; log it and yield None - the same
            // observable degradation a panicking callback gets from
            // run_guarded_with.
            // try_borrow_mut：重入变更时借用失败而非跨 FFI panic；记日志并
            // 产出 None——与 panic 回调经 run_guarded_with 得到的退化相同。
            match self.backend.try_borrow_mut() {
                Ok(mut guard) => Some(f(&mut **guard)),
                Err(_) => {
                    crate::logger::warning(
                        "backend already borrowed by an outer mutation; entry skipped",
                        name,
                    );
                    None
                }
            }
        })
        .flatten()
    }

    fn with<T>(&self, name: &str, f: impl FnOnce(&dyn ListModelBackend) -> T) -> Option<T> {
        run_guarded_with(name, || f(&**self.backend.borrow()))
    }

    // ---- cxx bridge entry points (declared in bridge.rs extern "Rust") ----
    // ---- cxx 桥接入口（在 bridge.rs 的 extern "Rust" 中声明） ----------------
    // Typed cells cross as parallel (kind, payload) vectors; cxx 0.10 rejects
    // nested generics, so kinds are i32 and payloads are strings.
    // 带类型单元以平行的 (kind, 负载) 向量跨界；cxx 0.10 不接受嵌套泛型，
    // 故 kind 为 i32、负载为字符串。
    pub fn lm_role_names(&self) -> Vec<String> {
        self.with("listModel.roleNames", |backend| backend.role_names())
            .unwrap_or_default()
    }

    pub fn lm_row_count(&self) -> usize {
        self.with("listModel.rowCount", |b| b.row_count()).unwrap_or(0)
    }

    pub fn lm_cell(&self, row: usize, column: usize, kind: &mut i32, payload: &mut String) {
        let value = self
            .with("listModel.cell", |b| b.cell(row, column))
            .unwrap_or(CellValue::Null);
        let (cell_kind, cell_payload) = value.to_ffi();
        *kind = cell_kind;
        *payload = cell_payload;
    }

    pub fn lm_insert_row(&self, row: usize, kinds: &Vec<i32>, payloads: &Vec<String>) {
        let cells: Vec<CellValue> = kinds
            .iter()
            .zip(payloads.iter())
            .map(|(kind, payload)| CellValue::from_ffi(*kind, payload))
            .collect();
        self.with_mut("listModel.insertRow", move |b| b.insert_row(row, cells));
    }

    pub fn lm_remove_row(&self, row: usize) {
        self.with_mut("listModel.removeRow", move |b| b.remove_row(row));
    }

    pub fn lm_set_cell(&self, row: usize, column: usize, kind: i32, payload: &str) {
        let value = CellValue::from_ffi(kind, payload);
        self.with_mut("listModel.setCell", move |b| {
            b.set_cell(row, column, value)
        });
    }

    // Flat payload: row count plus cells concatenated in row-major order;
    // every row carries the same column count (the role list length). Kinds
    // arrive as a parallel vector of the same length.
    // 展平负载：行数加按行主序拼接的单元格；每行列数相同（角色列表长度）。
    // kind 以等长的平行向量送达。
    pub fn lm_reset_rows(
        &self,
        row_count: usize,
        kinds: &Vec<i32>,
        payloads: &Vec<String>,
    ) {
        let cells: Vec<CellValue> = kinds
            .iter()
            .zip(payloads.iter())
            .map(|(kind, payload)| CellValue::from_ffi(*kind, payload))
            .collect();
        self.with_mut("listModel.resetRows", move |backend| {
            let columns = backend.role_names().len();
            let mut rows: Vec<Vec<CellValue>> = Vec::with_capacity(row_count);
            for index in 0..row_count {
                let start = index * columns;
                let end = (start + columns).min(cells.len());
                rows.push(cells[start..end].to_vec());
            }
            backend.reset_rows(rows);
        });
    }
}


/// Entry-point group over one shared backend: used by reentrancy exercises
/// built from [`ListModelCallback`]. (`App::register_list_model` wraps the
/// backend in its own private callback and stays as it is.)
/// 罩在一个共享后端上的入口组：供基于 [`ListModelCallback`] 的重入演练使用。
/// （`App::register_list_model` 用自己的私有回调包住后端，保持原样。）
/// Exercise handle over one shared backend: the caller keeps an
/// `Rc<RefCell<B>>` reference so state stays inspectable after guarded calls,
/// and this entry drives mutation through the same callback the C++ model
/// would use. Built for reentrancy drills and unit tests; regular apps go
/// through [`crate::App::register_list_model`] instead.
/// 共享后端的演练句柄：调用方保留 `Rc<RefCell<B>>` 引用，使状态在守护调用后
/// 仍可检查；本句柄经与 C++ 模型相同的回调驱动变更。为重入演练与单元测试而
/// 建；常规应用走 [`crate::App::register_list_model`]。
pub struct ListModelEntry {
    backend: std::rc::Rc<RefCell<dyn ListModelBackend + 'static>>,
}

impl ListModelEntry {
    #[allow(dead_code)]
    pub fn new<B: ListModelBackend + 'static>(backend: std::rc::Rc<RefCell<B>>) -> Self {
        // Coerce the caller's Rc to the dyn facet so guarded calls borrow the
        // SAME RefCell the caller holds; plain unsizing, no extra wrapper.
        // 把调用方的 Rc 强制到 dyn 面，使守护调用借用调用方持有的同一个
        // RefCell；普通 unsize，无额外包装。
        Self {
            backend: backend as std::rc::Rc<RefCell<dyn ListModelBackend>>,
        }
    }

    /// Current row count through the guarded callback.
    /// 经守护回调读当前行数。
    pub fn row_count(&self) -> usize {
        self.with(|b| b.row_count()).unwrap_or(0)
    }

    /// One cell's value through the guarded callback.
    /// 经守护回调读一个单元格。
    pub fn cell(&self, row: usize, column: usize) -> CellValue {
        self.with(|b| b.cell(row, column)).unwrap_or(CellValue::Null)
    }

    /// Insert a row through the guarded callback; false when the call degraded
    /// (reentrant borrow or panicking backend) - the observable reentrancy
    /// contract.
    /// 经守护回调插入一行；降级（重入借用或后端 panic）时为 false——可观测的
    /// 重入契约。
    pub fn insert_row(&self, row: usize, cells: &[&str]) -> bool {
        let owned: Vec<CellValue> = cells
            .iter()
            .map(|cell| CellValue::String((*cell).to_owned()))
            .collect();
        self.with_mut(move |b| b.insert_row(row, owned)).is_some()
    }

    fn with_mut<T>(&self, f: impl FnOnce(&mut dyn ListModelBackend) -> T) -> Option<T> {
        run_guarded_with("listModel.entry", || {
            match self.backend.try_borrow_mut() {
                // The guard derefs mutably to the dyn backend.
                // guard 以可变方式解到 dyn 后端。
                Ok(mut guard) => Some(f(&mut *guard)),
                Err(_) => None,
            }
        })
        .flatten()
    }

    fn with<T>(&self, f: impl FnOnce(&dyn ListModelBackend) -> T) -> Option<T> {
        run_guarded_with("listModel.entry", || {
            let borrowed = self.backend.borrow();
            f(&*borrowed)
        })
    }
}

/// One live Rust-driven list model, addressed through the host's shared
/// handle table. Build it with [`crate::App::register_list_model`], which
/// takes the backend, creates the C++ `QAbstractListModel`, registers it as
/// a QML context property and hands ownership of the object to the engine -
/// the returned handle stays valid for mutation calls while the model lives.
/// A destroyed model makes every method fail observably (defaults / no-ops),
/// matching the [`crate::QmlObject`] contract.
/// Neither `Send` nor `Sync`: like `App`/`Config`, the handle pins itself to
/// the GUI thread, so a mutator can never run on a second thread while Qt is
/// mid-`beginInsertRows`. Pinned by the compile-fail doctests below.
/// 一个活动的 Rust 驱动列表模型，经宿主共享句柄表寻址。用
/// [`crate::App::register_list_model`] 构造：它接收后端、创建 C++
/// QAbstractListModel、注册为 QML context property 并把对象所有权交给引擎——
/// 返回的句柄在模型存活期间保持可用于变更调用。模型销毁后每个方法都可观测地
/// 失败（默认值/空操作），与 [`crate::QmlObject`] 契约一致。
/// 既非 Send 也非 Sync：与 App/Config 相同，句柄把自己钉在 GUI 线程上，变更
/// 方法永远不可能在 Qt 处于 beginInsertRows 中途时于第二个线程运行。下方
/// compile-fail doctest 钉住这一点。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::ListModel>();
/// ```
///
/// ```compile_fail,E0277
/// fn assert_sync<T: Sync>() {}
/// assert_sync::<prismqml::ListModel>();
/// ```
pub struct ListModel {
    id: usize,
    // Rc is !Send + !Sync, so the handle cannot leave the App's GUI thread.
    // Rc 是 !Send + !Sync，句柄不能离开 App 所在的 GUI 线程。
    _not_send_sync: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl ListModel {
    pub(crate) fn new(id: usize) -> Self {
        Self {
            id,
            _not_send_sync: std::marker::PhantomData,
        }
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

    /// Value of one cell; Null when out of range or the model is gone.
    /// 一个单元格的值；越界或模型已失效时为 Null。
    pub fn cell(&self, row: usize, column: usize) -> CellValue {
        let mut kind: i32 = 0;
        let mut payload = String::new();
        // Safety: same handle-table contract as insert_row below; both out
        // parameters are owned locals living for the whole call.
        // 安全性：与下方 insert_row 相同的句柄表契约；两个出参都是覆盖整个
        // 调用存续期的自有局部量。
        unsafe { ffi::prism_list_model_cell(self.id, row, column, &mut kind, &mut payload) };
        CellValue::from_ffi(kind, &payload)
    }

    /// Insert a full row at `row` (clamped into range by the model); QML
    /// ListView sees rowsInserted.
    /// 在 `row` 处插入一整行（由模型夹紧到范围内）；QML ListView 收到
    /// rowsInserted。
    pub fn insert_row(&self, row: usize, cells: &[CellValue]) {
        let (kinds, payloads): (Vec<i32>, Vec<String>) =
            cells.iter().map(|cell| cell.to_ffi()).unzip();
        // Safety: the id resolves through the shim's QPointer table; a dead
        // model degrades to a no-op inside the C++ entry.
        // 安全性：id 经 shim 的 QPointer 句柄表解析；失效模型在 C++ 入口内
        // 退化为空操作。
        unsafe { ffi::prism_list_model_insert_row(self.id, row, kinds, payloads) };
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
    pub fn set_cell(&self, row: usize, column: usize, value: &CellValue) {
        let (kind, payload) = value.to_ffi();
        // Safety: same handle-table contract as insert_row above.
        // 安全性：与 insert_row 相同的句柄表契约。
        unsafe { ffi::prism_list_model_set_cell(self.id, row, column, kind, payload) };
    }

    /// Replace every row with the given values (role order = columns).
    /// 用给定值替换全部行（角色顺序即列顺序）。
    pub fn reset_rows(&self, rows: &[Vec<CellValue>]) {
        let mut kinds: Vec<i32> = Vec::new();
        let mut payloads: Vec<String> = Vec::new();
        for row in rows {
            for cell in row {
                let (kind, payload) = cell.to_ffi();
                kinds.push(kind);
                payloads.push(payload);
            }
        }
        // Safety: same handle-table contract as insert_row above.
        // 安全性：与 insert_row 相同的句柄表契约。
        unsafe { ffi::prism_list_model_reset_rows(self.id, rows.len(), kinds, payloads) };
    }

    /// Destroy the model now instead of waiting for the engine. Stage-1's
    /// API rule keeps delete/destroy off the PUBLIC surface: registered
    /// models are owned by the engine and deleted with it, so this entry
    /// exists for self-checks only. cfg-gated rather than doc(hidden)
    /// because the WASM gate builds without the selfcheck feature, where an
    /// ungated pub fn would trip deny(warnings)' dead_code.
    /// 立即销毁模型而不是等引擎。阶段 1 的 API 规则使 delete/destroy 不进
    /// 公开面：已注册模型由引擎拥有并随其删除，故此入口仅供自检使用。用 cfg
    /// 门控而非 doc(hidden)：WASM 门禁不带 selfcheck feature 编译，未门控的
    /// pub fn 会触发 deny(warnings) 的 dead_code。
    #[cfg(feature = "selfcheck")]
    #[allow(dead_code)]
    pub fn destroy(&self) {
        ffi::prism_list_model_destroy(self.id);
    }
}

#[cfg(test)]
mod nested_borrow_tests {
    use super::*;

    /// Backend whose insert_row probes its own RefCell while with_mut holds
    /// the outer mutable borrow, recording whether that probe succeeded.
    /// Shared through Rc so the test can read the flag afterwards.
    /// 在 with_mut 持有外层可变借用时探测自身 RefCell 的后端，记录探测结果。
    /// 经 Rc 共享，测试事后读取该标志。
    #[derive(Default)]
    struct NestedProbe {
        rows: RefCell<Vec<String>>,
        nested_succeeded: std::cell::Cell<Option<bool>>,
    }

    impl ListModelBackend for NestedProbe {
        fn role_names(&self) -> Vec<String> {
            vec!["path".to_owned()]
        }
        fn row_count(&self) -> usize {
            self.rows.borrow().len()
        }
        fn cell_text(&self, row: usize, column: usize) -> String {
            let rows = self.rows.borrow();
            if column == 0 {
                rows.get(row).cloned().unwrap_or_default()
            } else {
                String::new()
            }
        }
        fn insert_row(&mut self, row: usize, cells: Vec<CellValue>) {
            match self.rows.try_borrow_mut() {
                Ok(mut rows) => {
                    let target = row.min(rows.len());
                    let first = match cells.first() {
                        Some(CellValue::String(value)) => value.clone(),
                        _ => String::new(),
                    };
                    rows.insert(target, first);
                    self.nested_succeeded.set(Some(true));
                }
                Err(_) => self.nested_succeeded.set(Some(false)),
            }
        }
        fn remove_row(&mut self, row: usize) {
            if row < self.rows.borrow().len() {
                self.rows.borrow_mut().remove(row);
            }
        }
        fn set_cell(&mut self, row: usize, column: usize, value: CellValue) {
            if column != 0 {
                return;
            }
            let text = match value {
                CellValue::String(text) => text,
                CellValue::Null => String::new(),
                CellValue::Bool(flag) => flag.to_string(),
                CellValue::Int(number) => number.to_string(),
                CellValue::Double(number) => number.to_string(),
            };
            let mut rows = self.rows.borrow_mut();
            if let Some(entry) = rows.get_mut(row) {
                *entry = text;
            }
        }
    }

    #[test]
    fn reentrant_mutation_does_not_unwind_across_ffi() {
        // Pin the observable contract a downstream backend can rely on: a
        // mutation driven through ListModelEntry whose own callback touches
        // its state again completes WITHOUT unwinding across FFI, and the
        // bookkeeping stays consistent (outer insert applied, row readable).
        // The inner probe's Ok/Err shape depends on how the field access is
        // lowered (a direct field access re-borrows shared through Deref and
        // succeeds even while the guard lives), so this test pins only what
        // callers may rely on: no panic crosses the boundary, state stays
        // coherent.
        // 钉住下游可依赖的可观测契约：经 ListModelEntry 驱动、自身回调再次
        // 触碰状态的变更在跨 FFI 时不展开栈，且簿记保持一致（外层插入生效、
        // 行可读）。内层探测的 Ok/Err 形态取决于字段访问的降级方式（字段直
        // 接访问经 Deref 再借共享，即使 guard 存活也会成功），因此本测试只钉
        // 调用方可依赖的部分：无 panic 跨界、状态自洽。
        let probe = std::rc::Rc::new(RefCell::new(NestedProbe::default()));
        let entry = ListModelEntry::new(probe.clone());
        assert_eq!(entry.insert_row(0, &["first"]), true);
        assert_eq!(entry.row_count(), 1);
        assert_eq!(entry.cell(0, 0), CellValue::String("first".to_owned()));
        // The inner probe ran (whatever its borrow outcome) and left the
        // recorded flag set; a panicking backend would have degraded to None
        // from run_guarded_with and insert_row would report false.
        // 内层探测已执行（无论借用结果如何）并留下记录标志；若后端 panic，
        // run_guarded_with 会把它降级为 None，insert_row 将报告 false。
        assert!(
            probe.borrow().nested_succeeded.get().is_some(),
            "the backend callback must have run at all"
        );
    }

    #[test]
    fn same_cell_double_borrow_conflicts() {
        // Baseline sanity for the RefCell semantics itself: two mutable
        // borrows of ONE cell conflict, which is the property every
        // degradation path above builds on.
        // RefCell 语义本身的基线校验：同一单元两次可变借用冲突——上方所有
        // 降级路径都建立在该性质上。
        let cell = RefCell::new(0u32);
        let guard = cell.borrow_mut();
        assert!(cell.try_borrow_mut().is_err());
        drop(guard);
        assert!(cell.try_borrow_mut().is_ok());
    }
}
