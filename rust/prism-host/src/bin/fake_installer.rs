// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Fake installer for the updater runtime probe. It writes the marker path
//! given as its first argument (contents: the remaining arguments joined by
//! single spaces) and exits 0.
//! 更新器运行时探针使用的假安装包。它把第一个参数作为标记文件路径写入
//! （内容为其余参数以单个空格连接），随后以 0 退出。
//!
//! Usage: fake_installer <marker-path> [args...]
//! 用法：fake_installer <标记文件路径> [参数...]

// Launch through ShellExecuteW without flashing a console window.
// 经 ShellExecuteW 启动时不弹出控制台窗口。
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::Path;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(marker_path) = args.next() else {
        std::process::exit(2);
    };
    let forwarded: Vec<String> = args.collect();
    let marker = Path::new(&marker_path);
    if let Some(parent) = marker.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("fake_installer: cannot create parent: {error}");
                std::process::exit(3);
            }
        }
    }
    let contents = format!("{}\n", forwarded.join(" "));
    if let Err(error) = std::fs::write(marker, contents) {
        eprintln!("fake_installer: cannot write marker: {error}");
        std::process::exit(3);
    }
    std::process::exit(0);
}
