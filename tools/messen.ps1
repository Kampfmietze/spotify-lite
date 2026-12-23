# Startet die App ohne Fokus auf einem Nebenbildschirm und misst privaten Arbeitssatz und CPU, auch von Soloist.
# Aufruf: tools\messen.ps1 -Exe target\release\spotify-lite.exe [-Arg '--ruhig'] [-Warten 15] [-Dauer 30] [-Uri spotify:album:…]
# Ohne -Uri: Leerlauf. Mit -Uri: danach dasselbe beim Abspielen, mit 1 % Lautstärke.
param([Parameter(Mandatory)][string]$Exe, [string]$Arg = '--szenario 1', [int]$Warten = 20, [int]$Dauer = 30, [string]$Uri = '', [string]$Daten = "$env:LOCALAPPDATA\Spotify Lite\soloist", [string]$Bild = '', [ValidateSet('links', 'rechts')][string]$Schirm = 'rechts')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Lite -Name Mess -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr h, System.IntPtr after, int x, int y, int w, int hh, uint f);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool PrintWindow(System.IntPtr h, System.IntPtr dc, uint f);
[DllImport("user32.dll")] static extern System.IntPtr WindowFromPoint(long p);
[DllImport("user32.dll")] static extern System.IntPtr GetAncestor(System.IntPtr h, uint f);
public static bool Frei(System.IntPtr h, int x, int y) { return GetAncestor(WindowFromPoint(((long)y << 32) | (uint)x), 2) == h; }
'@
[void][Lite.Mess]::SetProcessDPIAware()
$p = Start-Process $Exe -ArgumentList $Arg -PassThru
try {
    $bis = (Get-Date).AddSeconds(15)
    do { Start-Sleep -Milliseconds 200; $p.Refresh() } while ($p.MainWindowHandle -eq 0 -and (Get-Date) -lt $bis)
    $s = [Windows.Forms.Screen]::AllScreens | Sort-Object { $_.Bounds.X * $(if ($Schirm -eq 'links') { 1 } else { -1 }) } | Select-Object -First 1
    Start-Sleep 3; $p.Refresh() # vorher liefert Windows ein Hilfsfenster von winit
    # 0x10 = nicht aktivieren; HWND_TOPMOST, damit nichts das Fenster verdeckt und das Ergebnis verfälscht
    [void][Lite.Mess]::SetWindowPos($p.MainWindowHandle, [IntPtr](-1), $s.Bounds.X + 320, $s.Bounds.Y + 120, 1280, 800, 0x10)
    function Messen([string]$Was) {
        $alle = @($p) + @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)" | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue })
        $vor = @{}; foreach ($q in $alle) { $q.Refresh(); $vor[$q.Id] = $q.TotalProcessorTime.TotalMilliseconds }
        $verdeckt = 0
        $t = Get-Date
        for ($i = 0; $i -lt $Dauer; $i++) { Start-Sleep 1; if (-not [Lite.Mess]::Frei($p.MainWindowHandle, $s.Bounds.X + 960, $s.Bounds.Y + 520)) { $verdeckt++ } }
        $ms = ((Get-Date) - $t).TotalMilliseconds
        if ($verdeckt) { "Achtung: Fenstermitte $verdeckt von $Dauer s verdeckt" }
        foreach ($q in $alle) {
            $q.Refresh()
            $w = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($q.Id)"
            '{0}; {1}; {2:N1} MB privat; {3:N2} % CPU' -f $Was, $q.ProcessName, ($w.WorkingSetPrivate / 1MB), (($q.TotalProcessorTime.TotalMilliseconds - $vor[$q.Id]) / $ms / [Environment]::ProcessorCount * 100)
        }
        if ($Bild) { $b = New-Object Drawing.Bitmap 1280, 800; $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc(); [void][Lite.Mess]::PrintWindow($p.MainWindowHandle, $dc, 2); $g.ReleaseHdc($dc); $b.Save("$Bild-$Was.png"); $g.Dispose(); $b.Dispose() }
    }
    Start-Sleep $Warten
    Messen 'Leerlauf'
    if ($Uri) {
        $ctl = Join-Path $Daten 'soloist.exe'; $d = Join-Path $Daten 'data'
        & $ctl ctl volume 1 -D $d | Out-Null
        & $ctl ctl play $Uri -D $d | Out-Null
        Start-Sleep 15
        Messen 'Musik'
        & $ctl ctl pause -D $d | Out-Null
    }
} finally {
    # Nur das selbst gestartete Fenster, erst freundlich
    if (-not $p.HasExited) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id } }
}
