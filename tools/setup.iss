; Setup für Spotify Lite. Gebaut von tools\setup.ps1, nur für den angemeldeten Benutzer, ohne Administratorrechte.
; Liegt auf GitHub eine neuere Fassung, nimmt das Setup diese, sonst die mitgelieferte.
#define Exe "..\target\release\spotify-lite.exe"
#define Version GetStringFileInfo(Exe, PRODUCT_VERSION)
#define Repo "https://github.com/Kampfmietze/spotify-lite"

[Setup]
AppId={{6E0B7C52-3F0D-4C1B-9B7E-51D0A2C4E8F3}
AppName=Spotify Lite
AppVersion={#Version}
AppVerName=Spotify Lite {#Version}
AppPublisher=Kampfmietze
AppPublisherURL={#Repo}
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Spotify Lite
PrivilegesRequired=lowest
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableDirPage=no
DirExistsWarning=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
ShowLanguageDialog=no
; Eine offene App spielt weiter, siehe CurStepChanged.
CloseApplications=no
WizardStyle=modern dynamic windows11
SetupIconFile=..\assets\icon.ico
WizardSmallImageFile=..\assets\icon.png
WizardSmallImageFileDynamicDark=..\assets\icon.png
UninstallDisplayIcon={app}\spotify-lite.exe
UninstallDisplayName=Spotify Lite
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\target\setup
OutputBaseFilename=Spotify-Lite-Setup

[Languages]
Name: en; MessagesFile: "compiler:Default.isl"
Name: de; MessagesFile: "compiler:Languages\German.isl"

[Messages]
en.WizardSelectTasks=Options
de.WizardSelectTasks=Optionen
en.SelectTasksDesc=Everything can be changed later.
de.SelectTasksDesc=Alles lässt sich später ändern.
en.SelectTasksLabel2=What should [name] set up?
de.SelectTasksLabel2=Was soll [name] einrichten?

[CustomMessages]
en.Desktop=Desktop icon
de.Desktop=Symbol auf dem Desktop
en.Autostart=Start with Windows
de.Autostart=Mit Windows starten
en.Pin=Pin to taskbar (Windows asks once at the first start)
de.Pin=An Taskleiste anheften (Windows fragt beim ersten Start einmal nach)
en.NoAccess=Spotify Lite cannot write to this folder. Please choose another one.
de.NoAccess=In diesen Ordner darf Spotify Lite nicht schreiben. Bitte wähl einen anderen.
en.StillOpen=Spotify Lite is still open. The new version starts the next time you open it.
de.StillOpen=Spotify Lite ist noch offen. Die neue Fassung gilt ab dem nächsten Start.
en.CloseFirst=Please close Spotify Lite first.
de.CloseFirst=Bitte schließ zuerst Spotify Lite.

[Tasks]
Name: desktop; Description: "{cm:Desktop}"
Name: pin; Description: "{cm:Pin}"
Name: autostart; Description: "{cm:Autostart}"; Flags: unchecked

[InstallDelete]
Type: files; Name: "{app}\alt-*.tmp"
Type: files; Name: "{autodesktop}\Spotify Lite.lnk"; Tasks: not desktop
Type: files; Name: "{app}\anheften"; Tasks: not pin

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion; Check: not Newer
Source: "{tmp}\spotify-lite.exe"; DestDir: "{app}"; Flags: external ignoreversion; Check: Newer
Source: "..\THIRD_PARTY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Dieselbe Kennung wie APP_ID in app\src\win.rs, sonst kennt Windows weder Namen noch Symbol.
Name: "{autoprograms}\Spotify Lite"; Filename: "{app}\spotify-lite.exe"; WorkingDir: "{app}"; AppUserModelID: "SpotifyLite.Player"
Name: "{autodesktop}\Spotify Lite"; Filename: "{app}\spotify-lite.exe"; WorkingDir: "{app}"; AppUserModelID: "SpotifyLite.Player"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Spotify Lite"; ValueType: string; ValueData: """{app}\spotify-lite.exe"""; Flags: uninsdeletevalue; Tasks: autostart
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Spotify Lite"; ValueType: none; Flags: deletevalue; Tasks: not autostart

[Run]
Filename: "{app}\spotify-lite.exe"; Description: "{cm:LaunchProgram,Spotify Lite}"; Flags: postinstall nowait skipifsilent; Check: not IsOpen

[UninstallDelete]
Type: files; Name: "{app}\alt-*.tmp"
Type: files; Name: "{app}\anheften"

[Code]
var
  HasNewer: Boolean;

function Newer: Boolean;
begin
  Result := HasNewer;
end;

function IsOpen: Boolean;
begin
  Result := CheckForMutexes('Local\Spotify-Lite-eine-Instanz');
end;

function CanWrite(Dir: String): Boolean;
var
  Existed: Boolean;
  Probe: String;
begin
  Existed := DirExists(Dir);
  Probe := AddBackslash(Dir) + 'probe.tmp';
  Result := ForceDirectories(Dir) and SaveStringToFile(Probe, '', False);
  DeleteFile(Probe);
  if not Existed then
    RemoveDir(Dir);
end;

function NextButtonClick(Page: Integer): Boolean;
begin
  Result := (Page <> wpSelectDir) or CanWrite(WizardDirValue);
  if not Result then
    SuppressibleMsgBox(CustomMessage('NoAccess'), mbError, MB_OK, IDOK);
end;

{ latest.txt im Release: Version und SHA-256 der exe. Ohne Netz oder Zugriff bleibt es bei der mitgelieferten Fassung. }
procedure LookForNewer;
var
  Text: AnsiString;
  Line: String;
  Found, Own: Int64;
  Gap: Integer;
begin
  HasNewer := False;
  try
    DownloadTemporaryFile('{#Repo}/releases/latest/download/latest.txt', 'latest.txt', '', nil);
    if not LoadStringFromFile(ExpandConstant('{tmp}\latest.txt'), Text) then
      exit;
    Line := Trim(String(Text));
    Gap := Pos(' ', Line);
    if (Gap = 0) or not StrToVersion(Copy(Line, 1, Gap - 1), Found) or not StrToVersion('{#Version}', Own) then
      exit;
    if (ComparePackedVersion(Found, Own) > 0) and (Length(Line) - Gap = 64) then
    begin
      DownloadTemporaryFile('{#Repo}/releases/latest/download/spotify-lite.exe', 'spotify-lite.exe', Copy(Line, Gap + 1, 64), nil);
      HasNewer := True;
    end;
  except
    Log('GitHub: ' + GetExceptionMessage);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  LookForNewer;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Exe: String;
begin
  Exe := ExpandConstant('{app}\spotify-lite.exe');
  { Die exe eines laufenden Programms lässt sich umbenennen, nur nicht überschreiben. }
  if (Step = ssInstall) and IsOpen and FileExists(Exe) then
    RenameFile(Exe, ExpandConstant('{app}\alt-') + GetDateTimeString('yyyymmddhhnnss', #0, #0) + '.tmp');
  if (Step = ssPostInstall) and WizardIsTaskSelected('pin') then
    SaveStringToFile(ExpandConstant('{app}\anheften'), '', False);
end;

procedure CurPageChanged(Page: Integer);
begin
  if (Page = wpFinished) and IsOpen then
    WizardForm.FinishedLabel.Caption := CustomMessage('StillOpen');
  { Danach kommt keine weitere Seite. }
  if Page = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

function InitializeUninstall: Boolean;
begin
  Result := not IsOpen;
  if not Result then
    SuppressibleMsgBox(CustomMessage('CloseFirst'), mbInformation, MB_OK, IDOK);
end;
