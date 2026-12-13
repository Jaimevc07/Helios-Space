"""
Helios brand art for the Windows installers (NSIS / MSI): the official isotype on the dark Helios veil with its
warm sun glow, like the startup screen.

    python scripts/brand/generate.py            # writes src-tauri/installer/*.bmp
    python scripts/brand/generate.py --preview  # also writes a preview sheet to scripts/brand/out

Only needs Pillow. The app icons (src-tauri/icons) are already the Helios logo and are not touched.
"""
import os
import random
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
LOGO = os.path.join(ROOT, "public", "brand", "helios.png")
INSTALLER = os.path.join(ROOT, "src-tauri", "installer")
OUT = os.path.join(os.path.dirname(__file__), "out")

BG = (14, 15, 20)
GLOW = (255, 186, 92)
TEXT = (240, 240, 245)
MUTED = (150, 152, 165)


def font(names, size):
    for n in names:
        p = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts", n)
        if os.path.exists(p):
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


def veil(w, h, gx=0.5, gy=0.42, gr=0.7, strength=70):
    """Dark Helios veil with a soft warm glow centred at (gx, gy)."""
    img = Image.new("RGBA", (w, h), BG + (255,))
    g = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    R = max(w, h) * gr / 2
    ImageDraw.Draw(g).ellipse((w * gx - R, h * gy - R, w * gx + R, h * gy + R), fill=GLOW + (strength,))
    img.alpha_composite(g.filter(ImageFilter.GaussianBlur(R * 0.55)))
    return img


def specks(img, seed, density=0.00007, maxa=60):
    """A few faint warm specks, like dust in sunlight."""
    rnd = random.Random(seed)
    d = ImageDraw.Draw(img)
    w, h = img.size
    for _ in range(int(w * h * density)):
        x, y = rnd.uniform(0, w), rnd.uniform(0, h)
        r = rnd.choice((0.7, 0.9, 1.2, 1.6))
        d.ellipse((x - r, y - r, x + r, y + r), fill=(255, 226, 180, int(rnd.uniform(18, maxa))))


def logo(img, cx, cy, size, glow=True):
    """The white isotype centred at (cx, cy), with its warm halo."""
    mark = Image.open(LOGO).convert("RGBA").resize((int(size), int(size)), Image.LANCZOS)
    x, y = int(cx - size / 2), int(cy - size / 2)
    if glow:
        alpha = mark.split()[3]
        halo = Image.new("RGBA", mark.size, GLOW + (0,))
        halo.putalpha(alpha.point(lambda a: int(a * 0.95)))
        pad = int(size * 0.6)
        big = Image.new("RGBA", (mark.width + 2 * pad, mark.height + 2 * pad), (0, 0, 0, 0))
        big.alpha_composite(halo, (pad, pad))
        img.alpha_composite(big.filter(ImageFilter.GaussianBlur(size * 0.12)), (x - pad, y - pad))
    img.alpha_composite(mark, (x, y))


def sidebar(w=164, h=314):
    ss = 3
    img = veil(w * ss, h * ss, gy=0.36, gr=0.62, strength=60)
    specks(img, 3)
    logo(img, w * ss / 2, h * ss * 0.36, w * ss * 0.42)
    d = ImageDraw.Draw(img)
    f1 = font(["seguisb.ttf", "segoeuib.ttf", "arialbd.ttf"], 17 * ss)
    f2 = font(["segoeui.ttf", "arial.ttf"], 8.5 * ss)
    y = h * ss * 0.66
    d.text((w * ss / 2, y), "HELIOS", font=f1, fill=TEXT, anchor="mm")
    d.text((w * ss / 2, y + 18 * ss), "ENTORNO DE TRABAJO", font=f2, fill=MUTED, anchor="mm")
    d.line((w * ss * 0.32, y + 31 * ss, w * ss * 0.68, y + 31 * ss), fill=(196, 140, 70), width=ss)
    return img.resize((w, h), Image.LANCZOS)


def header(w=150, h=57):
    ss = 3
    img = veil(w * ss, h * ss, gx=0.18, gy=0.5, gr=0.42, strength=55)
    specks(img, 5, density=0.00008, maxa=45)
    logo(img, h * ss * 0.55, h * ss / 2, h * ss * 0.5)
    d = ImageDraw.Draw(img)
    f1 = font(["seguisb.ttf", "arialbd.ttf"], 14 * ss)
    f2 = font(["segoeui.ttf", "arial.ttf"], 6.5 * ss)
    d.text((h * ss * 1.08, h * ss * 0.44), "HELIOS", font=f1, fill=TEXT, anchor="lm")
    d.text((h * ss * 1.09, h * ss * 0.73), "ENTORNO DE TRABAJO", font=f2, fill=MUTED, anchor="lm")
    return img.resize((w, h), Image.LANCZOS)


def wix_dialog(w=493, h=312):
    """MSI welcome / finish: art on the left 164 px, white area on the right for the dialog text."""
    img = Image.new("RGBA", (w, h), (255, 255, 255, 255))
    img.alpha_composite(sidebar(164, h), (0, 0))
    return img


def wix_banner(w=493, h=58):
    """MSI page banner: the dialog text is on the left, so the art goes on the right, fading into white."""
    ss = 3
    img = Image.new("RGBA", (w * ss, h * ss), (255, 255, 255, 255))
    pw = 120 * ss
    panel = veil(pw, h * ss, gx=0.58, gy=0.5, gr=0.55, strength=55)
    specks(panel, 9, density=0.00008, maxa=45)
    logo(panel, pw * 0.58, h * ss / 2, h * ss * 0.52)
    mask = Image.new("L", panel.size, 255)
    md = ImageDraw.Draw(mask)
    for i in range(40 * ss):
        md.line((i, 0, i, h * ss), fill=int(255 * (i / (40 * ss)) ** 1.5))
    img.paste(panel, (w * ss - pw, 0), mask)
    return img.resize((w, h), Image.LANCZOS)


def save_bmp(img, path):
    img.convert("RGB").save(path, "BMP")


def main():
    os.makedirs(INSTALLER, exist_ok=True)
    save_bmp(sidebar(), os.path.join(INSTALLER, "nsis-sidebar.bmp"))
    save_bmp(header(), os.path.join(INSTALLER, "nsis-header.bmp"))
    save_bmp(wix_dialog(), os.path.join(INSTALLER, "wix-dialog.bmp"))
    save_bmp(wix_banner(), os.path.join(INSTALLER, "wix-banner.bmp"))
    if "--preview" in sys.argv:
        os.makedirs(OUT, exist_ok=True)
        sheet = Image.new("RGB", (700, 500), (240, 240, 240))
        sheet.paste(sidebar().convert("RGB"), (10, 10))
        sheet.paste(header().convert("RGB"), (190, 10))
        sheet.paste(wix_banner().convert("RGB"), (190, 90))
        sheet.paste(wix_dialog().convert("RGB"), (190, 170))
        sheet.save(os.path.join(OUT, "installer.png"))
    print("ok")


if __name__ == "__main__":
    main()
