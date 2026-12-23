# Legt Saite an einen festen Ort und ins Startmenü. Nur für diesen Benutzer, ohne Administratorrechte.
# Aufruf: powershell -ExecutionPolicy Bypass -File tools\install.ps1
$ErrorActionPreference = 'Stop'
$von = Join-Path $PSScriptRoot '..\target\release\saite.exe'
$ziel = Join-Path $env:LOCALAPPDATA 'Programs\Saite'
$exe = Join-Path $ziel 'saite.exe'
if (Get-Process saite -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) { throw 'Saite läuft noch. Bitte zuerst schließen.' }
New-Item -ItemType Directory -Force $ziel | Out-Null
Copy-Item $von $exe -Force
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Saite.lnk'
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$s.TargetPath = $exe; $s.WorkingDirectory = $ziel; $s.IconLocation = "$exe,0"; $s.Description = 'Saite'; $s.Save()
"Installiert: $exe"
"Startmenü:  $lnk"
