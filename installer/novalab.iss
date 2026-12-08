#ifndef MyAppVersion
#define MyAppVersion "0.8.0-dev"
#endif
[Setup]
AppId=Novalab.DentalLab.Windows
AppName=Novalab
AppVersion={#MyAppVersion}
AppPublisher=Novalab
DefaultDirName={localappdata}\Programs\Novalab
DefaultGroupName=Novalab
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=Novalab-Setup-{#MyAppVersion}-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=novalab.ico
UninstallDisplayIcon={app}\novalab.exe
CloseApplications=yes
RestartApplications=no
UsePreviousTasks=yes
UsePreviousAppDir=yes
[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; Flags: unchecked
[Files]
Source: "..\target\release\novalab.exe"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\Novalab"; Filename: "{app}\novalab.exe"
Name: "{autodesktop}\Novalab"; Filename: "{app}\novalab.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\novalab.exe"; Description: "Lancer Novalab"; Flags: nowait postinstall skipifsilent
Filename: "{app}\novalab.exe"; Flags: nowait skipifnotsilent runasoriginaluser; Check: RestartAfterUpdate

[Code]
function RestartAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:NOVALABUPDATE|0}') = '1');
end;
