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
Name: es; MessagesFile: "compiler:Languages\Spanish.isl"
Name: fr; MessagesFile: "compiler:Languages\French.isl"
Name: it; MessagesFile: "compiler:Languages\Italian.isl"
Name: pt; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: nl; MessagesFile: "compiler:Languages\Dutch.isl"
Name: pl; MessagesFile: "compiler:Languages\Polish.isl"
Name: tr; MessagesFile: "compiler:Languages\Turkish.isl"
Name: ru; MessagesFile: "compiler:Languages\Russian.isl"
Name: ja; MessagesFile: "compiler:Languages\Japanese.isl"
Name: ko; MessagesFile: "compiler:Languages\Korean.isl"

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
es.Desktop=Icono en el escritorio
es.Autostart=Iniciar con Windows
es.Pin=Anclar a la barra de tareas (Windows pregunta una vez en el primer inicio)
es.NoAccess=Spotify Lite no puede escribir en esta carpeta. Elige otra.
es.StillOpen=Spotify Lite sigue abierto. La nueva versión se usará en el próximo inicio.
es.CloseFirst=Cierra primero Spotify Lite.
fr.Desktop=Icône sur le bureau
fr.Autostart=Démarrer avec Windows
fr.Pin=Épingler à la barre des tâches (Windows demande une fois au premier démarrage)
fr.NoAccess=Spotify Lite ne peut pas écrire dans ce dossier. Choisissez-en un autre.
fr.StillOpen=Spotify Lite est encore ouvert. La nouvelle version sera utilisée au prochain démarrage.
fr.CloseFirst=Fermez d'abord Spotify Lite.
it.Desktop=Icona sul desktop
it.Autostart=Avvia con Windows
it.Pin=Aggiungi alla barra delle applicazioni (Windows chiede una volta al primo avvio)
it.NoAccess=Spotify Lite non può scrivere in questa cartella. Scegline un'altra.
it.StillOpen=Spotify Lite è ancora aperto. La nuova versione sarà attiva dal prossimo avvio.
it.CloseFirst=Chiudi prima Spotify Lite.
pt.Desktop=Ícone na área de trabalho
pt.Autostart=Iniciar com o Windows
pt.Pin=Fixar na barra de tarefas (o Windows pergunta uma vez no primeiro início)
pt.NoAccess=O Spotify Lite não pode gravar nesta pasta. Escolha outra.
pt.StillOpen=O Spotify Lite ainda está aberto. A nova versão vale a partir do próximo início.
pt.CloseFirst=Feche primeiro o Spotify Lite.
nl.Desktop=Pictogram op het bureaublad
nl.Autostart=Met Windows starten
nl.Pin=Aan taakbalk vastmaken (Windows vraagt dit één keer bij de eerste start)
nl.NoAccess=Spotify Lite kan niet in deze map schrijven. Kies een andere.
nl.StillOpen=Spotify Lite is nog open. De nieuwe versie wordt bij de volgende start gebruikt.
nl.CloseFirst=Sluit eerst Spotify Lite.
pl.Desktop=Ikona na pulpicie
pl.Autostart=Uruchamiaj z Windows
pl.Pin=Przypnij do paska zadań (Windows zapyta raz przy pierwszym uruchomieniu)
pl.NoAccess=Spotify Lite nie może zapisywać w tym folderze. Wybierz inny.
pl.StillOpen=Spotify Lite jest nadal otwarty. Nowa wersja zadziała od następnego uruchomienia.
pl.CloseFirst=Najpierw zamknij Spotify Lite.
tr.Desktop=Masaüstü simgesi
tr.Autostart=Windows ile başlat
tr.Pin=Görev çubuğuna sabitle (Windows ilk açılışta bir kez sorar)
tr.NoAccess=Spotify Lite bu klasöre yazamıyor. Lütfen başka bir klasör seç.
tr.StillOpen=Spotify Lite hâlâ açık. Yeni sürüm bir sonraki açılışta kullanılacak.
tr.CloseFirst=Önce Spotify Lite'ı kapat.
ru.Desktop=Значок на рабочем столе
ru.Autostart=Запускать вместе с Windows
ru.Pin=Закрепить на панели задач (Windows спросит один раз при первом запуске)
ru.NoAccess=Spotify Lite не может записывать в эту папку. Выберите другую.
ru.StillOpen=Spotify Lite ещё открыт. Новая версия заработает при следующем запуске.
ru.CloseFirst=Сначала закройте Spotify Lite.
ja.Desktop=デスクトップアイコン
ja.Autostart=Windowsと同時に起動
ja.Pin=タスクバーにピン留め（初回起動時にWindowsが一度確認します）
ja.NoAccess=Spotify Liteはこのフォルダーに書き込めません。別のフォルダーを選んでください。
ja.StillOpen=Spotify Liteはまだ開いています。新しいバージョンは次回起動時から使われます。
ja.CloseFirst=先にSpotify Liteを閉じてください。
ko.Desktop=바탕 화면 아이콘
ko.Autostart=Windows 시작 시 실행
ko.Pin=작업 표시줄에 고정(첫 실행 시 Windows가 한 번 묻습니다)
ko.NoAccess=Spotify Lite가 이 폴더에 쓸 수 없습니다. 다른 폴더를 선택하세요.
ko.StillOpen=Spotify Lite가 아직 열려 있습니다. 새 버전은 다음 실행부터 적용됩니다.
ko.CloseFirst=먼저 Spotify Lite를 닫으세요.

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
