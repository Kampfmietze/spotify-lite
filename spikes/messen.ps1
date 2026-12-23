# Startet ein Spike-Fenster, misst privaten Arbeitssatz und CPU, wartet auf das selbst beendete Programm.
param([string]$Exe, [string]$Arg = '', [int]$Secs = 14, [string]$Bild = '')
$out = [IO.Path]::GetTempFileName()
$p = Start-Process $Exe -ArgumentList "$Arg --secs $Secs".Trim() -PassThru -RedirectStandardOutput $out
Start-Sleep ($Secs - 6); $p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; $t0 = Get-Date
Start-Sleep 3; $p.Refresh(); $cpu = ($p.TotalProcessorTime.TotalMilliseconds - $c0) / ((Get-Date) - $t0).TotalMilliseconds / [Environment]::ProcessorCount * 100
$w = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
"{0} {1}: privat {2:N1} MB | Arbeitssatz {3:N1} MB | Commit {4:N1} MB | CPU {5:N2} % gesamt" -f (Split-Path $Exe -Leaf), $Arg, ($w.WorkingSetPrivate/1MB), ($w.WorkingSet/1MB), ($w.PrivateBytes/1MB), $cpu
if (-not $p.WaitForExit(15000)) { Stop-Process -Id $p.Id; 'nicht selbst beendet' }
Get-Content $out; Remove-Item $out
