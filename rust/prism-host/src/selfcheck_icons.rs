// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Acceptance checks for the icon facade, run from the `selfcheck` example.
//! 图标门面的验收检查，由 `selfcheck` 示例调用。

use std::path::Path;

use crate::app::App;
use crate::{Icon, Theme};

fn check(failures: &mut i32, name: &str, ok: bool, detail: String) {
    println!(
        "CHECK icon {:<22} {}  {}",
        name,
        if ok { "PASS" } else { "FAIL" },
        detail
    );
    if !ok {
        *failures += 1;
    }
}

/// Real icon path, theme colors, and resource-root round-trip.
/// 真实图标路径、主题颜色与资源根往返。
pub(crate) fn run_icon_checks(app: &mut App) -> i32 {
    let mut failures = 0;
    const ICON_NAME: &str = "Settings";
    const ICON_SUFFIX: &str = "/Settings.svg";

    // 1) A real icon resolves to the same path through both public helpers, and
    // that resource exists (qrc or filesystem).
    // 1) 真实图标经两个公开助手解析到同一路径，且资源确实存在（qrc 或文件系统）。
    let path = Icon::path(ICON_NAME, Theme::Light);
    let provider_path = Icon::get_path(ICON_NAME);
    let on_storage = if path.starts_with("qrc:") {
        Icon::is_valid(ICON_NAME)
    } else {
        Path::new(&path).is_file()
    };
    let original_root = path.strip_suffix(ICON_SUFFIX).unwrap_or("");
    check(
        &mut failures,
        "path exists",
        !path.is_empty() && path == provider_path && on_storage && !original_root.is_empty(),
        format!("path={path} provider={provider_path} root={original_root} stored={on_storage}"),
    );

    // 2) Icon color follows the theme through the theme API, not only the
    // explicit Theme values.
    // 2) 图标颜色通过主题 API 跟随明暗切换，而不只是显式 Theme 值。
    let original_theme = app.get_theme();
    app.set_theme(Theme::Light);
    let light_auto = Icon::resolve_color(Theme::Auto, false);
    app.set_theme(Theme::Dark);
    let dark_auto = Icon::resolve_color(Theme::Auto, false);
    app.set_theme(original_theme);
    let light = Icon::resolve_color(Theme::Light, false);
    let dark = Icon::resolve_color(Theme::Dark, false);
    let reversed = Icon::resolve_color(Theme::Light, true);
    check(
        &mut failures,
        "theme color",
        light == "#1a1a1a"
            && dark == "#ffffff"
            && light_auto == light
            && dark_auto == dark
            && reversed == dark,
        format!(
            "light={light} dark={dark} auto_light={light_auto} auto_dark={dark_auto} reversed={reversed}"
        ),
    );

    // 3) setIconResourceRoot -> getPath round-trip, then restore import-path
    // resolution with an empty root.
    // 3) setIconResourceRoot -> getPath 往返，随后用空根恢复导入路径解析。
    let probe_root = std::env::temp_dir().join("prismqml-icon-root-probe");
    let probe_root = probe_root.to_string_lossy().into_owned();
    let expected = format!("{probe_root}/{}.svg", ICON_NAME);
    Icon::set_resource_root(&probe_root);
    let round_trip =
        Icon::get_path(ICON_NAME) == expected && Icon::path(ICON_NAME, Theme::Light) == expected;
    Icon::set_resource_root("");
    let restored = Icon::path(ICON_NAME, Theme::Light) == path;
    check(
        &mut failures,
        "resource root round-trip",
        round_trip && restored,
        format!("probe={expected} restored={restored}"),
    );

    failures
}
