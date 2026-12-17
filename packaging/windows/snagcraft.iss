; SnagCraft — Inno Setup installer script
; Build (from repo root, after `cargo build --release`):
;   ISCC.exe /DMyAppVersion=0.1.5 packaging\windows\snagcraft.iss

#ifndef MyAppVersion
  #define MyAppVersion "0.1.5"
#endif

[Setup]
AppId={{77F61172-2F8A-43F5-A18D-6D2EB632A4FF}
AppName=SnagCraft
AppVersion={#MyAppVersion}
AppPublisher=SnagCraft
DefaultDirName={localappdata}\Programs\SnagCraft
DefaultGroupName=SnagCraft
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=snagcraft-setup-{#MyAppVersion}
SetupIconFile=snagcraft.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\snagcraft.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "..\..\app\target\release\snagcraft.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\SnagCraft"; Filename: "{app}\snagcraft.exe"
Name: "{autodesktop}\SnagCraft"; Filename: "{app}\snagcraft.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\snagcraft.exe"; Description: "Launch SnagCraft"; Flags: nowait postinstall skipifsilent
