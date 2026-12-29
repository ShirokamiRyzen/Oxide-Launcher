#ifndef MyAppVersion
  #define MyAppVersion "0.3.0"
#endif

[Setup]
AppId={{8E7B4F2C-1A93-4D6E-9B12-4F5A6E8C1234}
AppName=Oxide Launcher
AppVersion={#MyAppVersion}
AppPublisher=ShirokamiRyzen
AppPublisherURL=https://github.com/ShirokamiRyzen/Oxide-Launcher
AppSupportURL=https://github.com/ShirokamiRyzen/Oxide-Launcher/issues
DefaultDirName={autopf}\Oxide Launcher
DefaultGroupName=Oxide Launcher
UsePreviousAppDir=yes
CloseApplications=yes
AllowNoIcons=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=Oxide-Installer-x64
SetupIconFile=..\assets\icons\oxide.ico
UninstallDisplayIcon={app}\oxide.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\oxide-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icons\oxide.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Oxide Launcher"; Filename: "{app}\oxide-launcher.exe"; IconFilename: "{app}\oxide.ico"; Check: not IsUpgrade
Name: "{group}\Uninstall Oxide Launcher"; Filename: "{uninstallexe}"; Check: not IsUpgrade
Name: "{autodesktop}\Oxide Launcher"; Filename: "{app}\oxide-launcher.exe"; IconFilename: "{app}\oxide.ico"; Tasks: desktopicon; Check: not IsUpgrade

[Run]
Filename: "{app}\oxide-launcher.exe"; Description: "{cm:LaunchProgram,Oxide Launcher}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\oxide-paths.json"
Type: dirifempty; Name: "{app}"

[Code]
var
  DataDirPage: TInputDirWizardPage;
  CachedIsUpgrade: Integer;

function IsUpgrade(): Boolean;
var
  UninstallKey: string;
begin
  if CachedIsUpgrade = -1 then
  begin
    UninstallKey := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{8E7B4F2C-1A93-4D6E-9B12-4F5A6E8C1234}_is1';
    if RegKeyExists(HKCU, UninstallKey) or RegKeyExists(HKLM, UninstallKey) then
      CachedIsUpgrade := 1
    else
      CachedIsUpgrade := 0;
  end;
  Result := (CachedIsUpgrade = 1);
end;

procedure InitializeWizard;
begin
  CachedIsUpgrade := -1;

  DataDirPage := CreateInputDirPage(
    wpSelectDir,
    'Select Game Data Location',
    'Where should Oxide Launcher store Minecraft instances, assets, mods, and Java runtimes?',
    'Select the folder where Oxide Launcher will store its data, then click Next.',
    False,
    'Oxide-Data'
  );
  DataDirPage.Add('');
  DataDirPage.Values[0] := ExpandConstant('{localappdata}\Oxide-Data');

  if IsUpgrade() then
  begin
    WizardForm.WelcomeLabel1.Caption := 'Update Oxide Launcher to v{#MyAppVersion}';
    WizardForm.WelcomeLabel2.Caption :=
      'An existing Oxide Launcher installation was detected on your computer.' + #13#10#13#10 +
      'Setup will update Oxide Launcher in place and keep all of your instances, accounts, and settings.';
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;
  if IsUpgrade() then
  begin
    if (PageID = wpLicense) or
       (PageID = wpSelectDir) or
       (PageID = DataDirPage.ID) or
       (PageID = wpSelectProgramGroup) or
       (PageID = wpSelectTasks) then
      Result := True;
  end;
end;

function JsonEscape(const S: string): string;
var
  I: Integer;
  C: Char;
begin
  Result := '';
  for I := 1 to Length(S) do
  begin
    C := S[I];
    if C = '\' then
      Result := Result + '\\'
    else if C = '"' then
      Result := Result + '\"'
    else
      Result := Result + C;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  DataDir: string;
  JsonPath: string;
  JsonContent: string;
begin
  if CurStep = ssPostInstall then
  begin
    JsonPath := ExpandConstant('{app}\oxide-paths.json');
    if (not IsUpgrade()) or (not FileExists(JsonPath)) then
    begin
      DataDir := RemoveBackslashUnlessRoot(Trim(DataDirPage.Values[0]));
      if DataDir <> '' then
      begin
        ForceDirectories(DataDir);
        JsonContent := '{' + #13#10 +
          '  "data_dir": "' + JsonEscape(DataDir) + '"' + #13#10 +
          '}' + #13#10;
        SaveStringToFile(JsonPath, JsonContent, False);
      end;
    end;
  end;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
  MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: string): string;
begin
  Result := '';
  if MemoDirInfo <> '' then
    Result := Result + MemoDirInfo + NewLine + NewLine;
  if IsUpgrade() then
    Result := Result + 'Mode:' + NewLine + Space + 'Update existing installation (keeping game data)' + NewLine + NewLine
  else
    Result := Result + 'Game Data Location:' + NewLine + Space + DataDirPage.Values[0] + NewLine + NewLine;
  if MemoGroupInfo <> '' then
    Result := Result + MemoGroupInfo + NewLine + NewLine;
  if MemoTasksInfo <> '' then
    Result := Result + MemoTasksInfo;
end;
