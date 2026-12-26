[Setup]
AppName=STLT Launcher
AppVersion=0.1.0
AppPublisher=tensu
DefaultDirName={autopf}\STLT Launcher
PrivilegesRequired=lowest
Compression=lzma2/ultra64
SolidCompression=yes
SetupIconFile=assets\icon.ico
OutputDir=dist
OutputBaseFilename=STLT-Launcher-Setup
Compression=lzma2/ultra64
SolidCompression=yes
[Files]
Source: "target\release\stlt-launcher.exe"; DestDir: "{app}"
[Icons]
Name: "{autoprograms}\STLT Launcher"; Filename: "{app}\stlt-launcher.exe"
Name: "{autodesktop}\STLT Launcher"; Filename: "{app}\stlt-launcher.exe"
