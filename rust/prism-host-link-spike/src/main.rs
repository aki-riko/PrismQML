// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

use std::path::PathBuf;

use cxx_qt_lib::QString;
use prism_host_link_spike::qobject::run_link_probe;

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let pages_dir = manifest_dir.join("qml");

    // PRISM_ARTIFACT_ROOT overrides the repository artifact root (AGENTS.md 1.3).
    // PRISM_ARTIFACT_ROOT 覆盖仓库产物根目录（见 AGENTS.md 1.3）。
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("link-spike");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!("LINK_PROBE_FAIL cannot create {}: {error}", artifact_dir.display());
        std::process::exit(3);
    }

    let exit_code = run_link_probe(
        &QString::from(pages_dir.to_string_lossy().as_ref()),
        &QString::from(artifact_dir.to_string_lossy().as_ref()),
    );
    std::process::exit(exit_code);
}
