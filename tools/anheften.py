"""Heftet Spotify Lite an die Taskleiste: öffnet per UI-Automation das Kontextmenü ihres Taskleistensymbols
und löst dort „An Taskleiste anheften“ aus. Mit --loesen <Name> stattdessen einen alten Eintrag lösen. Bewegt weder Maus noch Tastatur. Braucht: pip install comtypes
Blendet sich die Taskleiste automatisch aus, wird das für die Dauer des Vorgangs abgeschaltet und danach wiederhergestellt.
Aufruf: python -u tools/anheften.py [--nur-zeigen] [--loesen <Name>] [--bild <Datei.png>]
--bild nimmt danach nur den Streifen der Taskleiste auf. Braucht dafür: pip install pillow"""
import atexit, ctypes, os, subprocess, sys, time
from ctypes import wintypes as wt
import comtypes, comtypes.client
comtypes.client.GetModule("UIAutomationCore.dll")
from comtypes.gen import UIAutomationClient as U

EXE = os.path.expandvars(r"%LOCALAPPDATA%\Programs\Spotify Lite\spotify-lite.exe")
LOESEN = sys.argv[sys.argv.index("--loesen") + 1] if "--loesen" in sys.argv else None
NAME = LOESEN or "Spotify Lite"
PUNKT = ("Von Taskleiste lösen", "Unpin from taskbar") if LOESEN else ("An Taskleiste anheften", "Pin to taskbar")
PINS = os.path.expandvars(r"%APPDATA%\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar")

class AppBar(ctypes.Structure):
    _fields_ = [("cbSize", wt.DWORD), ("hWnd", wt.HWND), ("msg", wt.UINT), ("edge", wt.UINT), ("rc", wt.RECT), ("lParam", wt.LPARAM)]
u32, sh = ctypes.windll.user32, ctypes.windll.shell32
u32.FindWindowW.restype = wt.HWND
sh.SHAppBarMessage.argtypes = [wt.DWORD, ctypes.POINTER(AppBar)]; sh.SHAppBarMessage.restype = ctypes.c_size_t
def appbar(msg, state=0):
    d = AppBar(cbSize=ctypes.sizeof(AppBar), hWnd=u32.FindWindowW("Shell_TrayWnd", None), lParam=state)
    return sh.SHAppBarMessage(msg, ctypes.byref(d))
GET, SET, AUTOHIDE = 4, 10, 1

uia = comtypes.client.CreateObject("{e22ad333-b25f-460c-83d0-0581107395c9}", interface=U.IUIAutomation)
prop = uia.CreatePropertyCondition
root = uia.GetRootElement()
def found(parent, scope, cond):
    a = parent.FindAll(scope, cond)
    return [a.GetElement(i) for i in range(a.Length)] if a else []
def button():
    for e in found(tray, U.TreeScope_Descendants, prop(U.UIA_ControlTypePropertyId, U.UIA_ButtonControlTypeId)):
        if (e.CurrentName or "").startswith(NAME):
            return e
def menu_items():
    # Die Sprungliste gehört nicht dem Explorer, sondern einem eigenen Windows-Prozess.
    for w in found(root, U.TreeScope_Children, prop(U.UIA_ClassNamePropertyId, "Windows.UI.Core.CoreWindow")):
        for e in found(w, U.TreeScope_Descendants, uia.CreateTrueCondition()):
            yield w, e
def wait(f, s=10):
    end = time.time() + s
    while time.time() < end:
        r = f()
        if r: return r
        time.sleep(0.25)
def taskbar():
    e = root.FindFirst(U.TreeScope_Children, prop(U.UIA_ClassNamePropertyId, "Shell_TrayWnd"))
    return e if e else None
def pin_item():
    for _, e in menu_items():
        n = e.CurrentName or ""
        if n in PUNKT:
            return e

old = appbar(GET)
if old & AUTOHIDE:
    atexit.register(lambda: appbar(SET, old))
    appbar(SET, old & ~AUTOHIDE)
# Direkt nach einer Änderung an den angehefteten Symbolen ist die Leiste kurz nicht ansprechbar.
tray = wait(taskbar) or sys.exit("Taskleiste nicht gefunden.")
if not LOESEN:
    p = subprocess.Popen([EXE, "--demo", "--szenario", "0.2"], stdout=subprocess.DEVNULL)
    atexit.register(p.terminate)
b = wait(button) or sys.exit(f"Kein Taskleistensymbol namens {NAME} gefunden.")
print("Symbol:", b.CurrentName, "|", b.CurrentClassName, "|", b.CurrentAutomationId)
b.QueryInterface(U.IUIAutomationElement3).ShowContextMenu()
item = wait(pin_item, 6)
if not item:
    for w, e in menu_items():
        print("  ", w.CurrentClassName, "|", e.CurrentClassName, "|", e.CurrentName, "|", e.CurrentControlType)
    sys.exit("Menüpunkt nicht gefunden.")
print("Menüpunkt:", item.CurrentName, "|", item.CurrentClassName, item.CurrentControlType)
if "--nur-zeigen" in sys.argv:
    sys.exit(0)
item.GetCurrentPattern(U.UIA_InvokePatternId).QueryInterface(U.IUIAutomationInvokePattern).Invoke()
da = lambda: [f for f in os.listdir(PINS) if f.startswith(NAME)]
if LOESEN:
    print("Gelöst:", "ja" if wait(lambda: not da(), 6) else "nein")
else:
    print("Angeheftet:", wait(da, 6) or "nein")
if "--bild" in sys.argv:
    from PIL import ImageGrab
    time.sleep(1.5)
    q = tray.CurrentBoundingRectangle
    ImageGrab.grab((q.left, q.top, q.right, q.bottom), all_screens=True).save(sys.argv[sys.argv.index("--bild") + 1])
    print("Bild:", q.left, q.top, q.right, q.bottom)
