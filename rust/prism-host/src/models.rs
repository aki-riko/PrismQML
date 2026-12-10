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

use crate::ffi;
use crate::store::StoreValue;

/// One model row: ordered `(column, value)` cells.
/// 一行模型数据：有序的 `(列名, 值)` 单元格。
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
        StoreValue::F64(value) => QVariant::from(value),
        StoreValue::String(value) => QVariant::from(&QString::from(value.as_str())),
    }
}

fn value_from_variant(variant: &QVariant) -> StoreValue {
    match variant.type_id() {
        QMetaTypeType::Bool => StoreValue::Bool(variant.value::<bool>().unwrap_or_default()),
        QMetaTypeType::Int => StoreValue::I32(variant.value::<i32>().unwrap_or_default()),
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
/// assert_send::<prism_host::TableListModel>();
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

/// Typed facade over `prism::SqlListModel`. The handle owns the C++ model until
/// it is moved into `App::register_sql_model`; it is neither `Send` nor `Sync`.
/// `prism::SqlListModel` 的类型化门面。句柄在移入 `App::register_sql_model`
/// 之前拥有 C++ 模型；既不是 `Send` 也不是 `Sync`。
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<prism_host::SqlListModel>();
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
