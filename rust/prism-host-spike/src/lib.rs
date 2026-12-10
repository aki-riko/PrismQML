// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R0 probe: minimal PrismQML host driven from Rust via CXX-Qt.
//! R0 探针：用 CXX-Qt 从 Rust 驱动最小 PrismQML 宿主。

#![allow(non_snake_case)]

use std::pin::Pin;

use cxx_qt_lib::{QColor, QString};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qcolor.h");
        type QColor = cxx_qt_lib::QColor;

        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;

        include!("prism_context_shim.h");
        fn configure_prism_qml_environment();
        fn install_prism_context(engine: Pin<&mut QQmlApplicationEngine>);
    }

    extern "RustQt" {
        #[qobject]
        #[qproperty(QString, theme)]
        #[qproperty(bool, isDark)]
        #[qproperty(QString, skin)]
        #[qproperty(bool, reduceMotion)]
        #[qproperty(bool, highContrast)]
        #[qproperty(QString, fontFamily)]
        #[qproperty(QString, fontMonospace)]
        #[qproperty(QColor, accentColor)]
        #[qproperty(QColor, accentColorLight)]
        #[qproperty(QColor, accentColorDark)]
        type ThemeManager = super::ThemeManagerRust;

        #[qinvokable]
        fn setThemeFromQml(self: Pin<&mut ThemeManager>, value: &QString);

        #[qinvokable]
        fn setSkinFromQml(self: Pin<&mut ThemeManager>, value: &QString);

        #[qinvokable]
        fn setAccentColor(self: Pin<&mut ThemeManager>, value: &QString);
    }

    impl cxx_qt::Constructor<()> for ThemeManager {}
}

/// Minimal ThemeManager state consumed by QML's Enums singleton.
/// QML 的 Enums 单例所消费的最小 ThemeManager 状态。
pub struct ThemeManagerRust {
    pub theme: QString,
    pub isDark: bool,
    pub skin: QString,
    pub reduceMotion: bool,
    pub highContrast: bool,
    pub fontFamily: QString,
    pub fontMonospace: QString,
    pub accentColor: QColor,
    pub accentColorLight: QColor,
    pub accentColorDark: QColor,
}

impl Default for ThemeManagerRust {
    fn default() -> Self {
        Self {
            theme: QString::from("dark"),
            isDark: true,
            skin: QString::from("fluent"),
            reduceMotion: false,
            highContrast: false,
            fontFamily: QString::from(
                "Segoe UI Variable, Segoe UI, Microsoft YaHei UI, sans-serif",
            ),
            fontMonospace: QString::from("Cascadia Code, Consolas, monospace"),
            accentColor: QColor::from_rgb(0x0e, 0x5a, 0x9c),
            accentColorLight: QColor::from_rgb(0x12, 0x75, 0xcb),
            accentColorDark: QColor::from_rgb(0x0a, 0x3f, 0x6d),
        }
    }
}

impl qobject::ThemeManager {
    pub fn setThemeFromQml(mut self: Pin<&mut Self>, value: &QString) {
        let next = value.to_string();
        self.as_mut().set_theme(QString::from(next.as_str()));
        self.as_mut().set_isDark(next != "light");
    }

    pub fn setSkinFromQml(mut self: Pin<&mut Self>, value: &QString) {
        self.as_mut().set_skin(QString::from(value.to_string().as_str()));
    }

    pub fn setAccentColor(mut self: Pin<&mut Self>, value: &QString) {
        if let Some(color) = parse_hex_color(&value.to_string()) {
            self.as_mut().set_accentColor(color);
        }
    }
}

impl cxx_qt::Initialize for qobject::ThemeManager {
    #[allow(unused_variables)]
    fn initialize(self: Pin<&mut Self>) {}
}

fn parse_hex_color(text: &str) -> Option<QColor> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()? as i32;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()? as i32;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()? as i32;
    Some(QColor::from_rgb(red, green, blue))
}
