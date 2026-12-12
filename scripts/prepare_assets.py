#!/usr/bin/env python3
"""Build JokerGems/Resources/Assets.xcassets from the provided art and generated art.

Provided art lives in Joker_Gems_assets/, generated art (green chroma key) in art_src/generated/.
"""
import json
import shutil
import sys
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "Joker_Gems_assets"
GEN = ROOT / "art_src" / "generated"
XCASSETS = ROOT / "JokerGems" / "Resources" / "Assets.xcassets"

GEMS = ["heart", "fan", "crystall", "drum", "moon", "drop", "clock", "key"]

# Sorted top-to-bottom, left-to-right component order of game_buttons.webp.
BUTTON_NAMES = [
    "btn_play", "btn_play_round", "btn_next_level", "btn_levels", "btn_back",
    "btn_menu", "btn_sound_on", "btn_sound_off", "btn_plus", "btn_minus", "btn_pause", "btn_restart",
]

KEYED = {
    "joker_gem": ("jg_gen_joker_gem.jpg", 256),
    "booster_hammer": ("jg_gen_hammer.jpg", 256),
    "booster_shuffle": ("jg_gen_shuffle.jpg", 256),
    "booster_moves": ("jg_gen_moves.jpg", 256),
    "upgrade_magnet": ("jg_gen_magnet.jpg", 256),
    "upgrade_crown": ("jg_gen_crown.jpg", 256),
    "icon_star": ("jg_gen_star.jpg", 192),
    "icon_lock": ("jg_gen_lock.jpg", 192),
    "level_button": ("jg_gen_level_button.jpg", 256),
}


def write_json(path: Path, data):
    path.write_text(json.dumps(data, indent=2))


def save_imageset(name: str, img: Image.Image):
    iset = XCASSETS / f"{name}.imageset"
    iset.mkdir(parents=True, exist_ok=True)
    img.save(iset / f"{name}.png", "PNG", optimize=True)
    write_json(iset / "Contents.json", {
        "images": [{"filename": f"{name}.png", "idiom": "universal"}],
        "info": {"author": "xcode", "version": 1},
    })


def save_app_icon(img: Image.Image):
    iset = XCASSETS / "AppIcon.appiconset"
    iset.mkdir(parents=True, exist_ok=True)
    img.convert("RGB").resize((1024, 1024), Image.LANCZOS).save(iset / "AppIcon.png", "PNG")
    write_json(iset / "Contents.json", {
        "images": [{"filename": "AppIcon.png", "idiom": "universal", "platform": "ios", "size": "1024x1024"}],
        "info": {"author": "xcode", "version": 1},
    })


def components(img: Image.Image, scale: int = 4, min_px: int = 40, gap: int = 3):
    """Bounding boxes of opaque blobs (computed on a downscaled alpha mask), merged when close."""
    alpha = np.asarray(img.getchannel("A").resize((img.width // scale, img.height // scale)))
    mask = alpha > 40
    h, w = mask.shape
    seen = np.zeros_like(mask)
    boxes = []
    for y in range(h):
        for x in range(w):
            if not mask[y, x] or seen[y, x]:
                continue
            q = deque([(y, x)])
            seen[y, x] = True
            x0 = x1 = x
            y0 = y1 = y
            n = 0
            while q:
                cy, cx = q.popleft()
                n += 1
                x0, x1, y0, y1 = min(x0, cx), max(x1, cx), min(y0, cy), max(y1, cy)
                for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                    if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        q.append((ny, nx))
            if n >= min_px:
                boxes.append([x0, y0, x1, y1])
    merged = True
    while merged:
        merged = False
        for i in range(len(boxes)):
            for j in range(i + 1, len(boxes)):
                a, b = boxes[i], boxes[j]
                if a[0] - gap <= b[2] and b[0] - gap <= a[2] and a[1] - gap <= b[3] and b[1] - gap <= a[3]:
                    boxes[i] = [min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3])]
                    boxes.pop(j)
                    merged = True
                    break
            if merged:
                break
    pad = 2
    out = [(max(0, (b[0] - pad) * scale), max(0, (b[1] - pad) * scale),
            min(img.width, (b[2] + 1 + pad) * scale), min(img.height, (b[3] + 1 + pad) * scale)) for b in boxes]
    return out


def reading_order(boxes, row_tol):
    boxes = sorted(boxes, key=lambda b: b[1])
    rows, current = [], []
    for b in boxes:
        if current and abs(b[1] - current[0][1]) > row_tol:
            rows.append(current)
            current = []
        current.append(b)
    if current:
        rows.append(current)
    return [b for row in rows for b in sorted(row, key=lambda b: b[0])]


def key_green(img: Image.Image) -> Image.Image:
    a = np.asarray(img.convert("RGB")).astype(np.float32)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    spill = g - np.maximum(r, b)
    border = np.concatenate([spill[0], spill[-1], spill[:, 0], spill[:, -1]])
    bg = float(np.median(border))
    lo, hi = 0.12 * bg, 0.62 * bg
    alpha = 1.0 - np.clip((spill - lo) / max(hi - lo, 1.0), 0.0, 1.0)
    g = np.where(spill > 0, np.maximum(r, b), g)
    out = np.dstack([r, g, b, alpha * 255.0]).clip(0, 255).astype(np.uint8)
    return Image.fromarray(out)


def crop_square(img: Image.Image, size: int) -> Image.Image:
    alpha = np.asarray(img.getchannel("A"))
    ys, xs = np.where(alpha > 24)
    cropped = img.crop((xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))
    side = int(max(cropped.width, cropped.height) * 1.04)
    canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    canvas.paste(cropped, ((side - cropped.width) // 2, (side - cropped.height) // 2))
    return canvas.resize((size, size), Image.LANCZOS)


def fit(img: Image.Image, long_side: int) -> Image.Image:
    scale = long_side / max(img.size)
    if scale < 1:
        img = img.resize((int(img.width * scale), int(img.height * scale)), Image.LANCZOS)
    return img


def main():
    if len(sys.argv) > 1:
        GEN.mkdir(parents=True, exist_ok=True)
        for f in Path(sys.argv[1]).glob("jg_gen_*.jpg"):
            shutil.copy2(f, GEN / f.name)

    if XCASSETS.exists():
        shutil.rmtree(XCASSETS)
    XCASSETS.mkdir(parents=True)
    write_json(XCASSETS / "Contents.json", {"info": {"author": "xcode", "version": 1}})

    add = SRC / "Joker_Gems_additional_assets"
    play = SRC / "Joker_Gems_gameplay_assets"

    save_app_icon(Image.open(add / "Icon.webp"))
    save_imageset("game_logo", Image.open(add / "Game_Name.webp").convert("RGBA"))
    save_imageset("loading_vertical", fit(Image.open(add / "Vertical_Loading_Screen.webp").convert("RGB"), 1600))
    save_imageset("loading_horizontal", fit(Image.open(add / "Horizontal_Loading_Screen.webp").convert("RGB"), 1600))
    save_imageset("bg_game_vertical", fit(Image.open(play / "game_background.webp").convert("RGB"), 1600))
    save_imageset("bg_game_horizontal", fit(Image.open(GEN / "jg_gen_bg_game_h.jpg").convert("RGB"), 1600))
    save_imageset("coin", Image.open(play / "coin_asset.webp").convert("RGBA"))
    save_imageset("pill_frame", Image.open(play / "coin_button_asset.webp").convert("RGBA"))

    for i, gem in enumerate(GEMS):
        save_imageset(f"gem_{i}", Image.open(play / f"game_asset_{i + 1}_{gem}.webp").convert("RGBA"))

    buttons = Image.open(play / "game_buttons.webp").convert("RGBA")
    boxes = reading_order(components(buttons), row_tol=60)
    if len(boxes) != len(BUTTON_NAMES):
        raise SystemExit(f"expected {len(BUTTON_NAMES)} buttons, found {len(boxes)}: {boxes}")
    for name, box in zip(BUTTON_NAMES, boxes):
        save_imageset(name, buttons.crop(box))

    banners = Image.open(play / "game_over_texts.webp").convert("RGBA")
    rows = (np.asarray(banners.getchannel("A")) > 40).sum(axis=1)
    lo, hi = int(banners.height * 0.35), int(banners.height * 0.65)
    split = lo + int(np.argmin(rows[lo:hi]))
    for name, part in (("banner_defeat", banners.crop((0, 0, banners.width, split))),
                       ("banner_success", banners.crop((0, split, banners.width, banners.height)))):
        save_imageset(name, part.crop(part.getbbox()))

    for name, (src, size) in KEYED.items():
        save_imageset(name, crop_square(key_green(Image.open(GEN / src)), size))

    print("assets:", len(list(XCASSETS.glob("*.imageset"))), "imagesets")


if __name__ == "__main__":
    main()
