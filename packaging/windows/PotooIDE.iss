#include "potoo-metadata.iss"

#ifndef AppVersion
#define AppVersion "0.5.0"
#endif
#ifndef AppArchitecture
#define AppArchitecture "x64"
#endif
#ifndef AppAllowedArchitecture
#define AppAllowedArchitecture "x64compatible"
#endif
#ifndef AppInstallArchitecture
#define AppInstallArchitecture "x64compatible"
#endif

[Setup]
#ifdef AppSignTool
SignTool={#AppSignTool}
SignedUninstaller=yes
#endif
AppId={{F4F132D2-9B37-4C03-95D5-362E83531990}}
AppName={#PotooName}
AppComments={#PotooSummary}
AppVersion={#AppVersion}
AppPublisher=Diego Pereira
AppPublisherURL={#PotooHomepage}
AppSupportURL={#PotooIssues}
AppUpdatesURL={#PotooRepository}/releases
DefaultDirName={autopf}\Potoo IDE
DefaultGroupName=Potoo IDE
DisableProgramGroupPage=yes
ArchitecturesAllowed={#AppAllowedArchitecture}
ArchitecturesInstallIn64BitMode={#AppInstallArchitecture}
PrivilegesRequired=lowest
OutputDir=..\..\target\packages\windows
OutputBaseFilename=Potoo-IDE-{#AppVersion}-windows-{#AppArchitecture}-setup
SetupIconFile=..\..\data\icons\windows\io.github.diegopn.potooide.ico
UninstallDisplayIcon={app}\potoo-ide.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\..\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\..\target\packages\windows\stage\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Potoo IDE"; Filename: "{app}\bin\potoo-ide.exe"; WorkingDir: "{app}\bin"; IconFilename: "{app}\potoo-ide.ico"
Name: "{autodesktop}\Potoo IDE"; Filename: "{app}\bin\potoo-ide.exe"; WorkingDir: "{app}\bin"; IconFilename: "{app}\potoo-ide.ico"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Run]
Filename: "{app}\bin\potoo-ide.exe"; Description: "Launch Potoo IDE"; Flags: postinstall nowait skipifsilent
