"""Renders assets/icon.png (1024×1024): the Patina app icon.

A macOS-style rounded tile in verdigris with copper accents, a search bar
(the launcher) and a stack of cards (the clipboard history).
Run: python tools/make_icon.py   (needs Pillow)
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

S = 4  # supersampling
N = 1024 * S
COPPER = (217, 131, 79)
VERDIGRIS = (92, 200, 178)
TOP = (120, 216, 196)
BOTTOM = (24, 110, 97)
INK = (21, 22, 25)


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def rounded(size, box, radius, fill):
    layer = Image.new("L", size, 0)
    ImageDraw.Draw(layer).rounded_rectangle(box, radius=radius, fill=fill)
    return layer


def main():
    canvas = Image.new("RGBA", (N, N), (0, 0, 0, 0))

    # Tile: Apple's grid puts an 824px body inside the 1024 canvas.
    inset = 100 * S
    tile_box = (inset, inset, N - inset, N - inset)
    radius = 185 * S

    shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    shadow.putalpha(rounded((N, N), (inset, inset + 18 * S, N - inset, N - inset + 18 * S), radius, 120))
    canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(22 * S)))

    gradient = Image.new("RGBA", (N, N))
    px = gradient.load()
    step = 4
    for y in range(0, N, step):
        for x in range(0, N, step):
            t = min(1.0, max(0.0, (y * 0.8 + x * 0.2) / N * 1.2 - 0.1))
            c = lerp(TOP, BOTTOM, t)
            for dy in range(step):
                for dx in range(step):
                    px[x + dx, y + dy] = (*c, 255)
    tile = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    tile.paste(gradient, (0, 0), rounded((N, N), tile_box, radius, 255))
    canvas.alpha_composite(tile)

    d = ImageDraw.Draw(canvas)
    # Card stack (clipboard history), back to front.
    cx = N // 2
    for w, top, color in [(470, 560, (64, 70, 74)), (530, 520, (40, 44, 48)), (590, 478, INK)]:
        w *= S
        top *= S
        box = (cx - w // 2, top, cx + w // 2, top + 250 * S)
        d.rounded_rectangle(box, radius=44 * S, fill=(*color, 255))
    # Lines of text on the front card.
    for j, (w, color) in enumerate([(300, COPPER), (380, (236, 237, 238)), (240, (142, 148, 156))]):
        y = 540 * S + j * 52 * S
        d.rounded_rectangle((cx - 245 * S, y, cx - 245 * S + w * S, y + 22 * S), radius=11 * S, fill=(*color, 255))

    # Search bar (launcher) floating above.
    bar = (cx - 330 * S, 250 * S, cx + 330 * S, 400 * S)
    bar_shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    bar_shadow.putalpha(rounded((N, N), (bar[0], bar[1] + 14 * S, bar[2], bar[3] + 14 * S), 75 * S, 110))
    canvas.alpha_composite(bar_shadow.filter(ImageFilter.GaussianBlur(18 * S)))
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle(bar, radius=75 * S, fill=(250, 250, 248, 255))
    # Magnifier.
    mx, my, r = bar[0] + 95 * S, (bar[1] + bar[3]) // 2 - 6 * S, 34 * S
    d.ellipse((mx - r, my - r, mx + r, my + r), outline=(*INK, 255), width=15 * S)
    d.line((mx + 24 * S, my + 24 * S, mx + 56 * S, my + 56 * S), fill=(*INK, 255), width=17 * S)
    # Cursor.
    d.rounded_rectangle((mx + 95 * S, my - 40 * S, mx + 109 * S, my + 46 * S), radius=7 * S, fill=(*COPPER, 255))

    out = Path(__file__).resolve().parent.parent / "assets" / "icon.png"
    canvas.resize((1024, 1024), Image.LANCZOS).save(out)
    print(out)


if __name__ == "__main__":
    main()
