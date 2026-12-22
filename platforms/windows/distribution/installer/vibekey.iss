#ifndef AppVersion
  #error AppVersion must be provided by the release script
#endif
#ifndef StageDir
  #error StageDir must be provided by the release script
#endif
#ifndef OutputDir
  #error OutputDir must be provided by the release script
#endif
#ifndef RepoRoot
  #error RepoRoot must be provided by the release script
#endif

#define AppExeName "vibekey-windows.exe"

#ifndef Arch
  #define Arch "x64"
#endif

#if Arch == "arm64"
  #define MyArchitecturesAllowed "arm64"
  #define MyArchitecturesInstallIn64BitMode "arm64"
#else
  #define MyArchitecturesAllowed "x64compatible and not arm64"
  #define MyArchitecturesInstallIn64BitMode "x64compatible"
#endif

[Setup]
AppId={{1D849560-2FB8-4E95-9B7C-36AD235013B3}
AppName=VibeKey
AppVersion={#AppVersion}
AppVerName=VibeKey {#AppVersion}
AppPublisher=Thanh Pham
AppPublisherURL=https://2techy.dev
AppUpdatesURL=https://github.com/2techy/vibe-key/releases
DefaultDirName={localappdata}\Programs\VibeKey
DefaultGroupName=VibeKey
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#MyArchitecturesAllowed}
ArchitecturesInstallIn64BitMode={#MyArchitecturesInstallIn64BitMode}
MinVersion=10.0.17763
OutputDir={#OutputDir}
OutputBaseFilename=VibeKey-{#AppVersion}-windows-{#Arch}-Setup
SetupIconFile={#RepoRoot}\assets\icons\app.ico
UninstallDisplayIcon={app}\{#AppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
AppMutex=Local\VibeKeyTypingRuntime
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany=2Techy
VersionInfoDescription=VibeKey Setup
VersionInfoProductName=VibeKey
VersionInfoProductVersion={#AppVersion}

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\VibeKey"; Filename: "{app}\{#AppExeName}"
Name: "{group}\Gỡ cài đặt VibeKey"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{#AppExeName}"; Parameters: "--settings"; Description: "Mở VibeKey"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#AppExeName}"; Parameters: "--runtime --updated"; Flags: nowait runhidden; Check: RestartVibeKeyRequested

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\VibeKey\updates"

[Code]
function RestartVibeKeyRequested: Boolean;
var
  Index: Integer;
begin
  Result := False;
  for Index := 1 to ParamCount do
  begin
    if CompareText(ParamStr(Index), '/RESTARTVIBEKEY') = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  RunCommand: String;
  Expected: String;
  UnquotedExpected: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    Expected := '"' + ExpandConstant('{app}\{#AppExeName}') + '"';
    UnquotedExpected := ExpandConstant('{app}\{#AppExeName}');
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'VibeKey', RunCommand) then
    begin
      if (CompareText(Trim(RunCommand), Expected) = 0) or (CompareText(Trim(RunCommand), UnquotedExpected) = 0) then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'VibeKey');
    end;
  end;
end;
