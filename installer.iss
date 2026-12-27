[Setup]
Compression=lzma2/ultra64
SolidCompression=yes
AppName=STLT Launcher
AppVersion=0.1.0
AppPublisher=tensu
DefaultDirName={autopf}\STLT Launcher
PrivilegesRequired=lowest
SetupIconFile=assets\icon.ico
OutputDir=dist
OutputBaseFilename=STLT-Launcher-Setup
[Files]
Source: "target\release\stlt-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\STLT Launcher"; Filename: "{app}\stlt-launcher.exe"
Name: "{autodesktop}\STLT Launcher"; Filename: "{app}\stlt-launcher.exe"
[Run]
Filename: "{app}\stlt-launcher.exe"; Flags: nowait; Check: WizardSilent
