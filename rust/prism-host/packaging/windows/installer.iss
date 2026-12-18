; coding: utf-8
; SPDX-License-Identifier: MIT
; This file is part of PrismQML, licensed under MIT.
; 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

; installer.iss - Inno Setup template for a prismqml Rust host app.
; Compile from build_win.ps1; all values arrive via /D defines so downstream
; edits happen in one place (the script), not here.
; installer.iss —— prismqml Rust 宿主应用的 Inno Setup 模板。由 build_win.ps1
; 编译；所有值经 /D 宏传入，下游只改脚本一处，不改本文件。

#define MyAppName "PrismApp"
#ifndef MyAppComponent
#define MyAppComponent MyAppName
#endif
#ifndef MyAppVersion
#define MyAppVersion "0.1.0"
#endif
#ifndef MyAppSourceDir
#define MyAppSourceDir "..\..\..\.artifacts\rust\package\PrismApp\app"
#endif
#ifndef MyAppOutputDir
#define MyAppOutputDir "..\..\..\.artifacts\rust\package\PrismApp"
#endif
#ifndef MyAppExeName
#define MyAppExeName "my-app.exe"
#endif

[Setup]
; Downstream: set AppId to a fresh GUID once and never change it again
; (it identifies upgrades). Unsigned by default - see README.md.
; 下游：AppId 换成自己的 GUID 且之后不再改（它标识升级）。默认不签名——见
; README.md。
AppId={{8F4E2C1A-5B6D-4E7F-9A3C-0D1E2F3A4B5C}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
DefaultDirName={autopf}\{#MyAppComponent}
DefaultGroupName={#MyAppComponent}
OutputDir={#MyAppOutputDir}
OutputBaseFilename={#MyAppName}-setup-{#MyAppVersion}
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
; The staged app directory already contains the executable, windeployqt's
; output, the PrismQML module, pages and gallery.rcc.
; 暂存目录里已有所需一切：可执行文件、windeployqt 产物、PrismQML 模块、
; 页面与 gallery.rcc。
Source: "{#MyAppSourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; The exe derives its QML import path from <exe dir>/qml on its own; no
; launcher wrapper is needed (see build_win.ps1).
; exe 自行从 <exe 目录>/qml 推算 QML import 路径；无需启动器包装（见
; build_win.ps1）。
Name: "{group}\{#MyAppComponent}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppComponent}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppComponent}}"; Flags: nowait postinstall skipifsilent

[Code]
<|fim_middle|>
