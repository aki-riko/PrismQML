// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R0.5 link probe: Rust owns an app-level QObject while the framework
//! services come from the existing C++ `prism` static library.
//! R0.5 链接探针：Rust 持有应用级 QObject，框架服务来自现有 C++ `prism` 静态库。

#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("link_probe_host.h");
        fn run_link_probe(pages_dir: &QString, artifact_dir: &QString) -> i32;
    }

    extern "RustQt" {
        #[qobject]
        #[qproperty(i32, clicks)]
        #[qproperty(QString, hostName)]
        type ProbeBackend = super::ProbeBackendRust;

        #[qinvokable]
        fn bump(self: Pin<&mut ProbeBackend>);
    }

    impl cxx_qt::Constructor<()> for ProbeBackend {}
}

/// App-level state exposed to QML as `probeBackend`.
/// 以 `probeBackend` 暴露给 QML 的应用级状态。
pub struct ProbeBackendRust {
    pub clicks: i32,
    pub hostName: QString,
}

impl Default for ProbeBackendRust {
    fn default() -> Self {
        Self {
            clicks: 0,
            hostName: QString::from("rust"),
        }
    }
}

impl qobject::ProbeBackend {
    pub fn bump(mut self: Pin<&mut Self>) {
        let next = *self.clicks() + 1;
        self.as_mut().set_clicks(next);
    }
}

impl cxx_qt::Initialize for qobject::ProbeBackend {
    fn initialize(self: Pin<&mut Self>) {}
}
