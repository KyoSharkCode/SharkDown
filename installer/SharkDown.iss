; Instalador de SharkDown para Windows (Inno Setup 6).
;
; Lo compila la integración continua (.github/workflows/build.yml) a partir de la carpeta
; con el ejecutable, sus herramientas (herramientas\) y sus licencias (licenses\):
;   iscc /DAppVersion=0.1.0 /DSourceDir=<carpeta> /DOutputDir=<salida> SharkDown.iss
;
; Se instala para el usuario (sin permisos de administrador), como SharkTools, para que
; SharkTools pueda instalarlo y actualizarlo sin avisos de Windows.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\dist\SharkDown"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
; Identificador fijo: con él, una versión nueva sustituye a la anterior. SharkTools lo usa
; para saber si SharkDown está instalado (catalogo.json).
AppId={{DDFD5E49-6FA4-4328-8E45-12144ED9D38F}
AppName=SharkDown
AppVersion={#AppVersion}
AppVerName=SharkDown {#AppVersion}
AppPublisher=KyoSumiVT
AppCopyright=Copyright (C) 2026 KyoSumiVT
AppPublisherURL=https://kyosharkcode.github.io/SharkDown/
AppSupportURL=https://github.com/KyoSharkCode/SharkDown/issues
AppUpdatesURL=https://kyosharkcode.github.io/SharkDown/
DefaultDirName={autopf}\SharkDown
; Every Shark app goes into the "SharkApps" folder of the Start menu.
DefaultGroupName=SharkApps
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#OutputDir}
OutputBaseFilename=SharkDown-{#AppVersion}-Setup
SetupIconFile=..\assets\icons\sharkdown.ico
UninstallDisplayIcon={app}\SharkDown.exe
UninstallDisplayName=SharkDown
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Cierra SharkDown si está abierto (al actualizar) y no lo reabre por su cuenta: lo hace
; la entrada de [Run].
CloseApplications=force
RestartApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.Escritorio=Crear un acceso directo en el escritorio
en.Escritorio=Create a desktop shortcut
es.Accesos=Accesos directos:
en.Accesos=Shortcuts:
es.Abrir=Abrir SharkDown
en.Abrir=Open SharkDown

[Tasks]
Name: "escritorio"; Description: "{cm:Escritorio}"; GroupDescription: "{cm:Accesos}"; Flags: unchecked

[InstallDelete]
; Una versión nueva trae sus propias herramientas: fuera las de la anterior.
Type: filesandordirs; Name: "{app}\herramientas"
; Versions before 0.1.2 left a loose shortcut in the Start menu: it now lives in SharkApps.
Type: files; Name: "{autoprograms}\SharkDown.lnk"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\SharkDown"; Filename: "{app}\SharkDown.exe"; WorkingDir: "{app}"; AppUserModelID: "KyoSumiVT.SharkDown"
Name: "{autodesktop}\SharkDown"; Filename: "{app}\SharkDown.exe"; WorkingDir: "{app}"; AppUserModelID: "KyoSumiVT.SharkDown"; Tasks: escritorio

[UninstallDelete]
; El yt-dlp que SharkDown actualizó por su cuenta (en su carpeta de datos). Los ajustes se
; quedan, y lo descargado nunca se toca.
Type: filesandordirs; Name: "{userappdata}\KyoSumiVT\SharkDown\herramientas"

[Run]
; Sin skipifsilent: tras una actualización silenciosa también se vuelve a abrir.
Filename: "{app}\SharkDown.exe"; Description: "{cm:Abrir}"; Flags: nowait postinstall
