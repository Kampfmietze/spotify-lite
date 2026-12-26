# Baut die App und daraus target\setup\Spotify-Lite-Setup.exe. Läuft hier und auf GitHub gleich.
# Aufruf: powershell -ExecutionPolicy Bypass -File tools\setup.ps1
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
Set-Location (Join-Path $PSScriptRoot '..')
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Bauen fehlgeschlagen.' }

# Inno Setup als tragbare Fassung unter target, ohne es auf dem Rechner einzurichten
$inno = Join-Path $PWD 'target\inno'
if (-not (Test-Path "$inno\ISCC.exe")) {
    $laden = Join-Path $PWD 'target\innosetup.exe'
    Invoke-WebRequest 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_3/innosetup-6.7.3.exe' -OutFile $laden -UseBasicParsing
    if ((Get-FileHash $laden).Hash -ne '9c73c3bae7ed48d44112a0f48e66742c00090bdb5bef71d9d3c056c66e97b732') { throw 'Prüfsumme von Inno Setup stimmt nicht.' }
    Start-Process $laden -ArgumentList '/PORTABLE=1', '/CURRENTUSER', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NOICONS', "/DIR=`"$inno`"" -Wait
}
& "$inno\ISCC.exe" /Qp tools\setup.iss
if ($LASTEXITCODE) { throw 'Setup fehlgeschlagen.' }

# Danach sucht ein älteres Setup, ob es etwas Neueres gibt.
$exe = 'target\release\spotify-lite.exe'
Copy-Item $exe target\setup -Force
$version = (Get-Item $exe).VersionInfo.ProductVersion
"$version $((Get-FileHash $exe).Hash.ToLower())" | Set-Content target\setup\latest.txt -Encoding ascii
Get-ChildItem target\setup | Select-Object Name, Length
