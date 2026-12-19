# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

<#
build_win.ps1 - Windows packaging template for a prismqml Rust host app.

Steps: stage the payload (shared helper), run windeployqt against the release
executable, copy the PrismQML module, then compile installer.iss with ISCC.
Requires: MSVC environment (vcvars64), Qt SDK on PATH via QT_HOST_PATH, and
Inno Setup 6 (ISCC.exe). Nothing here signs the installer - see README.md.

build_win.ps1 —— prismqml Rust 宿主应用的 Windows 打包模板。步骤：暂存内容
（共享辅助）、对 release 可执行文件跑 windeployqt、拷入 PrismQML 模块，最后
用 ISCC 编译 installer.iss。前置：MSVC 环境（vcvars64）、QT_HOST_PATH 指向
Qt SDK、已装 Inno Setup 6（ISCC.exe）。本脚本不签名安装包——见 README.md。
#>
[CmdletBinding()]
param(
    [switch]$StageOnly   # Stop after windeployqt staging; skip ISCC (local
                         # smoke without Inno Setup installed).
                         # 只做 windeployqt 暂存，跳过 ISCC（本机未装
                         # Inno Setup 时的冒烟）。
)

$ErrorActionPreference = "Stop"
# This script lives at <repo>/rust/prism-host/packaging/windows/, so the
# repo root is four levels up from here.
# 本脚本位于 <仓库根>/rust/prism-host/packaging/windows/，故仓库根在此上四级。
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")
$PackagingDir = $PSScriptRoot

# ---- Edit these / 需要修改的值（与 package_common.sh 同源） ----------------
$AppName = if ($env:APP_NAME) { $env:APP_NAME } else { "PrismApp" }
$AppVersion = if ($env:APP_VERSION) { $env:APP_VERSION } else { "0.1.0" }
$AppExecutable = if ($env:APP_EXECUTABLE) { $env:APP_EXECUTABLE } else { "my-app" }
# ---------------------------------------------------------------------------

if (-not $env:QT_HOST_PATH) { throw "QT_HOST_PATH is required (Qt SDK root)" }
$WinDeployQt = Join-Path $env:QT_HOST_PATH "bin\windeployqt.exe"
if (-not (Test-Path $WinDeployQt)) { throw "windeployqt not found at $WinDeployQt" }

$ArtifactRoot = if ($env:PRISM_ARTIFACT_ROOT) { $env:PRISM_ARTIFACT_ROOT } else { Join-Path $RepoRoot ".artifacts" }
$StageDir = Join-Path $ArtifactRoot "rust\package\$AppName"
$AppDir = Join-Path $StageDir "app"
# Locate the release executable. Cargo resolves the repo-root config's
# target-dir against the directory above .cargo/, so it normally equals
# $ArtifactRoot\rust\target\release; cargo metadata is still consulted
# because a downstream CARGO_TARGET_DIR would move it elsewhere. Example
# binaries land under <target>\release\examples\, [[bin]] targets under
# <target>\release\. APP_EXE_DIR overrides everything.
# 定位 release 可执行文件。仓库根配置的 target-dir 相对 .cargo/ 的上级目录解析，
# 通常即 $ArtifactRoot\rust\target\release；仍查一次 cargo metadata 是因为下游
# 可能以 CARGO_TARGET_DIR 把它移到别处。example 产物在 <target>\release\examples\，
# [[bin]] 在 <target>\release\。APP_EXE_DIR 可整体覆盖。
if ($env:APP_EXE_DIR) {
    $ExeDir = $env:APP_EXE_DIR
} else {
    Push-Location $RepoRoot
    try {
        $MetadataJson = cargo metadata --manifest-path "rust\prism-host\Cargo.toml" --no-deps --format-version 1
        $TargetDirectory = ($MetadataJson | ConvertFrom-Json).target_directory
    } finally {
        Pop-Location
    }
    $ExeDir = Join-Path $TargetDirectory "release"
}
$Exe = Join-Path $ExeDir "$AppExecutable.exe"
if (-not (Test-Path $Exe)) {
    # Example-target fallback (cargo writes examples below release/).
    # example 目标回退查找（cargo 把 example 产物写在 release/ 之下）。
    $AltExe = Join-Path $ExeDir "examples\$AppExecutable.exe"
    if (Test-Path $AltExe) {
        $Exe = $AltExe
    } else {
        throw "release executable not found: $Exe or $AltExe (run cargo build --release --example first)"
    }
}

# ---- Stage payload (mirror of package_common.sh stage_payload) -------------
# Layout relative to the exe: qml/PrismQML (the app derives its import path
# from <exe dir>/qml), pages/, gallery.rcc, optional crash/.
# 相对 exe 的布局：qml/PrismQML（应用从 <exe 目录>/qml 推算 import 路径）、
# pages/、gallery.rcc、可选 crash/。
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $AppDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $AppDir "qml") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $AppDir "pages") | Out-Null
Copy-Item $Exe $AppDir
Copy-Item -Recurse (Join-Path $RepoRoot "prismqml\PrismQML") (Join-Path $AppDir "qml\PrismQML")
Copy-Item -Recurse (Join-Path $RepoRoot "examples\pages\*") (Join-Path $AppDir "pages")
Copy-Item (Join-Path $RepoRoot "examples\resources\gallery.rcc") $AppDir

# Optional crash-runtime step (stage-4 convention: <exe dir>/crash on
# Windows/Linux; macOS moves it to Contents/Frameworks/crash).
# 可选的崩溃运行时步骤（阶段 4 定稿约定：Windows/Linux 为 <exe 目录>/crash，
# macOS 移入 Contents/Frameworks/crash）。
if ($env:PRISM_CRASH_RUNTIME_DIR -and (Test-Path $env:PRISM_CRASH_RUNTIME_DIR)) {
    Copy-Item -Recurse $env:PRISM_CRASH_RUNTIME_DIR (Join-Path $AppDir "crash")
    Write-Host "crash runtime copied from $env:PRISM_CRASH_RUNTIME_DIR"
} else {
    Write-Host "PRISM_CRASH_RUNTIME_DIR unset or missing; skipping crash/ (optional)"
}

# ---- Collect the Qt runtime with windeployqt -------------------------------
# windeployqt does not know the PrismQML module; it only collects Qt's own
# plugins/QML modules for the executable it is given. PRISM_STAGE_ONLY (1 or
# true) skips this step: the packaging smoke runs on a machine without the
# full Qt SDK, and staging suffices to prove the executable was located.
# windeployqt 不认识 PrismQML 模块；它只为传入的可执行文件收集 Qt 自身的插件
# 与 QML 模块。PRISM_STAGE_ONLY（1 或 true）跳过本步：打包冒烟所在机器没有
# 完整 Qt SDK，暂存已足以证明可执行文件定位成功。
$SkipWinDeploy = [bool]$StageOnly -or ($env:PRISM_STAGE_ONLY -in @("1", "true"))
if (-not $SkipWinDeploy) {
    & $WinDeployQt --release --no-translations --no-system-d3d-compiler --qmldir (Join-Path $RepoRoot "prismqml\PrismQML") (Join-Path $AppDir "$AppExecutable.exe")
    if ($LASTEXITCODE -ne 0) { throw "windeployqt failed with exit code $LASTEXITCODE" }
} else {
    Write-Host "windeployqt skipped (stage-only)"
}

if ($StageOnly) {
    Write-Host "STAGE_OK $AppDir"
    return
}

# ---- Build the installer ---------------------------------------------------
# 生成安装包
# Inno Setup installs ISCC.exe into either Program Files folder depending on
# the installer version; search both. "${env:ProgramFiles(x86)}" is the valid
# variable form for the parenthesized name.
# Inno Setup 按安装包版本把 ISCC.exe 装进两个 Program Files 目录之一；两处都
# 找。带括号的变量名必须写成 "${env:ProgramFiles(x86)}" 形式。
$IscssCandidates = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
)
$Issc = $IscssCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $Issc) { throw "ISCC.exe not found (install Inno Setup 6, choco install innosetup)" }

$IssFile = Join-Path $PackagingDir "windows\installer.iss"
& $Issc "/DMyAppVersion=$AppVersion" "/DMyAppSourceDir=$AppDir" "/DMyAppOutputDir=$StageDir" "/DMyAppExeName=$AppExecutable.exe" $IssFile
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

Write-Host "PACKAGE_OK $AppName $AppVersion -> $StageDir"