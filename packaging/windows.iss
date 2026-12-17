[Setup]
SignTool=bitraster
SignedUninstaller=yes
AppId=io.github.xueweiwujxw.BitRaster
AppName=BitRaster
AppVersion={#Version}
AppPublisher=BitRaster contributors
AppPublisherURL=https://github.com/xueweiwujxw/BitRaster
AppSupportURL=https://github.com/xueweiwujxw/BitRaster/issues
VersionInfoVersion={#Version}.0
WizardStyle=modern
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\BitRaster
DefaultGroupName=BitRaster
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\bitraster.exe
OutputDir=..\dist
OutputBaseFilename=BitRaster-{#Version}-windows-{#Arch}-setup
Compression=lzma2
SolidCompression=yes
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#AppBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\samples\*"; DestDir: "{app}\samples"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\OFL.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\BitRaster"; Filename: "{app}\bitraster.exe"
Name: "{userdesktop}\BitRaster"; Filename: "{app}\bitraster.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\bitraster.exe"; Description: "{cm:LaunchProgram,BitRaster}"; Flags: nowait postinstall skipifsilent
