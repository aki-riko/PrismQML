// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Theme and skin enums plus the App-level theme facade.
//! 主题/皮肤枚举与 App 级主题门面。

use cxx_qt_lib::QString;

use crate::app::App;

/// Light/dark theme, matching `prism::Theme` (0/1/2).
/// 明暗主题，与 `prism::Theme`（0/1/2）对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Theme {
    Light = 0,
    Dark = 1,
    Auto = 2,
}

impl TryFrom<i32> for Theme {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Light),
            1 => Ok(Self::Dark),
            2 => Ok(Self::Auto),
            other => Err(other),
        }
    }
}

/// Skin (design language), matching `prism::Skin` (0/1/2/3).
/// 皮肤（设计语言），与 `prism::Skin`（0/1/2/3）对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Skin {
    Fluent = 0,
    Neobrutalism = 1,
    VintageTicket = 2,
    Neumorphism = 3,
}

impl TryFrom<i32> for Skin {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Fluent),
            1 => Ok(Self::Neobrutalism),
            2 => Ok(Self::VintageTicket),
            3 => Ok(Self::Neumorphism),
            other => Err(other),
        }
    }
}

impl App {
    // Theme functions live on App so safe code cannot call them before a Qt
    // application exists. The C++ functions are process-global.
    // 主题函数放在 App 上，使安全代码无法在 Qt 应用存在之前调用；C++ 侧是
    // 进程级自由函数。
    pub fn set_theme(&mut self, theme: Theme) {
        crate::bridge_services::ffi_services::prism_set_theme(theme as i32);
    }

    pub fn get_theme(&self) -> Theme {
        match Theme::try_from(crate::bridge_services::ffi_services::prism_get_theme()) {
            Ok(theme) => theme,
            Err(raw) => {
                eprintln!("prism-host: prism::Theme returned unknown value {raw}");
                debug_assert!(false, "prism::Theme returned unknown value {raw}");
                Theme::Auto
            }
        }
    }

    pub fn set_skin(&mut self, skin: Skin) {
        crate::bridge_services::ffi_services::prism_set_skin(skin as i32);
    }

    pub fn get_skin(&self) -> Skin {
        match Skin::try_from(crate::bridge_services::ffi_services::prism_get_skin()) {
            Ok(skin) => skin,
            Err(raw) => {
                eprintln!("prism-host: prism::Skin returned unknown value {raw}");
                debug_assert!(false, "prism::Skin returned unknown value {raw}");
                Skin::Fluent
            }
        }
    }

    pub fn is_dark(&self) -> bool {
        crate::bridge_services::ffi_services::prism_is_dark()
    }

    pub fn set_accent_color(&mut self, color: &str) {
        crate::bridge_services::ffi_services::prism_set_accent_color(&QString::from(color));
    }

    pub fn get_accent_color(&self) -> String {
        crate::bridge_services::ffi_services::prism_get_accent_color().to_string()
    }

    pub fn set_reduce_motion(&mut self, enabled: bool) {
        crate::bridge_services::ffi_services::prism_set_reduce_motion(enabled);
    }

    pub fn is_reduce_motion(&self) -> bool {
        crate::bridge_services::ffi_services::prism_is_reduce_motion()
    }
}
