// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Stage 2: a cxx-qt QObject with one property and one invokable.
//! 阶段 2: 一个带属性与 invokable 的 cxx-qt QObject。

use core::pin::Pin;

use cxx_qt_lib::QString;

/// The bridge definition for the probe QObject.
/// 探针 QObject 的桥接定义。
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QML type ProbeObject, backed by ProbeObjectRust.
        /// QML 类型 ProbeObject, 由 ProbeObjectRust 支撑。
        #[qobject]
        #[qml_element]
        #[qproperty(i32, count)]
        #[qproperty(QString, label)]
        type ProbeObject = super::ProbeObjectRust;

        #[qinvokable]
        #[cxx_name = "incrementCount"]
        fn increment_count(self: Pin<&mut Self>);
    }
}

/// Rust storage for the QObject.
/// QObject 的 Rust 存储。
#[derive(Default)]
pub struct ProbeObjectRust {
    count: i32,
    label: QString,
}

impl qobject::ProbeObject {
    /// Increment the count and refresh the label.
    /// 递增计数并刷新标签。
    pub fn increment_count(mut self: Pin<&mut Self>) {
        let next = *self.count() + 1;
        self.as_mut().set_count(next);
        self.as_mut()
            .set_label(QString::from(&format!("count={next}")[..]));
    }
}
