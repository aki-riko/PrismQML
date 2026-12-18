# coding: utf-8
# Stage a distributable Windows app directory from a built Rust host example.
# 从已构建的 Rust 宿主示例收集可分发的 Windows 应用目录。
#
# Inputs / 输入:
#   -ExePath      release executable                    发布版可执行文件路径
#   -QtBinDir     Qt bin directory (windeployqt lives here)  Qt bin 目录（windeployqt 在此）
#   -QmlSrcDir    PrismQML module source dir           PrismQML 模块源码目录
#   -AppDir       staging output directory             暂存输出目录
#   -SkipDeploy   stage files without windeployqt     只收集文件不跑 windeployqt
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [string]$QtBinDir = "",
    [string]$QmlSrcDir = "",
    [Parameter(Mandatory = $true)][string]$AppDir,
    [switch]$SkipDeploy
)
$ErrorActionPreference = "Stop"

# PS 5.1 reads BOM-less files as ANSI and corrupts UTF-8 Chinese comments,
# silently swallowing the following line; re-save this file with a UTF-8 BOM
# on first run if it lacks one.
# PS 5.1 把无 BOM 文件按 ANSI 读，UTF-8 中文注释会静默吞掉下一行；若本
# 文件无 BOM 则在首次运行时按 UTF-8 BOM 重存。
$path = $PSCommandPath
$bytes = [System.IO.File]::ReadAllBytes($path)
if ($bytes.Length -lt 3 -or $bytes[0] -ne 0xEF -or $bytes[1] -ne 0xBB -or $bytes[2] -ne 0xBF) {
    $text = [System.Text.Encoding]::UTF8.GetString($bytes)
    [System.IO.File]::WriteAllText($path, $text, (New-Object System.Text.UTF8Encoding $true))
}

if (-not (Test-Path $ExePath)) { throw "exe not found: $ExePath" }
New-Item -ItemType Directory -Force -Path $AppDir | Out-Null

Copy-Item $ExePath -Destination $AppDir -Force

if ($QmlSrcDir) {
    # windeployqt copies Qt modules only; PrismQML must ship next to the exe
    # with its qmldir files and be resolved through PRISMQML_QML_DIR at runtime.
    # windeployqt 只收集 Qt 模块；PrismQML 必须随包携带 qmldir，运行期经
    # PRISMQML_QML_DIR 解析。
    $qmlTarget = Join-Path $AppDir "qml\PrismQML"
    New-Item -ItemType Directory -Force -Path (Split-Path $qmlTarget) | Out-Null
    Copy-Item $QmlSrcDir -Destination $qmlTarget -Recurse -Force
}

if (-not $SkipDeploy) {
    if (-not $QtBinDir) { throw "-QtBinDir is required unless -SkipDeploy" }
    $windeployqt = Join-Path $QtBinDir "windeployqt.exe"
    if (-not (Test-Path $windeployqt)) { throw "windeployqt not found: $windeployqt" }
    $exeName = Split-Path $ExePath -Leaf
    # The option is --qmldir (singular); --qmldirs fails with
    # "Unknown option 'qmldirs'" (windeployqt --help, Qt 6.10.3).
    # 选项是 --qmldir（单数）；--qmldirs 会报 "Unknown option 'qmldirs'"
    # （windeployqt --help，Qt 6.10.3）。
    & $windeployqt --release --no-translations --qmldir (Split-Path $QmlSrcDir -Parent) (Join-Path $AppDir $exeName)
    if ($LASTEXITCODE -ne 0) { throw "windeployqt failed with exit code $LASTEXITCODE" }
}
Write-Host "WIN_STAGE_OK app_dir=$AppDir"