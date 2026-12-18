; Inno Setup script template - copy and edit the defines only.
; Inno Setup 脚本模板——拷走后只需修改下方 define。
;
; Every value below honours an existing ISPP definition, so CI can override
; them with /DNAME=value without editing this file (an unconditional
; `#define` would silently win over the /D flag).
; 下面每个值都尊重已有的 ISPP 定义，因此 CI 可以用 /D 名字=值 覆盖而不必改本
; 文件（无条件的 `#define` 会悄悄压过 /D 标志）。
#ifndef AppName
#define AppName "MyApp"
#endif
#ifndef AppVersion
#define AppVersion "1.0.0"
#endif
#ifndef AppExe
#define AppExe "MyApp.exe"
#endif
#ifndef StageDir
#define StageDir "..\stage"
#endif
; Installer output directory; relative paths resolve against this script's
; folder, so a caller overriding StageDir with an absolute path should set
; this one too (the packaging workflow does).
; 安装包输出目录；相对路径以本脚本所在目录为基准，因此用绝对路径覆盖
; StageDir 的调用方也要设置本项（打包 workflow 就是这么做的）。
#ifndef OutputDir
#define OutputDir "."
#endif

[Setup]
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
OutputDir={#OutputDir}
OutputBaseFilename={#AppName}-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
; Unsigned on purpose: downstream signs the installer themselves.
; 有意不签名：下游自行对安装包签名。

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: recursesubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent