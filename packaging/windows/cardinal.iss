; Cardinal's Windows installer (Inno Setup 6).
;
; A per-user install: no administrator rights, into %LOCALAPPDATA%\Programs\Cardinal, so the in-app updater can
; replace cardinal.exe in place. It adds a Start menu shortcut, an uninstaller and the file types listed in
; packaging/windows/associations.toml (translated by scripts/windows-associations.py into Associations).
;
; Built by scripts/package-windows-installer.sh, which passes:
;   /DVersion=0.1.42  /DArch=x64|x86|arm64  /DExe=<path to cardinal.exe>  /DAssociations=<generated .iss>
;   /DOutputDir=<folder>  and, when signing is set up, /DSign plus /Ssigntool=<command>.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef Exe
  #error Pass /DExe=<path to cardinal.exe>
#endif
#ifndef Associations
  #error Pass /DAssociations=<generated associations .iss>
#endif
#ifndef OutputDir
  #define OutputDir "dist"
#endif

[Setup]
; A fixed id: a newer installer upgrades the same entry under Apps instead of adding a second Cardinal.
AppId={{6C1E2F4A-9B3D-4E8A-A7C5-3D2B1F0E9C84}
AppName=Cardinal
AppVersion={#Version}
AppVerName=Cardinal {#Version}
AppPublisher=Cardinal
AppPublisherURL=https://github.com/AfranioCaires/cardinal
DefaultDirName={autopf}\Cardinal
DefaultGroupName=Cardinal
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\cardinal.exe
UninstallDisplayName=Cardinal
OutputDir={#OutputDir}
OutputBaseFilename=cardinal-{#Version}-windows-{#Arch}-setup
SetupIconFile=..\..\crates\cardinal\assets\logo\cardinal.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
; Cardinal may be running when an update installer starts; Restart Manager closes it and reopens it afterwards.
CloseApplications=yes
RestartApplications=yes
#if Arch == "x64"
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#elif Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#endif
#ifdef Sign
SignTool=signtool
SignedUninstaller=yes
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\crates\cardinal\assets\logo\cardinal.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Cardinal"; Filename: "{app}\cardinal.exe"
Name: "{autodesktop}\Cardinal"; Filename: "{app}\cardinal.exe"; Tasks: desktopicon

[Registry]
#include Associations

[Run]
Filename: "{app}\cardinal.exe"; Description: "{cm:LaunchProgram,Cardinal}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; What the updater leaves beside the executable: the build it moved aside.
Type: files; Name: "{app}\cardinal.exe.old"
