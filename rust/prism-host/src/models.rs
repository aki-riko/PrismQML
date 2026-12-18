// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed facades over `prism::TableListModel` and `prism::SqlListModel`.
//! `prism::TableListModel` 与 `prism::SqlListModel` 的类型化门面。
//!
//! Rows use [`StoreValue`] cells keyed by column name; both directions convert
//! through `QVariantMap`, so cxx-qt-lib's `QVariant` support is the only data
//! bridge. Models are exposed to QML with `App::register_table_model` /
//! `App::register_sql_model`, which consume the handle (ownership transfers to
//! the QML engine).
//! 行数据使用以列名为键的 [`StoreValue`] 单元格；两个方向都经 `QVariantMap`
//! 转换，因此数据桥接只依赖 cxx-qt-lib 的 `QVariant` 支持。模型通过
//! `App::register_table_model` / `App::register_sql_model` 暴露给 QML，调用会
//! 消费句柄（所有权转移给 QML 引擎）。

use std::marker::PhantomData;
use std::rc::Rc;

use cxx::UniquePtr;
use cxx_qt_lib::{
    QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant, QList,
    QMetaTypeType,
};

use crate::callbacks::run_guarded_with;
use crate::ffi;
use crate::store::StoreValue;

/// Multi-shard routing policy for [`SqlListModel`].
/// [`SqlListModel`] 的多 shard 路由策略。
///
/// Mirrors C++ `prism::DbRouter::route`: given the query bind parameters,
/// return the shard database file paths that must be queried. One path keeps
/// the single-shard code path; N paths trigger the C++ fan-out merge with a
/// global `ORDER BY` across shards.
/// 镜像 C++ `prism::DbRouter::route`：根据查询绑定参数返回本次需要命中的
/// shard 数据库文件路径。返回 1 个路径走单 shard 路径；返回 N 个路径触发
/// C++ 的 fan-out 归并，并在 shard 之间做全局 `ORDER BY` 排序。
///
/// Callbacks run on the model's GUI thread and must not unwind.
/// 回调在模型所属的 GUI 线程执行，且不得向外展开 panic。
pub trait DbRouter {
    /// Return the shard database paths to query for `params`.
    /// 返回 `params` 对应的 shard 数据库路径列表。
    fn route(&self, params: &[StoreValue]) -> Vec<String>;
}

/// FFI wrapper around a [`DbRouter`] implementation. Owned by the C++ bridge
/// that `prism_sql_model_set_router` parents to the model; panics are caught
/// here so no unwind ever crosses the C++ frame.
/// [`DbRouter`] 实现的 FFI 包装。由 `prism_sql_model_set_router` 挂到模型上的
/// C++ 桥接对象持有；panic 在此捕获，绝不会展开到 C++ 栈帧。
#[doc(hidden)]
pub struct SqlRouterCallback(Box<dyn Fn(&[StoreValue]) -> Vec<String> + 'static>);

impl SqlRouterCallback {
    pub(crate) fn new<F: Fn(&[StoreValue]) -> Vec<String> + 'static>(callback: F) -> Self {
        Self(Box::new(callback))
    }

    pub(crate) fn call(&self, params: &QList<QVariant>) -> Vec<String> {
        let values: Vec<StoreValue> = params.iter().map(value_from_variant).collect();
        run_guarded_with("sqlModel.route", || (self.0)(&values)).unwrap_or_default()
    }
}

/// One model row: ordered `(column, value)` cells.
/// 一行模型数据：有序的 `(列名, 值)` 单元格。
///
/// Values are limited to [`StoreValue`]'s `Bool` / `I32` / `F64` / `String` /
/// `Null`. Qt's SQLite driver can return `INTEGER` columns as `qlonglong`
/// (observed on Qt 6.11.1, including small values); values that fit `i32` are
/// exposed as `I32`, while larger ones read as `Null` because `StoreValue` has
/// no `I64` variant. Other unsupported Qt types also read as `Null`.
/// 取值限于 [`StoreValue`] 的 `Bool` / `I32` / `F64` / `String` / `Null`。Qt 的
/// SQLite 驱动可能把 `INTEGER` 列作为 `qlonglong` 返回（Qt 6.11.1 实测，小值也
/// 如此）：能放进 `i32` 的值暴露为 `I32`，更大的值因 `StoreValue` 没有 `I64`
/// 变体而读成 `Null`。其它不支持的 Qt 类型同样读成 `Null`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelRow {
    values: Vec<(String, StoreValue)>,
}

impl ModelRow {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace a cell and return `self` for chaining.
    /// 插入或替换一个单元格，并返回 `self` 以支持链式调用。
    pub fn set(&mut self, column: impl Into<String>, value: StoreValue) -> &mut Self {
        let column = column.into();
        if let Some(cell) = self.values.iter_mut().find(|(key, _)| *key == column) {
            cell.1 = value;
        } else {
            self.values.push((column, value));
        }
        self
    }

    pub fn get(&self, column: &str) -> Option<&StoreValue> {
        self.values
            .iter()
            .find(|(key, _)| key == column)
            .map(|(_, value)| value)
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

fn variant_from_value(value: &StoreValue) -> QVariant {
    match value {
        StoreValue::Null => QVariant::default(),
        StoreValue::Bool(value) => QVariant::from(value),
        StoreValue::I32(value) => QVariant::from(value),
        StoreValue::I64(value) => QVariant::from(value),
        StoreValue::F64(value) => QVariant::from(value),
        StoreValue::String(value) => QVariant::from(&QString::from(value.as_str())),
    }
}

fn value_from_variant(variant: &QVariant) -> StoreValue {
    match variant.type_id() {
        QMetaTypeType::Bool => StoreValue::Bool(variant.value::<bool>().unwrap_or_default()),
        QMetaTypeType::Int => StoreValue::I32(variant.value::<i32>().unwrap_or_default()),
        // Qt's SQLite driver returns INTEGER columns as qlonglong (observed
        // on Qt 6.11.1); map the values that fit i32 back to I32 so existing
        // integer cells keep their type, and larger ones to I64.
        // Qt 的 SQLite 驱动把 INTEGER 列作为 qlonglong 返回（Qt 6.11.1 实测）；
        // 能放进 i32 的值映射回 I32，保持既有整数单元格的类型，更大的值映射为
        // I64。
        QMetaTypeType::LongLong => {
            let value = variant.value::<i64>().unwrap_or_default();
            match i32::try_from(value) {
                Ok(value) => StoreValue::I32(value),
                Err(_) => StoreValue::I64(value),
            }
        }
        QMetaTypeType::Double => StoreValue::F64(variant.value::<f64>().unwrap_or_default()),
        QMetaTypeType::QString => StoreValue::String(
            variant
                .value::<QString>()
                .map(|text| text.to_string())
                .unwrap_or_default(),
        ),
        _ => StoreValue::Null,
    }
}

fn rows_to_variant_list(rows: &[ModelRow]) -> QList<QVariant> {
    let mut items = QList::<QVariant>::default();
    for row in rows {
        let mut map: QMap<QMapPair_QString_QVariant> = QMap::default();
        for (column, value) in &row.values {
            map.insert_clone(
                &QString::from(column.as_str()),
                &variant_from_value(value),
            );
        }
        items.append_clone(&QVariant::from(&map));
    }
    items
}

fn values_to_variant_list(values: &[StoreValue]) -> QList<QVariant> {
    let mut items = QList::<QVariant>::default();
    for value in values {
        items.append_clone(&variant_from_value(value));
    }
    items
}

fn row_from_variant_map(map: &QMap<QMapPair_QString_QVariant>) -> ModelRow {
    let mut row = ModelRow::new();
    for (column, value) in map.iter() {
        row.values
            .push((column.to_string(), value_from_variant(value)));
    }
    row
}

/// Typed facade over `prism::TableListModel`. The handle owns the C++ model
/// until it is moved into `App::register_table_model`; it is neither `Send`
/// nor `Sync`.
/// `prism::TableListModel` 的类型化门面。句柄在移入
/// `App::register_table_model` 之前拥有 C++ 模型；既不是 `Send` 也不是
/// `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::TableListModel>();
/// ```
pub struct TableListModel {
    inner: UniquePtr<ffi::TableListModel>,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl TableListModel {
    pub fn new() -> Result<Self, String> {
        let inner = ffi::prism_table_model_new();
        if inner.is_null() {
            Err("prism::TableListModel construction failed".to_owned())
        } else {
            Ok(Self {
                inner,
                _not_send_sync: PhantomData,
            })
        }
    }

    /// Replace all rows. Role names are derived from the first row's columns.
    /// 替换全部行；角色名来自首行的列名。
    pub fn set_items(&mut self, rows: &[ModelRow]) {
        let items = rows_to_variant_list(rows);
        ffi::prism_table_model_set_items(self.inner.pin_mut(), &items);
    }

    pub fn get_row(&self, index: i32) -> Option<ModelRow> {
        if index < 0 || index >= self.count() {
            return None;
        }
        let map = ffi::prism_table_model_get_row(self.raw(), index);
        Some(row_from_variant_map(&map))
    }

    pub fn count(&self) -> i32 {
        ffi::prism_table_model_count(self.raw())
    }

    fn raw(&self) -> &ffi::TableListModel {
        self.inner
            .as_ref()
            .map(|model| model as &ffi::TableListModel)
            .expect("prism::TableListModel is null")
    }

    /// Release ownership to the QML engine; used by `App::register_table_model`.
    /// 把所有权交给 QML 引擎；由 `App::register_table_model` 使用。
    pub(crate) fn into_raw(self) -> *mut ffi::TableListModel {
        self.inner.into_raw()
    }
}

/// Backend trait of [`RustListModel`]: row count, role names and per-cell data.
/// [`RustListModel`] 的后端 trait：行数、角色名与逐单元格数据。
///
/// All methods run on the GUI thread while Qt pulls data; a panicking
/// implementation is caught at the FFI boundary (`data` degrades to `Null`,
/// structure changes are skipped).
/// 所有方法在 Qt 拉取数据的 GUI 线程上执行；panic 的实现会在 FFI 边界被捕获
/// （`data` 降级为 `Null`，结构变更被跳过）。
pub trait RustListModelBackend {
    /// Number of rows. 行数。
    fn row_count(&self) -> i32;

    /// Role names in column order; position `i` maps to
    /// `Qt::UserRole + 1 + i`. 按列顺序的角色名；第 `i` 位对应
    /// `Qt::UserRole + 1 + i`。
    fn role_names(&self) -> Vec<String>;

    /// Value of one cell (`role` is the 0-based column index).
    /// 一个单元格的值（`role` 是从 0 起的列下标）。
    fn data(&self, row: i32, role: usize) -> StoreValue;
}

/// FFI wrapper around a [`RustListModelBackend`]. Panics never cross into
/// C++: `data` returns `Null` and the structural calls no-op.
/// [`RustListModelBackend`] 实现的 FFI 包装。panic 绝不进入 C++：`data` 返回
/// `Null`，结构调用变为 no-op。
#[doc(hidden)]
pub struct ListModelBackendCallback(Box<dyn RustListModelBackend + 'static>);

impl ListModelBackendCallback {
    pub(crate) fn new<B: RustListModelBackend + 'static>(backend: B) -> Self {
        Self(Box::new(backend))
    }

    pub(crate) fn row_count(&self) -> i32 {
        run_guarded_with("listModel.rowCount", || self.0.row_count()).unwrap_or_default()
    }

    pub(crate) fn role_names(&self) -> Vec<String> {
        run_guarded_with("listModel.roleNames", || self.0.role_names()).unwrap_or_default()
    }

    pub(crate) fn data(&self, row: i32, role: usize) -> QVariant {
        let value = run_guarded_with("listModel.data", || self.0.data(row, role))
            .unwrap_or(StoreValue::Null);
        variant_from_value(&value)
    }
}

/// Typed facade over the shim's Rust-driven `QAbstractListModel`
/// (`src/shim_listmodel.h`). cxx-qt 0.10 has no item-model type, so every
/// other model needs hand-written C++; this one is driven entirely from Rust
/// with incremental `begin/endInsertRows` / `dataChanged` notifications —
/// unlike `prism::TableListModel`, which only ever resets.
/// shim 中 Rust 驱动的 `QAbstractListModel`（`src/shim_listmodel.h`）的类型化
/// 门面。cxx-qt 0.10 没有 item-model 类型，其它模型都要手写 C++；本模型的行
/// 数、数据与增删改全部从 Rust 驱动，并带增量 `begin/endInsertRows` /
/// `dataChanged` 通知——`prism::TableListModel` 只有整表 reset。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::RustListModel>();
/// ```
pub struct RustListModel {
    inner: UniquePtr<ffi::RustListModel>,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl RustListModel {
    /// Create the model; the backend lives as long as the model (which the
    /// QML engine owns after registration).
    /// 创建模型；后端与模型同寿（注册后由 QML 引擎持有）。
    pub fn new<B: RustListModelBackend + 'static>(backend: B) -> Result<Self, String> {
        let inner = ffi::prism_list_model_new(Box::new(ListModelBackendCallback::new(backend)));
        if inner.is_null() {
            Err("RustListModel construction failed".to_owned())
        } else {
            Ok(Self {
                inner,
                _not_send_sync: PhantomData,
            })
        }
    }

    /// Insert `count` empty rows at `row`; QML views see the insertion.
    /// 在 `row` 处插入 `count` 个空行；QML 视图看到插入。
    pub fn insert_rows(&mut self, row: i32, count: i32) {
        ffi::prism_list_model_insert_rows(self.inner.pin_mut(), row, count);
    }

    /// Remove `count` rows starting at `row`.
    /// 移除从 `row` 起的 `count` 行。
    pub fn remove_rows(&mut self, row: i32, count: i32) {
        ffi::prism_list_model_remove_rows(self.inner.pin_mut(), row, count);
    }

    /// Announce that cells of `row` changed; `role_count` columns were
    /// affected (0 means all columns).
    /// 宣告 `row` 的单元格已变化；受影响列数为 `role_count`（0 表示全部列）。
    pub fn emit_data_changed(&mut self, row: i32, role_count: i32) {
        ffi::prism_list_model_emit_data_changed(self.inner.pin_mut(), row, role_count);
    }

    fn raw(&self) -> &ffi::RustListModel {
        self.inner
            .as_ref()
            .map(|model| model as &ffi::RustListModel)
            .expect("RustListModel is null")
    }

    /// Release ownership to the QML engine; used by `App::register_list_model`.
    /// 把所有权交给 QML 引擎；由 `App::register_list_model` 使用。
    pub(crate) fn into_raw(self) -> *mut ffi::RustListModel {
        self.inner.into_raw()
    }
}

/// Typed facade over `prism::SqlListModel`. The handle owns the C++ model until
/// it is moved into `App::register_sql_model`; it is neither `Send` nor `Sync`.
/// `prism::SqlListModel` 的类型化门面。句柄在移入 `App::register_sql_model`
/// 之前拥有 C++ 模型；既不是 `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prismqml::SqlListModel>();
/// ```
pub struct SqlListModel {
    inner: UniquePtr<ffi::SqlListModel>,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl SqlListModel {
    pub fn new() -> Result<Self, String> {
        let inner = ffi::prism_sql_model_new();
        if inner.is_null() {
            Err("prism::SqlListModel construction failed".to_owned())
        } else {
            Ok(Self {
                inner,
                _not_send_sync: PhantomData,
            })
        }
    }

    /// Open the SQLite database file (single database path).
    /// 打开 SQLite 数据库文件（单库路径）。
    pub fn open_database(&mut self, path: &str) -> bool {
        ffi::prism_sql_model_open_database(self.inner.pin_mut(), &QString::from(path))
    }

    /// Page size for LIMIT/OFFSET and keyset paging; must be set before
    /// `set_query`.
    /// LIMIT/OFFSET 与 keyset 分页的页大小；必须在 `set_query` 之前设置。
    pub fn set_page_size(&mut self, page_size: i32) {
        ffi::prism_sql_model_set_page_size(self.inner.pin_mut(), page_size);
    }

    /// keyset cursor columns (ORDER BY prefix); empty restores LIMIT/OFFSET.
    /// keyset 游标列（ORDER BY 前缀）；传空恢复 LIMIT/OFFSET。
    pub fn set_cursor_columns(&mut self, columns: &[&str]) {
        let mut list = QList::<QString>::default();
        for column in columns {
            list.append_clone(&QString::from(*column));
        }
        let columns = QStringList::from(&list);
        ffi::prism_sql_model_set_cursor_columns(self.inner.pin_mut(), &columns);
    }

    /// Attach a multi-shard router. The C++ bridge owns the callback by taking
    /// a parented child of the model, so it is destroyed with the model even
    /// after `into_raw` hands the model to the QML engine. Replacing or
    /// clearing the router drops the previous callback on this thread.
    /// 挂接多 shard 路由。C++ 桥接以模型的子对象形式拥有回调，因此即使
    /// `into_raw` 把模型交给 QML 引擎，回调仍随模型销毁；替换或清除路由时
    /// 会在当前线程释放上一个回调。
    pub fn set_router<R>(&mut self, router: R)
    where
        R: DbRouter + 'static,
    {
        let callback = SqlRouterCallback::new(move |params| router.route(params));
        ffi::prism_sql_model_set_router(self.inner.pin_mut(), Box::new(callback));
    }

    /// Detach the router and drop its callback. The model keeps the shard
    /// connections opened by the last routed query until the next
    /// `open_database` or `set_query`.
    /// 解绑路由并释放其回调。模型会保留上一次路由查询打开的 shard 连接，直到
    /// 下一次 `open_database` 或 `set_query`。
    pub fn clear_router(&mut self) {
        ffi::prism_sql_model_clear_router(self.inner.pin_mut());
    }

    /// Set the query without LIMIT/OFFSET plus its COUNT query and parameters.
    /// 设置不含 LIMIT/OFFSET 的查询、COUNT 查询与参数。
    pub fn set_query(&mut self, sql: &str, count_sql: &str, params: &[StoreValue]) {
        let params = values_to_variant_list(params);
        ffi::prism_sql_model_set_query(
            self.inner.pin_mut(),
            &QString::from(sql),
            &QString::from(count_sql),
            &params,
        );
    }

    pub fn refresh(&mut self) {
        ffi::prism_sql_model_refresh(self.inner.pin_mut());
    }

    pub fn count(&self) -> i32 {
        ffi::prism_sql_model_count(self.raw())
    }

    pub fn get_row(&mut self, index: i32) -> Option<ModelRow> {
        if index < 0 || index >= self.count() {
            return None;
        }
        let map = ffi::prism_sql_model_get_row(self.inner.pin_mut(), index);
        Some(row_from_variant_map(&map))
    }

    fn raw(&self) -> &ffi::SqlListModel {
        self.inner
            .as_ref()
            .map(|model| model as &ffi::SqlListModel)
            .expect("prism::SqlListModel is null")
    }

    /// Release ownership to the QML engine; used by `App::register_sql_model`.
    /// 把所有权交给 QML 引擎；由 `App::register_sql_model` 使用。
    pub(crate) fn into_raw(self) -> *mut ffi::SqlListModel {
        self.inner.into_raw()
    }
}
