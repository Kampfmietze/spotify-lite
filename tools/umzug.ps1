# Entfernt, was die App unter ihrem alten Namen „Saite“ hinterlassen hat: Programmordner und Startmenü-Eintrag.
# Einstellungen, Anmeldung und Zwischenspeicher zieht die App selbst um (app\src\umzug.rs).
# Den alten Eintrag in der Taskleiste löst: python tools\anheften.py --loesen Saite
$ErrorActionPreference = 'Stop'
$neu = Join-Path $env:LOCALAPPDATA 'Programs\Spotify Lite\spotify-lite.exe'
if (-not (Test-Path $neu)) { throw 'Erst tools\install.ps1 ausführen.' }
$alt = Join-Path $env:LOCALAPPDATA 'Programs\Saite'
if (Get-Process saite -ErrorAction SilentlyContinue) { throw 'Saite läuft noch. Bitte zuerst schließen.' }
if (Test-Path "$alt\saite.exe") { Remove-Item $alt -Recurse -Force }
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Saite.lnk'
if (Test-Path $lnk) { Remove-Item $lnk }
'Aufgeräumt.'
