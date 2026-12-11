#ifndef MyAppVersion
#define MyAppVersion "1.0.0"
#endif
[Setup]
AppId=Novalab.DentalLab.Windows
AppName=Novalab
AppVersion={#MyAppVersion}
AppPublisher=Novalab
DefaultDirName={autopf}\Novalab
DefaultGroupName=Novalab
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UsePreviousPrivileges=yes
ChangesAssociations=yes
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
Source: "novaviewer.ico"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\Novalab"; Filename: "{app}\novalab.exe"
Name: "{autoprograms}\NovaViewer"; Filename: "{app}\novalab.exe"; Parameters: "--viewer"; IconFilename: "{app}\novaviewer.ico"; AppUserModelID: "Novalab.NovaViewer"; Comment: "Visionneuse 3D dentaire"
Name: "{autodesktop}\Novalab"; Filename: "{app}\novalab.exe"; Tasks: desktopicon
[Registry]
; HKA follows installation scope: HKCU for current user, HKLM for all users.
; Never change extension defaults or UserChoice.
; The same executable opens a database-free local viewer with --viewer.
Root: HKA; Subkey: "Software\Classes\Applications\novalab.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "NovaViewer"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\novalab.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\Applications\novalab.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
Root: HKA; Subkey: "Software\Novalab\NovaViewer\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "NovaViewer"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Novalab\NovaViewer\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Visionneuse 3D légère pour les fichiers STL, PLY et OBJ."
Root: HKA; Subkey: "Software\Novalab\NovaViewer\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "NovaViewer"; ValueData: "Software\Novalab\NovaViewer\Capabilities"; Flags: uninsdeletevalue
; STL — optional Open with candidate and classic context-menu verb.
Root: HKA; Subkey: "Software\Classes\.stl\OpenWithProgids"; ValueType: string; ValueName: "Novalab.NovaViewer.STL"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.STL"; ValueType: string; ValueName: ""; ValueData: "Modèle 3D STL (NovaViewer)"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.STL\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.STL\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\novalab.exe\SupportedTypes"; ValueType: string; ValueName: ".stl"; ValueData: ""
Root: HKA; Subkey: "Software\Novalab\NovaViewer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".stl"; ValueData: "Novalab.NovaViewer.STL"
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.stl\shell\Novalab.NovaViewer"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Ouvrir avec NovaViewer"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.stl\shell\Novalab.NovaViewer"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.stl\shell\Novalab.NovaViewer\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
; PLY — optional Open with candidate and classic context-menu verb.
Root: HKA; Subkey: "Software\Classes\.ply\OpenWithProgids"; ValueType: string; ValueName: "Novalab.NovaViewer.PLY"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.PLY"; ValueType: string; ValueName: ""; ValueData: "Modèle 3D PLY (NovaViewer)"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.PLY\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.PLY\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\novalab.exe\SupportedTypes"; ValueType: string; ValueName: ".ply"; ValueData: ""
Root: HKA; Subkey: "Software\Novalab\NovaViewer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ply"; ValueData: "Novalab.NovaViewer.PLY"
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.ply\shell\Novalab.NovaViewer"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Ouvrir avec NovaViewer"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.ply\shell\Novalab.NovaViewer"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.ply\shell\Novalab.NovaViewer\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
; OBJ — optional Open with candidate and classic context-menu verb.
Root: HKA; Subkey: "Software\Classes\.obj\OpenWithProgids"; ValueType: string; ValueName: "Novalab.NovaViewer.OBJ"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.OBJ"; ValueType: string; ValueName: ""; ValueData: "Modèle 3D OBJ (NovaViewer)"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.OBJ\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\Novalab.NovaViewer.OBJ\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\novalab.exe\SupportedTypes"; ValueType: string; ValueName: ".obj"; ValueData: ""
Root: HKA; Subkey: "Software\Novalab\NovaViewer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".obj"; ValueData: "Novalab.NovaViewer.OBJ"
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.obj\shell\Novalab.NovaViewer"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Ouvrir avec NovaViewer"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.obj\shell\Novalab.NovaViewer"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\novaviewer.ico"",0"
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.obj\shell\Novalab.NovaViewer\command"; ValueType: string; ValueName: ""; ValueData: """{app}\novalab.exe"" --viewer ""%1"""
[Run]
Filename: "{app}\novalab.exe"; Description: "Lancer Novalab"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\novalab.exe"; Flags: nowait skipifnotsilent runasoriginaluser; Check: RestartAfterUpdate

[Code]
function RestartAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:NOVALABUPDATE|0}') = '1');
end;
