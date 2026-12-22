#!/usr/bin/env python3
"""
Generate 18 moods / 20 crisp, unified-scale transparent expression/pose sprites for hakimi-pet:
  - wink.png      (happy wink :3)
  - stare.png     (deadpan judging stare)
  - angry.png     (fierce cat-eared anger)
  - sweat.png     (stare + anime sweatdrop + gloom lines)
  - sweat_2.png   (native drawn head-scratching sweatdrop + wry smile)
  - sparkle.png   (wink + glowing 4-point cosmic stars)
  - sparkle_2.png (native drawn starry eyes + clasped hands + golden sparkles)
  - sleepy.png    (peaceful closed eyes + floating Zzz)
  - peace.png     (smug V peace sign + tiny fang)
  - shock.png     (hands on cheeks startled panic)
  - paw.png       (playful cat-paw nyaa wave)
  - drag.png      (dangling scruff-dragged pose)
  - laugh.png     (teasing giggle)
  - music.png     (vibing with headphones)
  - think.png     (finger poking cheek thinking pout)
  - shy.png       (blushing index fingers poking together)
  - cry.png       (teary eyes + droopy ears + little fists)
  - yawn.png      (sleepy teary eyes + hand covering yawn)
  - love.png      (hands forming heart over chest)
  - coffee.png    (holding steaming starry coffee mug)
"""
from collections import deque
import math
import os
import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageFont

REPO_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SPRITE_DIR = os.path.join(REPO_DIR, "sprites")
os.makedirs(SPRITE_DIR, exist_ok=True)

RAW_DIR = os.path.join(REPO_DIR, "assets", "raw")
SRC_WINK = os.path.join(RAW_DIR, "wink.png")
SRC_SLEEPY = os.path.join(RAW_DIR, "sleepy.png")
SRC_STARE = os.path.join(RAW_DIR, "stare.png")
SRC_PEACE = os.path.join(RAW_DIR, "peace.png")
SRC_SHOCK = os.path.join(RAW_DIR, "shock.png")
SRC_PAW = os.path.join(RAW_DIR, "paw.png")
SRC_DRAG = os.path.join(RAW_DIR, "drag.png")
SRC_ANGRY = os.path.join(RAW_DIR, "angry.png")
SRC_LAUGH = os.path.join(RAW_DIR, "laugh.png")
SRC_MUSIC = os.path.join(RAW_DIR, "music.png")
SRC_SWEAT = os.path.join(RAW_DIR, "sweat.jpg")
SRC_SPARKLE = os.path.join(RAW_DIR, "sparkle.jpg")
SRC_THINK = os.path.join(RAW_DIR, "think.jpg")
SRC_SHY = os.path.join(RAW_DIR, "shy.jpg")
SRC_CRY = os.path.join(RAW_DIR, "cry.jpg")
SRC_YAWN = os.path.join(RAW_DIR, "yawn.jpg")
SRC_LOVE = os.path.join(RAW_DIR, "love.jpg")
SRC_COFFEE = os.path.join(RAW_DIR, "coffee.jpg")
SRC_THINKING_DRAG = os.path.join(RAW_DIR, "Gemini_Generated_Image_daa7a980f9af4c26.jpeg")

FONT_BOLD = "/usr/share/fonts/gsfonts/NimbusSansNarrow-Bold.otf"
if not os.path.exists(FONT_BOLD):
    FONT_BOLD = "/usr/share/fonts/TTF/HackNerdFont-Bold.ttf"

CANVAS_H = 520  # 2x supersampling, downscaled to 260px
OUT_H = 260


def clean_stare_bg(im):
    """Remove faint dark-brown bookshelf remnants around the border of decal_wing_v2."""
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
    return Image.fromarray(arr, mode="RGBA")


def strip_white_sticker_border(im):
    """Remove outer white die-cut sticker rim AND enclosed white holes inside hair curls/buns."""
    arr = np.array(im)
    h, w = arr.shape[:2]
    r = arr[:, :, 0].astype(np.int32)
    g = arr[:, :, 1].astype(np.int32)
    b = arr[:, :, 2].astype(np.int32)
    a = arr[:, :, 3]

    minc = np.minimum(np.minimum(r, g), b)
    maxc = np.maximum(np.maximum(r, g), b)
    is_rim = (a < 20) | ((minc > 198) & ((maxc - minc) < 44))

    # 1) Flood-fill exterior white rim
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

    # 2) Clear enclosed white background holes inside outer hair curls & twin buns
    # Keep inner cat-ear fluff (y < 0.27h and 0.25w..0.75w) and white sleeve cuffs (y > 0.78h) untouched!
    xs = np.arange(w)[None, :]
    ys = np.arange(h)[:, None]
    in_ear_fluff = (ys < int(h * 0.28)) & (xs > int(w * 0.23)) & (xs < int(w * 0.77))
    in_center_body = (xs > int(w * 0.34)) & (xs < int(w * 0.66))
    in_cuffs = (ys > int(h * 0.77)) & (xs > int(w * 0.16)) & (xs < int(w * 0.84))

    hair_hole_zone = (~in_ear_fluff) & (~in_center_body) & (~in_cuffs)
    is_white_hole = hair_hole_zone & (minc > 228) & ((maxc - minc) < 16) & (np.abs(r - b) < 12)

    kill_mask = visited | is_white_hole

    # 3) Dilate kill_mask by 2px into light anti-aliased neutral fringe pixels so zero white halo remains
    dilated = kill_mask.copy()
    for _ in range(2):
        up = np.pad(dilated[1:, :], ((0, 1), (0, 0)), constant_values=False)
        dn = np.pad(dilated[:-1, :], ((1, 0), (0, 0)), constant_values=False)
        lt = np.pad(dilated[:, 1:], ((0, 0), (0, 1)), constant_values=False)
        rt = np.pad(dilated[:, :-1], ((0, 0), (1, 0)), constant_values=False)
        adj = up | dn | lt | rt
        fringe = adj & (minc > 195) & ((maxc - minc) < 22) & (np.abs(r - b) < 16) & (~in_ear_fluff) & (~in_center_body)
        dilated = dilated | fringe

    arr[dilated, 3] = 0
    return Image.fromarray(arr, mode="RGBA")


def remove_black_bg(im: Image.Image) -> Image.Image:
    """Remove solid black (#000000) JPG background, interior black cavities, and dark edge halos."""
    arr = np.array(im.convert("RGBA"))
    h, w = arr.shape[:2]
    rgb = arr[:, :, :3]
    maxc = rgb.max(axis=2)

    # 1) Exterior flood-fill from image borders through dark pixels (maxc <= 18)
    is_ext_bg = maxc <= 18
    bg_mask = np.zeros((h, w), dtype=bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_ext_bg[y, x] and not bg_mask[y, x]:
                bg_mask[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if is_ext_bg[y, x] and not bg_mask[y, x]:
                bg_mask[y, x] = True
                q.append((y, x))
    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not bg_mask[ny, nx] and is_ext_bg[ny, nx]:
                bg_mask[ny, nx] = True
                q.append((ny, nx))

    # 2) Interior pure-black cavities (between hair strands, arms/torso, twin buns, floating stars)
    # Require area >= 30 and at least one pixel with maxc <= 4 so navy outfit & lashes stay safe.
    cav_cand = (maxc <= 12) & (~bg_mask)
    visited_cav = np.zeros((h, w), dtype=bool)
    expand_q = deque()
    ys_c, xs_c = np.where(cav_cand)
    for sy, sx in zip(ys_c.tolist(), xs_c.tolist()):
        if visited_cav[sy, sx]:
            continue
        comp = []
        has_pure_black = False
        cq = deque([(sy, sx)])
        visited_cav[sy, sx] = True
        while cq:
            cy, cx = cq.popleft()
            comp.append((cy, cx))
            if maxc[cy, cx] <= 4:
                has_pure_black = True
            for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
                if 0 <= ny < h and 0 <= nx < w and not visited_cav[ny, nx] and cav_cand[ny, nx]:
                    visited_cav[ny, nx] = True
                    cq.append((ny, nx))
        if len(comp) >= 30 and has_pure_black:
            for cy, cx in comp:
                bg_mask[cy, cx] = True
                expand_q.append((cy, cx))

    # Expand marked interior cavities out to maxc <= 18 to match exterior mask boundary
    while expand_q:
        cy, cx = expand_q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not bg_mask[ny, nx] and is_ext_bg[ny, nx]:
                bg_mask[ny, nx] = True
                expand_q.append((ny, nx))

    # 3) Anti-aliased edge de-fringing: smooth alpha ramp + un-darken RGB against black
    dilated = bg_mask.copy()
    for _ in range(4):
        up = np.pad(dilated[1:, :], ((0, 1), (0, 0)), constant_values=False)
        dn = np.pad(dilated[:-1, :], ((1, 0), (0, 0)), constant_values=False)
        lt = np.pad(dilated[:, 1:], ((0, 0), (0, 1)), constant_values=False)
        rt = np.pad(dilated[:, :-1], ((0, 0), (1, 0)), constant_values=False)
        dilated = dilated | up | dn | lt | rt

    edge_band = dilated & (~bg_mask) & (maxc < 64)
    ey, ex = np.where(edge_band)
    if len(ey) > 0:
        a = np.clip((maxc[ey, ex].astype(np.float32) - 10.0) / 54.0, 0.0, 1.0)
        zero_mask = a <= 0.05
        bg_mask[ey[zero_mask], ex[zero_mask]] = True

        keep = ~zero_mask
        ky, kx, ka = ey[keep], ex[keep], a[keep]
        arr[ky, kx, 3] = np.round(ka * 255.0).astype(np.uint8)
        denom = np.maximum(ka, 0.25)[:, None]
        arr[ky, kx, :3] = np.clip(arr[ky, kx, :3].astype(np.float32) / denom, 0.0, 255.0).astype(np.uint8)

    arr[bg_mask, 3] = 0
    return Image.fromarray(arr, mode="RGBA")


def remove_white_bg(im: Image.Image) -> Image.Image:
    """Remove solid white JPG background, enclosed white hair/arm cavities, and white edge halos.

    Preserves inner cat-ear fluff, white eye sclera, skin highlights, and white sleeve cuffs.
    """
    arr = np.array(im.convert("RGBA"))
    h, w = arr.shape[:2]
    r = arr[:, :, 0].astype(np.int32)
    g = arr[:, :, 1].astype(np.int32)
    b = arr[:, :, 2].astype(np.int32)
    minc = np.minimum(np.minimum(r, g), b)
    maxc = np.maximum(np.maximum(r, g), b)
    chroma = maxc - minc
    luma = (0.299 * r + 0.587 * g + 0.114 * b)

    # 1) Exterior flood-fill from image borders through near-white low-chroma pixels
    is_ext_bg = (minc >= 225) & (chroma <= 24)
    bg_mask = np.zeros((h, w), dtype=bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_ext_bg[y, x] and not bg_mask[y, x]:
                bg_mask[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if is_ext_bg[y, x] and not bg_mask[y, x]:
                bg_mask[y, x] = True
                q.append((y, x))
    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not bg_mask[ny, nx] and is_ext_bg[ny, nx]:
                bg_mask[ny, nx] = True
                q.append((ny, nx))

    # 2) Enclosed pure-white background cavities (between hair curls, arms/torso, earring loops)
    # Protect cat-ear fluff, face/eyes/chest center, and white sleeve cuffs.
    xs = np.arange(w)[None, :]
    ys = np.arange(h)[:, None]
    in_ear_fluff = (ys > int(h * 0.20)) & (ys < int(h * 0.36)) & (
        ((xs > int(w * 0.20)) & (xs < int(w * 0.34)))
        | ((xs > int(w * 0.62)) & (xs < int(w * 0.74)))
    )
    in_eyes_face = (ys > int(h * 0.38)) & (ys < int(h * 0.60)) & (xs > int(w * 0.30)) & (xs < int(w * 0.68))
    in_cuffs = (ys > int(h * 0.64)) & (ys < int(h * 0.85)) & (
        ((xs > int(w * 0.24)) & (xs < int(w * 0.38)))
        | ((xs > int(w * 0.60)) & (xs < int(w * 0.79)))
    )
    protected = in_ear_fluff | in_eyes_face | in_cuffs

    cav_cand = (minc >= 244) & (chroma <= 10) & (~bg_mask) & (~protected)
    visited_cav = np.zeros((h, w), dtype=bool)
    expand_q = deque()
    ys_c, xs_c = np.where(cav_cand)
    for sy, sx in zip(ys_c.tolist(), xs_c.tolist()):
        if visited_cav[sy, sx]:
            continue
        comp = []
        has_pure_white = False
        cq = deque([(sy, sx)])
        visited_cav[sy, sx] = True
        while cq:
            cy, cx = cq.popleft()
            comp.append((cy, cx))
            if minc[cy, cx] >= 252 and chroma[cy, cx] <= 4:
                has_pure_white = True
            for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
                if 0 <= ny < h and 0 <= nx < w and not visited_cav[ny, nx] and cav_cand[ny, nx]:
                    visited_cav[ny, nx] = True
                    cq.append((ny, nx))
        if len(comp) >= 80 and has_pure_white:
            for cy, cx in comp:
                bg_mask[cy, cx] = True
                expand_q.append((cy, cx))

    # Expand interior cavities slightly into matching near-white boundary
    while expand_q:
        cy, cx = expand_q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not bg_mask[ny, nx] and is_ext_bg[ny, nx] and not protected[ny, nx]:
                bg_mask[ny, nx] = True
                expand_q.append((ny, nx))

    # 3) Anti-aliased white-fringe cleanup: smooth alpha ramp + un-mix white background RGB
    dilated = bg_mask.copy()
    for _ in range(3):
        up = np.pad(dilated[1:, :], ((0, 1), (0, 0)), constant_values=False)
        dn = np.pad(dilated[:-1, :], ((1, 0), (0, 0)), constant_values=False)
        lt = np.pad(dilated[:, 1:], ((0, 0), (0, 1)), constant_values=False)
        rt = np.pad(dilated[:, :-1], ((0, 0), (1, 0)), constant_values=False)
        dilated = dilated | up | dn | lt | rt

    edge_band = dilated & (~bg_mask) & (luma > 185) & (chroma < 48)
    ey, ex = np.where(edge_band)
    if len(ey) > 0:
        # Higher luminance + lower chroma near bg means more white background blend
        blend_w = np.clip((luma[ey, ex] - 185.0) / 68.0, 0.0, 1.0)
        chroma_keep = np.clip(chroma[ey, ex].astype(np.float32) / 48.0, 0.0, 1.0)
        a = np.clip(1.0 - blend_w * (1.0 - 0.65 * chroma_keep), 0.0, 1.0)
        zero_mask = a <= 0.12
        bg_mask[ey[zero_mask], ex[zero_mask]] = True

        keep = ~zero_mask
        ky, kx, ka = ey[keep], ex[keep], a[keep]
        arr[ky, kx, 3] = np.round(ka * 255.0).astype(np.uint8)
        # Un-blend against white: fg = (obs - (1 - a) * 255) / a
        denom = np.maximum(ka, 0.35)[:, None]
        obs = arr[ky, kx, :3].astype(np.float32)
        fg = (obs - (1.0 - ka[:, None]) * 255.0) / denom
        arr[ky, kx, :3] = np.clip(fg, 0.0, 255.0).astype(np.uint8)

    # 4) Remove any stray 1px neutral white speck directly touching transparency
    up = np.pad(bg_mask[1:, :], ((0, 1), (0, 0)), constant_values=False)
    dn = np.pad(bg_mask[:-1, :], ((1, 0), (0, 0)), constant_values=False)
    lt = np.pad(bg_mask[:, 1:], ((0, 0), (0, 1)), constant_values=False)
    rt = np.pad(bg_mask[:, :-1], ((0, 0), (1, 0)), constant_values=False)
    touch = up | dn | lt | rt
    stray = (~bg_mask) & touch & (minc >= 218) & (chroma <= 18) & (~in_cuffs)
    arr[stray, 3] = 0

    arr[bg_mask, 3] = 0
    return Image.fromarray(arr, mode="RGBA")


def load_cropped(path, target_h=445, clean_bg=False, strip_white=False, strip_black=False, strip_white_bg=False, crop_bottom_ratio=1.0):
    im = Image.open(path).convert("RGBA")
    if clean_bg:
        im = clean_stare_bg(im)
    if strip_white:
        im = strip_white_sticker_border(im)
    if strip_black:
        im = remove_black_bg(im)
    if strip_white_bg:
        im = remove_white_bg(im)
    bbox = im.getbbox()
    if bbox:
        im = im.crop(bbox)
    if crop_bottom_ratio < 1.0:
        im = im.crop((0, 0, im.width, int(im.height * crop_bottom_ratio)))
    scale = min(target_h / float(im.height), (CANVAS_H - 4) / float(im.width))
    new_w = max(1, int(round(im.width * scale)))
    new_h = max(1, int(round(im.height * scale)))
    im = im.resize((new_w, new_h), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (CANVAS_H, CANVAS_H), (0, 0, 0, 0))
    px = max(0, (CANVAS_H - im.width) // 2)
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
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    r = size
    offsets = [(-1, -1, 0, 90), (1, -1, 90, 180), (1, 1, 180, 270), (-1, 1, 270, 360)]
    for ox, oy, a0, a1 in offsets:
        bx = cx + ox * int(r * 0.85)
        by = cy + oy * int(r * 0.85)
        box = (bx - r, by - r, bx + r, by + r)
        d.arc(box, start=a0, end=a1, fill=(255, 255, 255, 245), width=12)
        d.arc(box, start=a0, end=a1, fill=(255, 62, 96, 255), width=6)
    return Image.alpha_composite(canvas, layer)


def draw_sweatdrop(canvas, cx, cy, scale=1.0):
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    pts = []
    h = 68 * scale
    w = 38 * scale
    for i in range(40):
        t = i / 40.0 * 2 * math.pi
        x = cx + (w * 0.5) * math.sin(t) * (math.sin(t / 2.0) ** 1.1) * 1.45
        y = cy - h * 0.55 * math.cos(t)
        pts.append((x, y))
    d.polygon(pts, fill=(96, 224, 255, 245), outline=(255, 255, 255, 255))
    border = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    bd = ImageDraw.Draw(border)
    bd.polygon(pts, fill=(255, 255, 255, 240))
    border = border.filter(ImageFilter.MaxFilter(7))
    border.alpha_composite(layer)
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
    out.save(path, optimize=True, compress_level=9)
    print(f"Generated {path}")
    return out


SLEEPY_TINT = (0.92, 0.94, 1.06, 0.88)


def apply_sleepy_palette(im):
    """Align sprite palette to sleepy.png's cool moonlight-lavender color grading."""
    r_mul, g_mul, b_mul, sat = SLEEPY_TINT
    return tint_rgba(im, r_mul, g_mul, b_mul, sat=sat)


def main():
    base_wink = apply_sleepy_palette(load_cropped(SRC_WINK, 445, strip_white=True, crop_bottom_ratio=0.82))
    base_sleepy = apply_sleepy_palette(load_cropped(SRC_SLEEPY, 445, crop_bottom_ratio=0.82))
    base_stare = apply_sleepy_palette(load_cropped(SRC_STARE, 445, clean_bg=True))
    base_peace = apply_sleepy_palette(load_cropped(SRC_PEACE, 445, crop_bottom_ratio=0.82))
    base_shock = apply_sleepy_palette(load_cropped(SRC_SHOCK, 445, crop_bottom_ratio=0.82))
    base_paw = apply_sleepy_palette(load_cropped(SRC_PAW, 445, crop_bottom_ratio=0.82))
    base_drag = apply_sleepy_palette(load_cropped(SRC_DRAG, 465, crop_bottom_ratio=0.88))
    base_angry = apply_sleepy_palette(load_cropped(SRC_ANGRY, 445, crop_bottom_ratio=0.82))
    base_laugh = apply_sleepy_palette(load_cropped(SRC_LAUGH, 445, crop_bottom_ratio=0.82))
    base_music = apply_sleepy_palette(load_cropped(SRC_MUSIC, 445, crop_bottom_ratio=0.82))
    base_sweat_2 = apply_sleepy_palette(load_cropped(SRC_SWEAT, 445, strip_black=True, crop_bottom_ratio=0.86))
    base_sparkle_2 = apply_sleepy_palette(load_cropped(SRC_SPARKLE, 445, strip_black=True, crop_bottom_ratio=0.86))
    base_think = apply_sleepy_palette(load_cropped(SRC_THINK, 445, strip_black=True, crop_bottom_ratio=0.86))
    base_shy = apply_sleepy_palette(load_cropped(SRC_SHY, 445, strip_black=True, crop_bottom_ratio=0.88))
    base_cry = apply_sleepy_palette(load_cropped(SRC_CRY, 445, strip_black=True, crop_bottom_ratio=0.86))
    base_yawn = apply_sleepy_palette(load_cropped(SRC_YAWN, 445, strip_black=True, crop_bottom_ratio=0.86))
    base_love = apply_sleepy_palette(load_cropped(SRC_LOVE, 445, strip_black=True, crop_bottom_ratio=0.88))
    base_coffee = apply_sleepy_palette(load_cropped(SRC_COFFEE, 445, strip_black=True, crop_bottom_ratio=0.86))

    im_wink = save_out(base_wink, "wink.png")
    im_stare = save_out(base_stare, "stare.png")

    im_angry = save_out(base_angry, "angry.png")

    sweat = base_stare.copy()
    gloom = Image.new("RGBA", sweat.size, (0, 0, 0, 0))
    gd = ImageDraw.Draw(gloom)
    for gx, gy0, gy1 in [(112, 58, 142), (128, 48, 134), (144, 62, 138)]:
        gd.line([(gx, gy0), (gx, gy1)], fill=(95, 135, 220, 195), width=6)
    gloom = gloom.filter(ImageFilter.GaussianBlur(radius=1.2))
    sweat = Image.alpha_composite(sweat, gloom)
    sweat = draw_sweatdrop(sweat, 408, 148, scale=0.92)
    im_sweat = save_out(sweat, "sweat.png")
    im_sweat_2 = save_out(base_sweat_2, "sweat_2.png")

    sparkle = base_wink.copy()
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
    im_sparkle_2 = save_out(base_sparkle_2, "sparkle_2.png")

    sleepy = base_sleepy.copy()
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

    im_peace = save_out(base_peace, "peace.png")
    im_shock = save_out(base_shock, "shock.png")
    im_paw = save_out(base_paw, "paw.png")
    im_drag = save_out(base_drag, "drag.png")
    im_laugh = save_out(base_laugh, "laugh.png")
    im_music = save_out(base_music, "music.png")
    im_think = save_out(base_think, "think.png")
    im_shy = save_out(base_shy, "shy.png")
    im_cry = save_out(base_cry, "cry.png")
    im_yawn = save_out(base_yawn, "yawn.png")
    im_love = save_out(base_love, "love.png")
    im_coffee = save_out(base_coffee, "coffee.png")
    if os.path.exists(SRC_THINKING_DRAG):
        base_thinking_drag = apply_sleepy_palette(
            load_cropped(SRC_THINKING_DRAG, 476, strip_white_bg=True, crop_bottom_ratio=0.90)
        )
        im_thinking_drag = save_out(base_thinking_drag, "thinking_drag.png")
        td_qc = [im_drag, im_thinking_drag, im_think]
        qc_sheet = Image.new("RGBA", (OUT_H * len(td_qc), OUT_H * 2), (26, 29, 44, 255))
        light_strip = Image.new("RGBA", (OUT_H * len(td_qc), OUT_H), (232, 236, 244, 255))
        qc_sheet.paste(light_strip, (0, OUT_H))
        for i, im in enumerate(td_qc):
            qc_sheet.alpha_composite(im, (i * OUT_H, 0))
            qc_sheet.alpha_composite(im, (i * OUT_H, OUT_H))
        qc_sheet.save("/tmp/hakimi_thinking_drag_qc.png")
        print("Saved thinking_drag QC sheet to /tmp/hakimi_thinking_drag_qc.png")

    # 5x4 QC contact sheet covering all 20 sprites (18 moods)
    sheet = Image.new("RGBA", (OUT_H * 5, OUT_H * 4), (24, 20, 42, 255))
    all_imgs = [
        im_wink, im_stare, im_angry, im_sweat, im_sweat_2,
        im_sparkle, im_sparkle_2, im_sleepy, im_peace, im_shock,
        im_paw, im_drag, im_laugh, im_music, im_think,
        im_shy, im_cry, im_yawn, im_love, im_coffee,
    ]
    for idx, im in enumerate(all_imgs):
        sheet.alpha_composite(im, ((idx % 5) * OUT_H, (idx // 5) * OUT_H))
    sheet.save("/tmp/hakimi_sprites_qc.png")
    print("Saved 5x4 QC sheet to /tmp/hakimi_sprites_qc.png")

    # Dual-background QC preview comparing new 4 sprites + wink on dark & light backgrounds
    compare = [im_wink, im_cry, im_yawn, im_love, im_coffee]
    dual = Image.new("RGBA", (OUT_H * len(compare), OUT_H * 2), (26, 29, 44, 255))
    light_band = Image.new("RGBA", (OUT_H * len(compare), OUT_H), (232, 236, 244, 255))
    dual.paste(light_band, (0, OUT_H))
    for i, im in enumerate(compare):
        dual.alpha_composite(im, (i * OUT_H, 0))
        dual.alpha_composite(im, (i * OUT_H, OUT_H))
    dual.save("/tmp/hakimi_new4_qc.png")
    print("Saved dual-bg QC sheet to /tmp/hakimi_new4_qc.png")


if __name__ == "__main__":
    main()
