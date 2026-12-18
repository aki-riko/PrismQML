// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Windows A/B update-slot resolution for the Rust host's dual-slot updater,
//! mirroring Python's `core/update_slots.py` + `SlotUpdatePreparation.stage`:
//! resolve the slot containing this process's executable, launch the
//! installer into the opposite slot with `/PRISMCURRENTSLOT=`, poll
//! `prism-update-slot.ini` until the installer-written launch slot flips to
//! the target, then report success — or failure after the 15-minute budget.
//! Rust 宿主双槽更新器的 Windows A/B 槽解析，镜像 Python 的
//! `core/update_slots.py` + `SlotUpdatePreparation.stage`：解析本进程可执行
//! 文件所在槽位，以 `/PRISMCURRENTSLOT=` 参数把安装包启动到对侧槽位，轮询
//! `prism-update-slot.ini` 直到安装器写入的启动槽翻到目标，随后报告成功——
//! 或在 15 分钟预算耗尽后报告失败。
//!
//! Platform scope: staging is only implemented here on Windows, matching
//! Python's platform split where `stage` warns and returns false elsewhere.
//! 平台范围：暂存只在此处实现 Windows 版本，与 Python 在其余平台让 `stage`
//! 告警并返回 false 的平台划分一致。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Poll interval, matching Python's `_PREPARATION_POLL_MS = 500`.
/// 轮询间隔，与 Python 的 `_PREPARATION_POLL_MS = 500` 一致。
const PREPARATION_POLL: Duration = Duration::from_millis(500);

/// Total staging budget, matching Python's `_PREPARATION_TIMEOUT_SECONDS`.
/// 暂存总预算，与 Python 的 `_PREPARATION_TIMEOUT_SECONDS` 一致。
const PREPARATION_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// The state file the installer writes, matching Python's
/// `SLOT_STATE_FILENAME`.
/// 安装器写入的状态文件，与 Python 的 `SLOT_STATE_FILENAME` 一致。
const SLOT_STATE_FILENAME: &str = "prism-update-slot.ini";

fn normalize_slot(value: &str) -> &'static str {
    let upper = value.trim().to_ascii_uppercase();
    match upper.as_str() {
        "A" => "A",
        "B" => "B",
        _ => "",
    }
}

/// The A/B slot whose directory is named `slot-a` / `slot-b` containing
/// `executable`; empty otherwise. Mirrors `current_update_slot`.
/// 目录名为 `slot-a` / `slot-b` 且包含 `executable` 的 A/B 槽位；否则为空。
/// 镜像 `current_update_slot`。
fn current_update_slot(executable: &Path) -> &'static str {
    match executable.parent().and_then(|dir| dir.file_name()) {
        Some(name) => normalize_slot(
            name.to_string_lossy()
                .strip_prefix("slot-")
                .unwrap_or(""),
        ),
        None => "",
    }
}

/// The shared install root two levels above the slot directory, or `None`
/// when the executable is not inside a slot. Mirrors `update_root`.
/// 槽位目录之上两级的共享安装根；可执行文件不在槽位内时为 `None`。镜像
/// `update_root`。
fn update_root(executable: &Path) -> Option<PathBuf> {
    if current_update_slot(executable).is_empty() {
        return None;
    }
    executable.parent()?.parent().map(|root| root.to_path_buf())
}

/// The path of `slot-<a|b>/<exe name>` for one slot. Mirrors
/// `executable_for_slot`.
/// 一个槽位的 `slot-<a|b>/<可执行名>` 路径。镜像 `executable_for_slot`。
fn executable_for_slot(slot: &str, executable: &Path) -> Option<PathBuf> {
    let normalized = normalize_slot(slot);
    if normalized.is_empty() {
        return None;
    }
    let root = update_root(executable)?;
    let name = executable.file_name()?;
    Some(
        root.join(format!("slot-{}", normalized.to_lowercase()))
            .join(name),
    )
}

/// Read `[Slots] LaunchSlot` from the installer-written ini without pulling
/// in an ini crate: accept UTF-8/UTF-16(BOM) bytes, find the section header
/// and the key line within it. Mirrors `read_launch_slot`'s accepted values.
/// 不经 ini crate 读取安装器写入 ini 的 `[Slots] LaunchSlot`：接受
/// UTF-8/UTF-16(BOM) 字节，找到节头及其中的键行。接受值与
/// `read_launch_slot` 一致。
fn read_launch_slot(root: &Path) -> String {
    let state = root.join(SLOT_STATE_FILENAME);
    let raw = match std::fs::read(&state) {
        Ok(raw) => raw,
        Err(_) => return String::new(),
    };
    let text = if raw.starts_with(&[0xff, 0xfe]) || raw.starts_with(&[0xfe, 0xff]) {
        // UTF-16 with BOM: decode manually — content is ASCII.
        // 带 BOM 的 UTF-16：手动解码——内容是 ASCII。
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        units
            .iter()
            .map(|unit| char::from_u32(*unit as u32).unwrap_or('\u{fffd}'))
            .collect::<String>()
    } else {
        let trimmed = raw
            .strip_prefix(&[0xef, 0xbb, 0xbf])
            .unwrap_or(&raw);
        String::from_utf8_lossy(trimmed).into_owned()
    };
    let mut in_section = false;
    let mut value = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(section) = line.strip_prefix('[') {
            in_section = section.trim_end_matches(']') == "Slots";
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((key, rest)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("launchslot") {
                value = rest.trim().trim_matches('"').to_owned();
            }
        }
    }
    value
}

/// Stage one installer into the opposite slot and wait it out on the calling
/// thread. Mirrors Python's `SlotUpdatePreparation.stage` + `_poll`: launch
/// through ShellExecuteW (the same manifest-aware semantics as
/// `prism::Updater::runInstallerAndQuit` on Windows), then poll until the
/// installer-written launch slot flips to the target or the budget expires.
/// The caller runs this between event-loop turns (Rust hosts have no timer
/// plumbing outside Qt), like the C++ host's synchronous installer launch.
/// 把一个安装包暂存到对侧槽位并在调用线程上等待完成。镜像 Python 的
/// `SlotUpdatePreparation.stage` + `_poll`：经 ShellExecuteW 启动（与 Windows
/// 上 `prism::Updater::runInstallerAndQuit` 相同的感知清单语义），随后轮询
/// 直到安装器写入的启动槽翻到目标或预算耗尽。调用方在事件循环间隙运行它
/// （Rust 宿主在 Qt 之外没有定时器管线），如同 C++ 宿主的同步安装器启动。
pub(crate) fn stage_windows_installer(installer_path: &str, silent_args: &str) -> bool {
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("prism-host: updater slot staging failed: {error}");
            return false;
        }
    };
    let current_slot = current_update_slot(&executable);
    let target_slot = match current_slot {
        "A" => "B",
        "B" => "A",
        _ => {
            eprintln!(
                "prism-host: updater slot staging: executable not inside \
                 slot-a/slot-b: {}",
                executable.display()
            );
            return false;
        }
    };
    if !Path::new(installer_path).is_file() {
        eprintln!(
            "prism-host: updater slot staging: installer does not exist: \
             {installer_path}"
        );
        return false;
    }
    let root = match update_root(&executable) {
        Some(root) => root,
        None => return false,
    };
    let target_executable = match executable_for_slot(target_slot, &executable) {
        Some(path) if path.is_file() => path,
        Some(path) => {
            eprintln!(
                "prism-host: updater slot staging: target slot executable \
                 missing: {}",
                path.display()
            );
            return false;
        }
        None => return false,
    };

    // Installer arguments mirror Python's `_installer_arguments`: drop any
    // caller-supplied /PRISMCURRENTSLOT and append ours.
    // 安装器参数镜像 Python 的 `_installer_arguments`：丢掉调用方给的
    // /PRISMCURRENTSLOT，再附上我们的。
    let mut arguments: Vec<String> = silent_args
        .split(' ')
        .filter(|argument| {
            !argument.is_empty()
                && !argument
                    .to_ascii_uppercase()
                    .starts_with("/PRISMCURRENTSLOT=")
        })
        .map(str::to_owned)
        .collect();
    arguments.push(format!("/PRISMCURRENTSLOT={current_slot}"));

    if !launch_installer(installer_path, &arguments) {
        return false;
    }
    let deadline = Instant::now() + PREPARATION_TIMEOUT;
    loop {
        if read_launch_slot(&root) == target_slot && target_executable.is_file() {
            return true;
        }
        if Instant::now() >= deadline {
            eprintln!("prism-host: updater slot staging timed out after 15 minutes");
            return false;
        }
        std::thread::sleep(PREPARATION_POLL);
    }
}

// Launch through ShellExecuteW like cpp/src/Updater.cpp does on Windows
// (manifest-aware elevation), so staged installers behave exactly like the
// C++ host's runInstallerAndQuit launches. A detached Command with the same
// path would bypass the UAC manifest prompt.
// 与 cpp/src/Updater.cpp 在 Windows 上一样经 ShellExecuteW 启动（感知清单的
// 提权），使暂存的安装包行为与 C++ 宿主 runInstallerAndQuit 的启动完全一致。
// 改用分离的 Command 走同一路径会绕过 UAC 清单提示。
fn launch_installer(installer_path: &str, arguments: &[String]) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_command: i32,
        ) -> isize;
    }
    let wide = |text: &str| -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let operation = wide("open");
    let file = wide(installer_path);
    let parameters = wide(&arguments.join(" "));
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL, as the C++ host passes 1. / 与 C++ 宿主传 1 相同。
        )
    };
    if result <= 32 {
        eprintln!(
            "prism-host: failed to launch installer (ShellExecute returned \
             {result}): {installer_path}"
        );
        return false;
    }
    true
}