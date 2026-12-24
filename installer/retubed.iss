; Inno Setup 6 installer script for RETUBED (native Rust GUI + recompiler).
; Defaults can be overridden from build_setup.py via /D flags.

#ifndef MyAppVersion
  #define MyAppVersion "0.2.23"
#endif
#ifndef StageDir
  #define StageDir "..\target\installer\stage"
#endif
#ifndef OutDir
  #define OutDir "..\target\installer"
#endif
#ifndef IconFile
  #define IconFile "retubed.ico"
#endif
#ifndef StandaloneOverlay
  #define StandaloneOverlay "1"
#endif

[Setup]
AppId={{9E5A8B74-4D2F-4F2C-A9F1-6C7E81B5E201}}
AppName=RETUBED
AppVersion={#MyAppVersion}
AppPublisher=RETUBED
AppPublisherURL=https://github.com/cryptofyre/RETUBED-rs
DefaultDirName={sd}\Games\RETUBED
DefaultGroupName=RETUBED
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/fast
SolidCompression=yes
LZMANumBlockThreads=4
WizardStyle=modern
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\RETUBED.exe
UninstallDisplayName=RETUBED {#MyAppVersion}
OutputDir={#OutDir}
OutputBaseFilename=RETUBED-Setup-v{#MyAppVersion}-Windows-x64
CloseApplications=force
RestartApplications=no
DisableProgramGroupPage=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "startmenu"; Description: "Create a &Start Menu shortcut"; GroupDescription: "Additional shortcuts:"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Excludes: "app\release.json"; Flags: ignoreversion recursesubdirs createallsubdirs
#if StandaloneOverlay == "1"
Source: "{#StageDir}\app\release.json"; DestDir: "{app}\app"; Flags: ignoreversion onlyifdoesntexist
#else
Source: "{#StageDir}\app\release.json"; DestDir: "{app}\app"; Flags: ignoreversion
#endif

[Icons]
Name: "{autoprograms}\RETUBED\RETUBED"; Filename: "{app}\RETUBED.exe"; Tasks: startmenu
Name: "{autoprograms}\RETUBED\Uninstall RETUBED"; Filename: "{uninstallexe}"; Tasks: startmenu
Name: "{autodesktop}\RETUBED"; Filename: "{app}\RETUBED.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\app\retubed-recomp.exe"; Parameters: "refresh-release --install ""{app}\app"""; StatusMsg: "Updating release manifest..."; Flags: runhidden waituntilterminated
Filename: "{app}\RETUBED.exe"; Description: "Launch RETUBED"; Flags: nowait postinstall skipifsilent

[Code]
procedure InitializeWizard();
begin
  if Pos('\appdata\', LowerCase(WizardForm.DirEdit.Text)) > 0 then
    WizardForm.DirEdit.Text := ExpandConstant('{sd}\Games\RETUBED');
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  LowerDir: String;
begin
  Result := True;
  if CurPageID = wpSelectDir then
  begin
    LowerDir := LowerCase(WizardDirValue);
    if Pos('\appdata\', LowerDir) > 0 then
    begin
      MsgBox(
        'RETUBED cannot build inside AppData because the build tool refuses to write under AppData folders.' + #13#10 + #13#10 +
        'Please choose a short folder outside AppData, such as ' + ExpandConstant('{sd}\Games\RETUBED') + '.',
        mbError, MB_OK);
      Result := False;
      Exit;
    end;
    if Length(WizardDirValue) > 55 then
    begin
      if MsgBox(
        'The selected install folder path is ' + IntToStr(Length(WizardDirValue)) +
        ' characters long. Building the game creates deeply nested paths, so a short path ' +
        'such as ' + ExpandConstant('{sd}\Games\RETUBED') + ' is recommended to avoid Windows path-length errors.' + #13#10 + #13#10 +
        'Continue with this folder anyway?',
        mbConfirmation, MB_YESNO) <> IDYES then
      begin
        Result := False;
        Exit;
      end;
    end;
#if StandaloneOverlay == "1"
    if (not DirExists(AddBackslash(WizardDirValue) + 'app\player')) or
       (not DirExists(AddBackslash(WizardDirValue) + 'app\tools')) then
    begin
      if MsgBox(
        'This installer is the Native Rust Upgrade/Overlay and does not include the Unity player, .NET runtime, tools, or audio libraries (app\player, app\tools, app\dotnet, app\vendor).' + #13#10 + #13#10 +
        'Please select your existing official RETUBED release folder (the one that already has app\player and app\tools) to upgrade it in place.' + #13#10 + #13#10 +
        'Install as a standalone overlay into this folder anyway?',
        mbConfirmation, MB_YESNO) <> IDYES then
      begin
        Result := False;
        Exit;
      end;
    end;
#endif
  end;
end;
