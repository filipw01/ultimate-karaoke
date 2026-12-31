[Setup]
AppId=app.ultimate-karaoke.desktop
AppName=Ultimate Karaoke
AppVersion={#Release}
DefaultDirName={localappdata}\Programs\Ultimate Karaoke
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=Ultimate-Karaoke-x64-Setup
SetupIconFile=..\..\apps\desktop\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\ultimate-karaoke.exe
Compression=lzma2/fast
SolidCompression=yes
DisableProgramGroupPage=yes
WizardStyle=modern
[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{autoprograms}\Ultimate Karaoke"; Filename: "{app}\ultimate-karaoke.exe"
[Run]
Filename: "{app}\ultimate-karaoke.exe"; Description: "Launch Ultimate Karaoke"; Flags: postinstall nowait skipifsilent
Filename: "{app}\ultimate-karaoke.exe"; Flags: nowait; Check: RestartRequested
[Code]
function RestartRequested: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:UKRESTART|0}') = '1');
end;
