// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Theme and skin enums plus the App-level theme facade.
//! 主题/皮肤枚举与 App 级主题门面。

use cxx_qt_lib::QString;

use crate::app::App;
use crate::ffi;

// Theme access goes through the App handle because ThemeManager::instance()
// is only constructed once a prism::App exists; calling the global getters
// before the first App would build a second, uninitialized singleton.
// 主题访问走 App 句柄：ThemeManager::instance() 只在 prism::App 存在后才构造，
// 在首个 App 之前调用全局 getter 会另建一个未初始化的单例。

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
        ffi::prism_set_theme(theme as i32);
    }

    pub fn get_theme(&self) -> Theme {
        match Theme::try_from(ffi::prism_app_get_theme(self.inner())) {
            Ok(theme) => theme,
            Err(raw) => {
                eprintln!("prism-host: prism::Theme returned unknown value {raw}");
                debug_assert!(false, "prism::Theme returned unknown value {raw}");
                Theme::Auto
            }
        }
    }

    pub fn set_skin(&mut self, skin: Skin) {
        ffi::prism_set_skin(skin as i32);
    }

    pub fn get_skin(&self) -> Skin {
        match Skin::try_from(ffi::prism_app_get_skin(self.inner())) {
            Ok(skin) => skin,
            Err(raw) => {
                eprintln!("prism-host: prism::Skin returned unknown value {raw}");
                debug_assert!(false, "prism::Skin returned unknown value {raw}");
                Skin::Fluent
            }
        }
    }

    pub fn is_dark(&self) -> bool {
        ffi::prism_app_is_dark(self.inner())
    }

    pub fn set_accent_color(&mut self, color: &str) {
        ffi::prism_app_set_accent_color(self.inner(), &QString::from(color));
    }

    pub fn get_accent_color(&self) -> String {
        ffi::prism_app_get_accent_color(self.inner()).to_string()
    }

    pub fn set_reduce_motion(&mut self, enabled: bool) {
        ffi::prism_set_reduce_motion(enabled);
    }

    pub fn is_reduce_motion(&self) -> bool {
        ffi::prism_is_reduce_motion()
    }
}
