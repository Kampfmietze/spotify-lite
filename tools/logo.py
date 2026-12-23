"""Zeichnet das Saite-Logo: eine Rauchglasscheibe, darin eine gezupfte Saite mit Abspielkopf.
Aufruf: python tools/logo.py   ->   app/assets/saite.ico, saite-64.png, saite-512.png"""
import math
from PIL import Image, ImageDraw, ImageFilter

S = 1024
INK = (243, 244, 242)
AMBER = (247, 186, 104)
GREY = (150, 152, 150)

def lerp(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))

def field(n, k0=0.30):
    """Lichtfeld: Petrol oben links, Bernstein oben rechts, Rost unten, auf fast schwarzem Grund."""
    img = Image.new("RGB", (n, n))
    px = img.load()
    for y in range(n):
        for x in range(n):
            u, v = x / n, y / n
            k = [(0.30, (14, 17, 19))]
            for cx, cy, s, c in ((0.12, 0.10, 0.30, (10, 92, 108)), (0.92, 0.18, 0.24, (134, 82, 18)), (0.45, 1.05, 0.26, (104, 34, 22))):
                k.append((math.exp(-((u - cx) ** 2 + (v - cy) ** 2) / s), c))
            w = sum(a for a, _ in k)
            px[x, y] = tuple(int(sum(a * c[i] for a, c in k) / w) for i in range(3))
    return img.resize((S, S), Image.BICUBIC)

def string_y(x, head, base, amp):
    d = abs(x - head)
    # Erhebung am Abspielkopf, die nach außen schwingt und verebbt
    return base - amp * math.cos(d / 118.0) * math.exp(-d / 210.0)

def draw(small):
    r = 224
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((24, 24, S - 24, S - 24), r, fill=255)
    img = field(128)
    # Glas: innen dunkler, die Kante bleibt heller
    dark = Image.new("L", (S, S), 0)
    ImageDraw.Draw(dark).rounded_rectangle((60, 60, S - 60, S - 60), r - 36, fill=(70 if small else 120))
    img = Image.composite(Image.new("RGB", (S, S), (8, 9, 10)), img, dark.filter(ImageFilter.GaussianBlur(26)))
    head, base = 430, 655
    amp = 290 if small else 250
    w = 92 if small else 50
    pad = 120 if small else 128
    pts = [(x, string_y(x, head, base, amp)) for x in range(pad, S - pad + 1, 2)]
    # Schein der gespielten Seite
    glow = Image.new("RGB", (S, S), (0, 0, 0))
    g = ImageDraw.Draw(glow)
    for x, y in pts:
        if x <= head:
            g.ellipse((x - w, y - w, x + w, y + w), fill=tuple(int(c * 0.40 * (0.35 + 0.65 * (x - pad) / (head - pad))) for c in AMBER))
    glow = glow.filter(ImageFilter.GaussianBlur(46))
    img = Image.blend(img, Image.eval(img, lambda v: v), 0)
    img = Image.merge("RGB", [Image.eval(Image.merge("L", (a,)), lambda v: v) for a in img.split()])
    from PIL import ImageChops
    img = ImageChops.add(img, glow)
    d = ImageDraw.Draw(img)
    for x, y in pts:
        c = AMBER if x <= head else GREY
        d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=c)
    # Abspielkopf
    hw, hh = (58, 190) if small else (36, 150)
    y = string_y(head, head, base, amp)
    d.rounded_rectangle((head - hw - 14, y - hh - 14, head + hw + 14, y + hh + 14), hw + 14, fill=(14, 15, 16))
    d.rounded_rectangle((head - hw, y - hh, head + hw, y + hh), hw, fill=INK)
    # feine helle Oberkante der Scheibe
    if not small:
        line = Image.new("L", (S, S), 0)
        ImageDraw.Draw(line).rounded_rectangle((27, 27, S - 27, S - 27), r - 3, outline=150, width=7)
        fade = Image.linear_gradient("L").resize((S, S))
        line = ImageChops.multiply(line, Image.eval(fade, lambda v: 255 - v))
        img = Image.composite(Image.new("RGB", (S, S), INK), img, line)
    out = img.convert("RGBA")
    out.putalpha(mask)
    return out

big, small = draw(False), draw(True)
size = lambda n: (small if n <= 48 else big).resize((n, n), Image.LANCZOS)
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
size(256).save("app/assets/saite.ico", sizes=[(n, n) for n in sizes], append_images=[size(n) for n in sizes[:-1]])
size(64).save("app/assets/saite-64.png", optimize=True)
size(512).save("app/assets/saite-512.png", optimize=True)
sheet = Image.new("RGB", (900, 560), (32, 32, 32))
sheet.paste(size(512), (24, 24), size(512))
x = 570
for n in (128, 64, 48, 32, 24, 16):
    y = {128: 24, 64: 180, 48: 270, 32: 340, 24: 390, 16: 430}[n]
    sheet.paste(size(n), (x, y), size(n))
sheet.save("shots/logo.png")
