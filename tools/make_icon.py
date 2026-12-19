"""Renders assets/icon.png (1024×1024): the Echo app icon.

A black macOS-style tile with a notch-shaped shelf at the top and echo rings
rippling down from it, fading from white to blue.
Run: python tools/make_icon.py   (needs Pillow)
"""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

S = 4  # supersampling
N = 1024 * S
BLUE = (10, 132, 255)
CYAN = (100, 210, 255)


def mask_rounded(box, radius):
    m = Image.new("L", (N, N), 0)
    ImageDraw.Draw(m).rounded_rectangle(box, radius=radius, fill=255)
    return m


def main():
    canvas = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    inset = 100 * S
    tile_box = (inset, inset, N - inset, N - inset)
    radius = 185 * S
    tile_mask = mask_rounded(tile_box, radius)

    shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    shadow.putalpha(mask_rounded((inset, inset + 20 * S, N - inset, N - inset + 20 * S), radius).point(lambda a: a // 2))
    canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(24 * S)))

    # Tile: near-black with a faint top-to-bottom lift.
    tile = Image.new("RGBA", (N, N))
    d = ImageDraw.Draw(tile)
    for y in range(0, N, 8):
        c = int(34 - 26 * y / N)
        d.rectangle((0, y, N, y + 8), fill=(c, c, c + 2, 255))
    body = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    body.paste(tile, (0, 0), tile_mask)

    # Echo rings below the notch: white near it, then blue and fainter further out.
    cx, cy = N // 2, 300 * S
    rd = ImageDraw.Draw(body)
    for i, (r, width, alpha) in enumerate([(160, 54, 255), (285, 48, 215), (410, 42, 150), (535, 36, 85)]):
        t = min(1.0, i / 2)
        color = tuple(int(255 + (BLUE[k] - 255) * t) for k in range(3))
        r *= S
        rd.arc((cx - r, cy - r, cx + r, cy + r), start=25, end=155, fill=(*color, alpha), width=width * S)

    # The notch shelf hanging from the tile's top edge, with curved ears.
    shelf_w, shelf_h, ear = 320 * S, 120 * S, 44 * S
    x0, x1, top = cx - shelf_w // 2, cx + shelf_w // 2, inset
    rd.rounded_rectangle((x0, top - 80 * S, x1, top + shelf_h), radius=56 * S, fill=(0, 0, 0, 255))
    for left in (True, False):
        ex = x0 - ear if left else x1
        rd.rectangle((ex, top, ex + ear, top + ear), fill=(0, 0, 0, 255))
        ox = ex if left else ex + ear  # circle center sits at the outer corner
        rd.ellipse((ox - ear, top, ox + ear, top + 2 * ear), fill=(33, 33, 35, 255))
    # Small light in the shelf.
    rd.ellipse((cx - 18 * S, top + 44 * S, cx + 18 * S, top + 80 * S), fill=(*CYAN, 255))

    # Keep everything inside the tile shape.
    body.putalpha(ImageChops.multiply(body.split()[3], tile_mask))
    canvas.alpha_composite(body)

    out = Path(__file__).resolve().parent.parent / "assets" / "icon.png"
    canvas.resize((1024, 1024), Image.LANCZOS).save(out)
    print(out)


if __name__ == "__main__":
    main()
