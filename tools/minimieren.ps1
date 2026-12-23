# Minimiert und holt ein eigenes Demofenster wiederholt zurück. Zeichnet es danach noch?
# Aufruf: tools\minimieren.ps1 -Exe target\release\spotify-lite.exe
# -Weg: so viele Millisekunden bleibt es minimiert, 0 = wechselnd kurz, -1 = gar nicht anfassen
param([string]$Exe, [int]$Runden = 24, [int]$Weg = 0)
Add-Type -Namespace Lite -Name Win -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr h, int c);'
$p = Start-Process $Exe -ArgumentList '--demo', '--szenario', '30' -RedirectStandardOutput "$env:TEMP\lite-min-$PID.txt" -PassThru
try {
    Start-Sleep -Seconds 45
    $p.Refresh(); $h = $p.MainWindowHandle
    $steht = 0
    foreach ($i in 1..$Runden) {
        $ms = if ($Weg -gt 0) { $Weg } elseif ($Weg -lt 0) { 12000 } else { (50, 300, 900, 1700, 2600)[$i % 5] }
        if ($Weg -ge 0) { [void][Lite.Win]::ShowWindow($h, 7) }
        Start-Sleep -Milliseconds $ms
        if ($Weg -ge 0) { [void][Lite.Win]::ShowWindow($h, 4) }
        Start-Sleep -Milliseconds 1200
        $p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds
        Start-Sleep -Milliseconds 1500
        $p.Refresh(); $ms = $p.TotalProcessorTime.TotalMilliseconds - $a
        if ($ms -lt 20) { $steht++; "Runde ${i}, $([int]((Get-Date) - $p.StartTime).TotalSeconds) s: steht ($ms ms CPU in 1,5 s)" }
    }
    "$steht von $Runden Runden ohne Bild"
} finally {
    # Nur das selbst gestartete Fenster
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
}
