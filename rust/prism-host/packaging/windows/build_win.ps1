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
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..\..")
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
$ExeDir = Join-Path $ArtifactRoot "rust\target\release"
$Exe = Join-Path $ExeDir "$AppExecutable.exe"
if (-not (Test-Path $Exe)) { throw "release executable not found: $Exe (run cargo build --release first)" }

# ---- Stage payload (mirror of package_common.sh stage_payload) -------------
# 暂存负载（package_common.sh 的 stage_payload 等价物）
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $AppDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $AppDir "pages") | Out-Null
Copy-Item $Exe $AppDir
Copy-Item -Recurse (Join-Path $RepoRoot "prismqml\PrismQML") (Join-Path $AppDir "PrismQML")
Copy-Item -Recurse (Join-Path $RepoRoot "examples\pages\*") (Join-Path $AppDir "pages")
Copy-Item (Join-Path $RepoRoot "examples\resources\gallery.rcc") $AppDir

# A launcher that sets PRISMQML_QML_DIR (parent of the bundled PrismQML
# module) before exec-ing the real executable, so resolveImportPath works
# without the source tree. The .iss points its icons/Run entry here.
# 启动器：先设 PRISMQML_QML_DIR（随包 PrismQML 模块的父目录）再拉起真正的
# 可执行文件，使 resolveImportPath 无需源码树也能解析。iss 的图标与 Run
# 条目指向它。
$Launcher = @"
@echo off
set "PRISMQML_QML_DIR=%~dp0"
"%~dp0$AppExecutable.exe" %*
"@
Set-Content -Path (Join-Path $AppDir "launch.bat") -Value $Launcher -Encoding ASCII

# ---- Collect the Qt runtime with windeployqt -------------------------------
# windeployqt does not know the PrismQML module; it only collects Qt's own
# plugins/QML modules for the executable it is given.
# windeployqt 不认识 PrismQML 模块；它只为传入的可执行文件收集 Qt 自身的
# 插件与 QML 模块。
& $WinDeployQt --release --no-translations --no-system-d3d-compiler --qmldir (Join-Path $RepoRoot "prismqml\PrismQML") (Join-Path $AppDir "$AppExecutable.exe")
if ($LASTEXITCODE -ne 0) { throw "windeployqt failed with exit code $LASTEXITCODE" }

if ($StageOnly) {
    Write-Host "STAGE_OK $AppDir"
    return
}

# ---- Build the installer ---------------------------------------------------
# 生成安装包
$IscssCandidates = @(
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
)
$Issc = $IscssCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $Issc) { throw "ISCC.exe not found (install Inno Setup 6, choco install innosetup)" }

$IssFile = Join-Path $PackagingDir "windows\installer.iss"
& $Issc "/DMyAppVersion=$AppVersion" "/DMyAppSourceDir=$AppDir" "/DMyAppOutputDir=$StageDir" "/DMyAppExeName=$AppExecutable.exe" $IssFile
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

Write-Host "PACKAGE_OK $AppName $AppVersion -> $StageDir"