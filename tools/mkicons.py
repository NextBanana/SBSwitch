#!/usr/bin/env python3
"""Regenerates every icon used by the project.

    python3 tools/mkicons.py

Writes to assets/:
    speaker_dark.ico / speaker_light.ico       tray: speaker cabinet
    headphone_dark.ico / headphone_light.ico   tray: headphones
    app.ico                                    application icon of the .exe

The tray icons come in two flavours: "dark" is a light symbol for a dark
taskbar, "light" a dark symbol for a light one. theme.rs decides at runtime
which of them gets loaded.

Everything is drawn at eight times the target size and then downscaled with
LANCZOS, which keeps edges clean all the way down to 16 px.

Requires Pillow:  pip install pillow
"""

import os
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.normpath(os.path.join(HERE, "..", "assets"))

TRAY_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
APP_SIZES = [16, 20, 24, 32, 48, 64, 128, 256]
SS = 8  # supersampling factor

WHITE = (255, 255, 255, 255)
BLACK = (26, 26, 26, 255)
TRANSPARENT = (0, 0, 0, 0)
BADGE = (37, 99, 235)  # blue of the application icon


# --- Symbols ----------------------------------------------------------------

def speaker_box(d, S, col, hole=TRANSPARENT):
    """Speaker cabinet: enclosure with a tweeter and a woofer.

    The two drivers are punched out as holes. For the application icon the
    background colour is passed in instead, so the badge does not end up with
    actual holes in it.
    """
    u = S / 32.0
    # Enclosure
    d.rounded_rectangle([7 * u, 3 * u, 25 * u, 29 * u], radius=2.2 * u, fill=col)
    # Tweeter
    r, cy = 2.6 * u, 9.0 * u
    d.ellipse([16 * u - r, cy - r, 16 * u + r, cy + r], fill=hole)
    # Woofer
    r, cy = 6.0 * u, 20.4 * u
    d.ellipse([16 * u - r, cy - r, 16 * u + r, cy + r], fill=hole)


def headphone(d, S, col, hole=TRANSPARENT):
    """Headphones: headband with two ear cups."""
    u = S / 32.0
    lw = max(1, int(round(3.0 * u)))
    d.arc([5 * u, 4 * u, 27 * u, 26 * u], start=180, end=360, fill=col, width=lw)
    r = 3.0 * u
    for cx in (7.6 * u, 24.4 * u):
        d.rounded_rectangle([cx - r, 14 * u, cx + r, 25 * u], radius=r, fill=col)


# --- Rendering --------------------------------------------------------------

def render(fn, size, col, hole=TRANSPARENT, badge=False):
    S = size * SS
    img = Image.new("RGBA", (S, S), TRANSPARENT)
    d = ImageDraw.Draw(img)
    if badge:
        d.rounded_rectangle([0, 0, S - 1, S - 1], radius=7 * S / 32.0, fill=BADGE + (255,))
    fn(d, S, col, hole)
    if badge:
        img = shade(img)
    return img.resize((size, size), Image.LANCZOS)


def shade(img):
    """Gentle gradient across the badge, lighter at the top."""
    px = img.load()
    W, H = img.size
    for y in range(H):
        f = 1.0 - 0.28 * (y / max(1, H - 1))
        for x in range(W):
            rr, gg, bb, aa = px[x, y]
            if aa and (rr, gg, bb) == BADGE:
                px[x, y] = (int(BADGE[0] * f + 20), int(BADGE[1] * f), int(BADGE[2] * f), aa)
    return img


def save_ico(frames, sizes, path):
    frames[-1].save(path, format="ICO", sizes=[(s, s) for s in sizes],
                    append_images=frames[:-1])
    print(f"  {os.path.basename(path):22} {os.path.getsize(path):>7} bytes  "
          f"{len(sizes)} sizes")


def main():
    os.makedirs(ASSETS, exist_ok=True)
    print(f"Writing to {ASSETS}")

    for name, fn in (("speaker", speaker_box), ("headphone", headphone)):
        for suffix, col in (("dark", WHITE), ("light", BLACK)):
            frames = [render(fn, s, col) for s in TRAY_SIZES]
            save_ico(frames, TRAY_SIZES, os.path.join(ASSETS, f"{name}_{suffix}.ico"))

    # Application icon: white cabinet on a blue badge, drivers in badge colour
    frames = [render(speaker_box, s, WHITE, hole=BADGE + (255,), badge=True)
              for s in APP_SIZES]
    save_ico(frames, APP_SIZES, os.path.join(ASSETS, "app.ico"))


if __name__ == "__main__":
    main()
