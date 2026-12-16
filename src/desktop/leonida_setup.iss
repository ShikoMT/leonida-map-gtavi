; leonida_setup.iss — Instalador oficial de Leonida Map - Mapa Interactivo (GTA VI)
; Compilar con: ISCC.exe leonida_setup.iss

#define MyAppName "Leonida Map - Mapa Interactivo"
#define MyAppShortName "Leonida Map"
#define MyAppVersion "1.6.0"
#define MyAppPublisher "ShikoMT"
#define MyAppURL "https://leonida-map-updater.leonida-cloud-updater.workers.dev/presentacion"
#define MyAppExeName "Leonida Map - Mapa Interactivo.exe"
#define ReleaseDir "..\release"
#define IconPath "..\src-tauri\icons\icon.ico"

[Setup]
AppId={{8E4C7A91-3D2B-4F62-9A15-6C0E4D2F8B1A}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppShortName}
DefaultGroupName={#MyAppShortName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#ReleaseDir}
OutputBaseFilename=Leonida Map - Instalador
SetupIconFile={#IconPath}
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el &Escritorio"; GroupDescription: "Accesos directos:"

[Files]
Source: "{#ReleaseDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\LEEME.txt"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#ReleaseDir}\data\*"; DestDir: "{app}\data"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppShortName}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Mapa interactivo 3D de GTA VI (Leonida)"
Name: "{autoprograms}\{#MyAppShortName}\Desinstalar {#MyAppShortName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppShortName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon; Comment: "Mapa interactivo 3D de GTA VI (Leonida)"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Abrir {#MyAppShortName} ahora"; Flags: nowait postinstall skipifsilent
