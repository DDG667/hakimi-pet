#!/usr/bin/env python3
"""
Generate 6 crisp, supersampled transparent expression sprites for hakimi-pet:
  - wink.png    (happy / default / greeting)
  - stare.png   (deadpan judging stare)
  - angry.png   (stare + anime anger vein + warm flush)
  - sweat.png   (stare + anime sweatdrop + gloom lines)
  - sparkle.png (wink + glowing 4-point cosmic stars)
  - sleepy.png  (wink + twilight tint + floating Zzz)
"""
import math
import os
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageFont

REPO_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPRITE_DIR = os.path.join(REPO_DIR, "sprites")
os.makedirs(SPRITE_DIR, exist_ok=True)

SRC_WINK = "/home/CPlus/Downloads/Gemini_Generated_Image_7cd5ed100f1abba6.png"
SRC_SLEEPY = "/home/CPlus/Downloads/Gemini_Generated_Image_7cd5ed100f1abba6_1.png"
SRC_STARE = "/home/CPlus/hakimi_mig23ml_work/decal_wing_v2.png"
FONT_BOLD = "/usr/share/fonts/gsfonts/NimbusSansNarrow-Bold.otf"
if not os.path.exists(FONT_BOLD):
    FONT_BOLD = "/usr/share/fonts/TTF/HackNerdFont-Bold.ttf"

CANVAS_H = 520  # 2x supersampling, downscaled to 260px
OUT_H = 260


def clean_stare_bg(im):
    """Remove faint dark-brown bookshelf remnants around the border of decal_wing_v2."""
    import numpy as np
    from collections import deque

    arr = np.array(im)
    h, w = arr.shape[:2]
    r = arr[:, :, 0].astype(np.int32)
    g = arr[:, :, 1].astype(np.int32)
    b = arr[:, :, 2].astype(np.int32)
    a = arr[:, :, 3]

    maxc = np.maximum(np.maximum(r, g), b)
    minc = np.minimum(np.minimum(r, g), b)
    is_bg_color = (a == 0) | ((maxc < 115) & ((b - r) < 28) & ((maxc - minc) < 42))

    visited = np.zeros((h, w), dtype=bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_bg_color[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if is_bg_color[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))

    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not visited[ny, nx] and is_bg_color[ny, nx]:
                visited[ny, nx] = True
                q.append((ny, nx))

    arr[visited, 3] = 0
    # Also clear tiny enclosed pure-white background holes between outer wavy hair locks
    xs = np.arange(w)[None, :]
    outer_hair_zone = (xs < int(w * 0.26)) | (xs > int(w * 0.74))
    ys = np.arange(h)[:, None]
    above_cuffs = ys < int(h * 0.80)
    pure_white_hole = (minc > 244) & ((maxc - minc) < 12) & outer_hair_zone & above_cuffs
    arr[pure_white_hole, 3] = 0
    return Image.fromarray(arr, mode="RGBA")


def strip_white_sticker_border(im):
    """Flood-fill from exterior transparent pixels to remove white die-cut sticker outline."""
    import numpy as np
    from collections import deque

    arr = np.array(im)
    h, w = arr.shape[:2]
    r = arr[:, :, 0].astype(np.int32)
    g = arr[:, :, 1].astype(np.int32)
    b = arr[:, :, 2].astype(np.int32)
    a = arr[:, :, 3]

    minc = np.minimum(np.minimum(r, g), b)
    maxc = np.maximum(np.maximum(r, g), b)
    # Exterior transparent OR near-white sticker rim (stops at dark anime lineart!)
    is_rim = (a < 20) | ((minc > 205) & ((maxc - minc) < 42))

    visited = np.zeros((h, w), dtype=bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_rim[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if is_rim[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))

    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not visited[ny, nx] and is_rim[ny, nx]:
                visited[ny, nx] = True
                q.append((ny, nx))

    # Also remove 1px semi-bright anti-aliased fringe adjacent to removed rim
    arr[visited, 3] = 0
    return Image.fromarray(arr, mode="RGBA")


def load_cropped(path, target_h=440, clean_bg=False, strip_white=False, crop_bottom_ratio=1.0):
    im = Image.open(path).convert("RGBA")
    if clean_bg:
        im = clean_stare_bg(im)
    if strip_white:
        im = strip_white_sticker_border(im)
    bbox = im.getbbox()
    if bbox:
        im = im.crop(bbox)
    if crop_bottom_ratio < 1.0:
        im = im.crop((0, 0, im.width, int(im.height * crop_bottom_ratio)))
    scale = target_h / float(im.height)
    im = im.resize((max(1, int(im.width * scale)), target_h), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (CANVAS_H, CANVAS_H), (0, 0, 0, 0))
    px = (CANVAS_H - im.width) // 2
    py = CANVAS_H - im.height - 10
    canvas.alpha_composite(im, (px, py))
    return canvas


def draw_4star(draw, cx, cy, r_out, r_in, fill, outline=None):
    pts = []
    for i in range(8):
        ang = math.radians(i * 45 - 90)
        rad = r_out if i % 2 == 0 else r_in
        pts.append((cx + rad * math.cos(ang), cy + rad * math.sin(ang)))
    draw.polygon(pts, fill=fill, outline=outline)


def draw_anger_vein(canvas, cx, cy, size=34):
    """Crisp anime cross-vein anger mark."""
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    # 4 curved brackets facing outward
    r = size
    w_out = 12
    w_in = 6
    offsets = [(-1, -1, 0, 90), (1, -1, 90, 180), (1, 1, 180, 270), (-1, 1, 270, 360)]
    for ox, oy, a0, a1 in offsets:
        bx = cx + ox * int(r * 0.85)
        by = cy + oy * int(r * 0.85)
        box = (bx - r, by - r, bx + r, by + r)
        d.arc(box, start=a0, end=a1, fill=(255, 255, 255, 245), width=w_out)
        d.arc(box, start=a0, end=a1, fill=(255, 62, 96, 255), width=w_in)
    return Image.alpha_composite(canvas, layer)


def draw_sweatdrop(canvas, cx, cy, scale=1.0):
    """Crisp anime glossy cyan sweatdrop."""
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    # Teardrop polygon
    pts = []
    h = 68 * scale
    w = 38 * scale
    for i in range(40):
        t = i / 40.0 * 2 * math.pi
        # Classic teardrop parametric curve
        x = cx + (w * 0.5) * math.sin(t) * (math.sin(t / 2.0) ** 1.1) * 1.45
        y = cy - h * 0.55 * math.cos(t)
        pts.append((x, y))
    # White outline + cyan body
    d.polygon(pts, fill=(96, 224, 255, 245), outline=(255, 255, 255, 255))
    # Thicker white border via slight offset
    border = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    bd = ImageDraw.Draw(border)
    bd.polygon(pts, fill=(255, 255, 255, 240))
    border = border.filter(ImageFilter.MaxFilter(7))
    border.alpha_composite(layer)
    # Inner highlight
    hd = ImageDraw.Draw(border)
    hd.ellipse((cx - 8 * scale, cy + 2 * scale, cx - 1 * scale, cy + 18 * scale), fill=(240, 252, 255, 235))
    return Image.alpha_composite(canvas, border)


def tint_rgba(im, r_mul, g_mul, b_mul, sat=1.0):
    r, g, b, a = im.split()
    rgb = Image.merge("RGB", (r, g, b))
    if sat != 1.0:
        rgb = ImageEnhance.Color(rgb).enhance(sat)
    rr, gg, bb = rgb.split()
    rr = rr.point(lambda x: min(255, int(x * r_mul)))
    gg = gg.point(lambda x: min(255, int(x * g_mul)))
    bb = bb.point(lambda x: min(255, int(x * b_mul)))
    return Image.merge("RGBA", (rr, gg, bb, a))


def save_out(im, name):
    out = im.resize((OUT_H, OUT_H), Image.Resampling.LANCZOS)
    path = os.path.join(SPRITE_DIR, name)
    out.save(path)
    print(f"Generated {path}")
    return out


def main():
    base_wink = load_cropped(SRC_WINK, 445, strip_white=True, crop_bottom_ratio=0.82)
    base_sleepy = load_cropped(SRC_SLEEPY, 445, crop_bottom_ratio=0.82)
    base_stare = load_cropped(SRC_STARE, 445, clean_bg=True)

    # 1. wink.png
    im_wink = save_out(base_wink, "wink.png")

    # 2. stare.png
    im_stare = save_out(base_stare, "stare.png")

    # 3. angry.png
    angry = tint_rgba(base_stare, 1.08, 0.94, 0.94, sat=1.15)
    angry = draw_anger_vein(angry, 398, 128, size=34)
    im_angry = save_out(angry, "angry.png")

    # 4. sweat.png
    sweat = tint_rgba(base_stare, 0.94, 0.98, 1.07, sat=0.92)
    # Subtle anime gloom lines at top-left
    gloom = Image.new("RGBA", sweat.size, (0, 0, 0, 0))
    gd = ImageDraw.Draw(gloom)
    for gx, gy0, gy1 in [(112, 58, 142), (128, 48, 134), (144, 62, 138)]:
        gd.line([(gx, gy0), (gx, gy1)], fill=(95, 135, 220, 195), width=6)
    gloom = gloom.filter(ImageFilter.GaussianBlur(radius=1.2))
    sweat = Image.alpha_composite(sweat, gloom)
    sweat = draw_sweatdrop(sweat, 408, 148, scale=0.92)
    im_sweat = save_out(sweat, "sweat.png")

    # 5. sparkle.png
    sparkle = tint_rgba(base_wink, 1.04, 1.04, 1.05, sat=1.12)
    sp = Image.new("RGBA", sparkle.size, (0, 0, 0, 0))
    sd = ImageDraw.Draw(sp)
    glow = Image.new("RGBA", sparkle.size, (0, 0, 0, 0))
    gld = ImageDraw.Draw(glow)
    stars = [
        (98, 108, 34, 9, (125, 240, 255, 255)),
        (422, 92, 38, 10, (255, 230, 130, 255)),
        (444, 178, 22, 6, (235, 160, 255, 250)),
        (74, 192, 20, 5, (255, 240, 170, 250)),
    ]
    for cx, cy, ro, ri, col in stars:
        gld.ellipse((cx - ro, cy - ro, cx + ro, cy + ro), fill=(col[0], col[1], col[2], 90))
        draw_4star(sd, cx, cy, ro, ri, col)
        draw_4star(sd, cx, cy, ro * 0.52, ri * 0.45, (255, 255, 255, 255))
    glow = glow.filter(ImageFilter.GaussianBlur(radius=10))
    sparkle = Image.alpha_composite(sparkle, glow)
    sparkle = Image.alpha_composite(sparkle, sp)
    im_sparkle = save_out(sparkle, "sparkle.png")

    # 6. sleepy.png
    sleepy = tint_rgba(base_sleepy, 0.92, 0.94, 1.06, sat=0.88)
    zl = Image.new("RGBA", sleepy.size, (0, 0, 0, 0))
    zd = ImageDraw.Draw(zl)
    for txt, pos, sz, col in [
        ("z", (370, 152), 40, (175, 232, 255, 235)),
        ("Z", (402, 108), 54, (205, 185, 255, 245)),
        ("Z", (436, 56), 68, (140, 235, 255, 255)),
    ]:
        f = ImageFont.truetype(FONT_BOLD, sz)
        for ox, oy in [(-3, 0), (3, 0), (0, -3), (0, 3)]:
            zd.text((pos[0] + ox, pos[1] + oy), txt, font=f, fill=(28, 20, 62, 220))
        zd.text(pos, txt, font=f, fill=col)
    sleepy = Image.alpha_composite(sleepy, zl)
    im_sleepy = save_out(sleepy, "sleepy.png")

    # Save contact sheet in /tmp for visual QC
    sheet = Image.new("RGBA", (OUT_H * 3, OUT_H * 2), (24, 20, 42, 255))
    for idx, im in enumerate([im_wink, im_stare, im_angry, im_sweat, im_sparkle, im_sleepy]):
        sheet.alpha_composite(im, ((idx % 3) * OUT_H, (idx // 3) * OUT_H))
    sheet.save("/tmp/hakimi_sprites_qc.png")
    print("Saved QC sheet to /tmp/hakimi_sprites_qc.png")


if __name__ == "__main__":
    main()
