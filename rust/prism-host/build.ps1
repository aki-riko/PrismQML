# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

param(
    [string]$VcVars = $env:PRISM_VCVARS64,
    [string]$QtHostPath = $env:QT_HOST_PATH,
    [int]$Jobs = 4
)

$ErrorActionPreference = 'Stop'

if (-not $VcVars) {
    throw 'PRISM_VCVARS64 is required (path to vcvars64.bat)'
}
if (-not $QtHostPath) {
    throw 'QT_HOST_PATH is required (Qt MSVC SDK root)'
}

$env:QMAKE = Join-Path $QtHostPath 'bin\qmake.exe'
$env:QT_HOST_PATH = $QtHostPath
# Bound the nested CMake build and cargo jobs. 限制内层 CMake 构建与 cargo 的并行度。
$env:CMAKE_BUILD_PARALLEL_LEVEL = "$Jobs"

$manifest = Join-Path $PSScriptRoot 'Cargo.toml'

# Release matches the /MD CRT used by the release Qt libraries prism links.
# Release 与 prism 链接的 Qt 发布版库所用 /MD CRT 一致。
cmd.exe /d /c "call `"$VcVars`" >nul 2>&1 && cargo build --release -j $Jobs --manifest-path `"$manifest`" --example basic --features selfcheck"
exit $LASTEXITCODE
