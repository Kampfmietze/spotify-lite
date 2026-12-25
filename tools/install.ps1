# Legt Spotify Lite an einen festen Ort und ins Startmenü. Nur für diesen Benutzer, ohne Administratorrechte.
# Aufruf: powershell -ExecutionPolicy Bypass -File tools\install.ps1
$ErrorActionPreference = 'Stop'
$von = Join-Path $PSScriptRoot '..\target\release\spotify-lite.exe'
$ziel = Join-Path $env:LOCALAPPDATA 'Programs\Spotify Lite'
$exe = Join-Path $ziel 'spotify-lite.exe'
New-Item -ItemType Directory -Force $ziel | Out-Null

# Darf auch laufen, während Spotify Lite offen ist: Windows lässt die Datei eines laufenden Programms umbenennen, nur
# nicht überschreiben. Das offene Fenster läuft mit der alten Datei weiter, der nächste Start nimmt die neue.
$neu = Join-Path $ziel 'neu.tmp'
Copy-Item $von $neu -Force
# Reste früherer Läufe; was noch läuft, lässt sich nicht löschen und bleibt bis zum nächsten Mal liegen.
Get-ChildItem $ziel -Filter 'alt-*.tmp' | Remove-Item -Force -ErrorAction SilentlyContinue
$alt = Join-Path $ziel "alt-$([guid]::NewGuid().ToString('N')).tmp"
if (Test-Path $exe) { Move-Item $exe $alt }
try { Move-Item $neu $exe } catch { if (Test-Path $alt) { Move-Item $alt $exe }; throw }
Remove-Item $alt -Force -ErrorAction SilentlyContinue
$offen = Test-Path $alt
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Spotify Lite.lnk'

# Die Verknüpfung braucht dieselbe Kennung wie das Programm (APP_ID in app\src\win.rs), sonst kennt die Medienanzeige
# von Windows weder Namen noch Symbol. WScript.Shell kann das nicht, deshalb der Weg über IPropertyStore.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
namespace Lite {
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLink { }
    [ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IShellLinkW {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder f, int n, IntPtr d, uint flags);
        void GetIDList(out IntPtr p); void SetIDList(IntPtr p);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int n);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int n);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int n);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetHotkey(out short k); void SetHotkey(short k);
        void GetShowCmd(out int c); void SetShowCmd(int c);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int n, out int i);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string s, int i);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string s, uint r);
        void Resolve(IntPtr h, uint flags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string s);
    }
    [StructLayout(LayoutKind.Sequential, Pack = 4)] struct Key { public Guid Id; public uint Pid; }
    [StructLayout(LayoutKind.Sequential)] struct Variant { public ushort Type; public ushort A, B, C; public IntPtr Value; public IntPtr More; }
    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IPropertyStore {
        void GetCount(out uint n); void GetAt(uint i, out Key k); void GetValue(ref Key k, out Variant v);
        void SetValue(ref Key k, ref Variant v); void Commit();
    }
    public static class Link {
        public static void Save(string lnk, string exe, string dir, string name, string id) {
            var l = (IShellLinkW)new ShellLink();
            l.SetPath(exe); l.SetWorkingDirectory(dir); l.SetIconLocation(exe, 0); l.SetDescription(name);
            var key = new Key { Id = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), Pid = 5 };
            var v = new Variant { Type = 31, Value = Marshal.StringToCoTaskMemUni(id) };
            var store = (IPropertyStore)l;
            store.SetValue(ref key, ref v); store.Commit();
            Marshal.FreeCoTaskMem(v.Value);
            ((IPersistFile)l).Save(lnk, true);
        }
        [DllImport("shell32.dll")] static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);
        /// Der Explorer soll Symbole neu einlesen statt aus seinem Zwischenspeicher zu nehmen.
        public static void Refresh() { SHChangeNotify(0x08000000, 0, IntPtr.Zero, IntPtr.Zero); }
    }
}
'@
[Lite.Link]::Save($lnk, $exe, $ziel, 'Spotify Lite', 'SpotifyLite.Player')
[Lite.Link]::Refresh()
"Installiert: $exe"
"Startmenü:  $lnk"
if ($offen) { 'Spotify Lite ist gerade offen. Die neue Fassung gilt ab dem nächsten Start.' }
