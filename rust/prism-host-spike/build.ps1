# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

param(
    [string]$VcVars = $env:PRISM_VCVARS64,
    [string]$QtHostPath = $env:QT_HOST_PATH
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

$manifest = Join-Path $PSScriptRoot 'Cargo.toml'

cmd.exe /d /c "call `"$VcVars`" >nul 2>&1 && cargo build --manifest-path `"$manifest`""
exit $LASTEXITCODE
