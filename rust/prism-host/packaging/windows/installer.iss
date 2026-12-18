; Inno Setup script template - copy and edit the defines only.
; Inno Setup 脚本模板——拷走后只需修改下方 define。
#define AppName "MyApp"
#define AppVersion "1.0.0"
#define AppExe "MyApp.exe"
#define StageDir "..\stage"

[Setup]
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
OutputDir=.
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