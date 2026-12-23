#!/usr/bin/env python3
"""Build assets/tern-wingman-launch.gif (the README hero animation).

Usage:
    python scripts/launch-gif.py [--out assets/tern-wingman-launch.gif] [--fonts DIR]

Needs Pillow (`pip install pillow`). The first run downloads the two OFL fonts
the animation is drawn with (Poppins and JetBrains Mono) into a cache folder;
pass --fonts DIR to keep them elsewhere. The version shown in the header is
read from plugin/plugin.toml, so rebuild the GIF when the version changes.
"""
from __future__ import annotations

import argparse
import math
import os
import sys
import urllib.request
from functools import lru_cache
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
W = H = 720
FPS = 20
FRAMES = 300
DURATION = FRAMES / FPS
LEFT, RIGHT = 38, 682
INK_W = RIGHT - LEFT

# Flat palette, sampled once into a shared palette for every frame.
BG = (11, 11, 16)
GRID = (21, 20, 29)
PANEL = (16, 15, 24)
BORDER = (42, 40, 58)
BORDER_ACCENT = (77, 68, 114)
TEXT = (242, 241, 246)
SOFT = (214, 211, 223)
MUTED = (139, 136, 152)
DIM = (86, 83, 100)
ACCENT = (185, 162, 255)
ACCENT_LIGHT = (208, 194, 255)
GOLD = (240, 201, 122)
GREEN = (143, 227, 192)
PINK = (232, 160, 188)

FONT_FILES = {
    "bold": "Poppins-Bold.ttf",
    "semibold": "Poppins-SemiBold.ttf",
    "regular": "Poppins-Regular.ttf",
    "mono": "JetBrainsMono-Regular.ttf",
    "mono_m": "JetBrainsMono-Medium.ttf",
    "mono_b": "JetBrainsMono-Bold.ttf",
}
FONT_URLS = {
    "Poppins-Bold.ttf": "https://raw.githubusercontent.com/google/fonts/main/ofl/poppins/Poppins-Bold.ttf",
    "Poppins-SemiBold.ttf": "https://raw.githubusercontent.com/google/fonts/main/ofl/poppins/Poppins-SemiBold.ttf",
    "Poppins-Regular.ttf": "https://raw.githubusercontent.com/google/fonts/main/ofl/poppins/Poppins-Regular.ttf",
    "JetBrainsMono-Regular.ttf": "https://raw.githubusercontent.com/JetBrains/JetBrainsMono/master/fonts/ttf/JetBrainsMono-Regular.ttf",
    "JetBrainsMono-Medium.ttf": "https://raw.githubusercontent.com/JetBrains/JetBrainsMono/master/fonts/ttf/JetBrainsMono-Medium.ttf",
    "JetBrainsMono-Bold.ttf": "https://raw.githubusercontent.com/JetBrains/JetBrainsMono/master/fonts/ttf/JetBrainsMono-Bold.ttf",
}
SYSTEM_FALLBACK = {
    "bold": ["segoeuib.ttf", "arialbd.ttf", "DejaVuSans-Bold.ttf", "LiberationSans-Bold.ttf"],
    "semibold": ["segoeuib.ttf", "arialbd.ttf", "DejaVuSans-Bold.ttf", "LiberationSans-Bold.ttf"],
    "regular": ["segoeui.ttf", "arial.ttf", "DejaVuSans.ttf", "LiberationSans-Regular.ttf"],
    "mono": ["consola.ttf", "DejaVuSansMono.ttf", "LiberationMono-Regular.ttf"],
    "mono_m": ["consolab.ttf", "DejaVuSansMono-Bold.ttf", "LiberationMono-Bold.ttf"],
    "mono_b": ["consolab.ttf", "DejaVuSansMono-Bold.ttf", "LiberationMono-Bold.ttf"],
}
FONT_PATHS: dict[str, str] = {}
FONT_CACHE: dict[tuple[str, int], ImageFont.FreeTypeFont] = {}


def read_version() -> str:
    text = (ROOT / "plugin" / "plugin.toml").read_text(encoding="utf-8")
    for line in text.splitlines():
        if line.startswith("version") and "=" in line:
            return line.split("=", 1)[1].strip().strip('"')
    return "0.0.0"


VERSION = read_version()


def default_font_dir() -> Path:
    cache = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache"))
    return cache / "tern-wingman" / "launch-gif-fonts"


def setup_fonts(font_dir: Path) -> None:
    font_dir.mkdir(parents=True, exist_ok=True)
    missing = [name for name in FONT_FILES.values() if not (font_dir / name).exists()]
    if missing:
        for name in missing:
            try:
                print(f"downloading {name}", file=sys.stderr)
                urllib.request.urlretrieve(FONT_URLS[name], font_dir / name)
            except Exception as exc:  # offline fallback below
                print(f"could not download {name}: {exc}", file=sys.stderr)
    for family, name in FONT_FILES.items():
        candidate = font_dir / name
        if candidate.exists():
            FONT_PATHS[family] = str(candidate)
    if len(FONT_PATHS) == len(FONT_FILES):
        return
    # Fall back to system fonts so the script still runs offline.
    roots = [Path("C:/Windows/Fonts"), Path("/usr/share/fonts"), Path("/usr/local/share/fonts"), Path("/Library/Fonts")]
    found = {p.name.lower(): p for root in roots if root.exists() for p in root.rglob("*.ttf")}
    for family, names in SYSTEM_FALLBACK.items():
        if family in FONT_PATHS:
            continue
        for name in names:
            if name.lower() in found:
                FONT_PATHS[family] = str(found[name.lower()])
                break
    missing_families = [f for f in FONT_FILES if f not in FONT_PATHS]
    if missing_families:
        raise SystemExit(f"missing fonts {missing_families}: pass --fonts DIR or install them")


def get_font(family: str, size: int) -> ImageFont.FreeTypeFont:
    key = (family, int(size))
    font = FONT_CACHE.get(key)
    if font is None:
        font = ImageFont.truetype(FONT_PATHS[family], int(size))
        FONT_CACHE[key] = font
    return font


@lru_cache(maxsize=None)
def fit_size(text: str, family: str, max_w: int, start: int, min_size: int = 14) -> int:
    size = start
    while size > min_size and get_font(family, size).getlength(text) > max_w:
        size -= 1
    return size


def clamp(x: float, lo: float = 0.0, hi: float = 1.0) -> float:
    return lo if x < lo else hi if x > hi else x


def smooth(x: float) -> float:
    x = clamp(x)
    return x * x * (3 - 2 * x)


def ease_out(x: float) -> float:
    x = clamp(x)
    return 1 - (1 - x) ** 3


def appear(t: float, start: float, dur: float = 0.35) -> float:
    return ease_out((t - start) / dur) if t > start else 0.0


def lerp(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    t = clamp(t)
    return (round(a[0] + (b[0] - a[0]) * t), round(a[1] + (b[1] - a[1]) * t), round(a[2] + (b[2] - a[2]) * t))


def fade(base: tuple[int, int, int], color: tuple[int, int, int], a: float) -> tuple[int, int, int]:
    return lerp(base, color, a)


def put(draw: ImageDraw.ImageDraw, x: float, y: float, text: str, family: str, size: int,
        fill: tuple[int, int, int], align: str = "left") -> float:
    """Draw text with its ink box's top-left at (x, y); returns ink width."""
    font = get_font(family, size)
    bbox = font.getbbox(text, anchor="ls")
    w = bbox[2] - bbox[0]
    if align == "center":
        x = (W - w) / 2
    elif align == "right":
        x = x - w
    draw.text((x - bbox[0], y - bbox[1]), text, font=font, fill=fill, anchor="ls")
    return w


def put_spans(draw: ImageDraw.ImageDraw, x: float, y: float, spans: list[tuple[str, tuple[int, int, int]]],
              family: str, size: int, align: str = "left") -> float:
    font = get_font(family, size)
    full = "".join(s for s, _ in spans)
    total = font.getlength(full)
    if align == "center":
        x = (W - total) / 2
    elif align == "right":
        x = x - total
    bbox = font.getbbox(full, anchor="ls")
    baseline = y - bbox[1]
    cur = x
    for text, fill in spans:
        draw.text((cur, baseline), text, font=font, fill=fill, anchor="ls")
        cur += font.getlength(text)
    return total


def put_spans_baseline(draw: ImageDraw.ImageDraw, x: float, baseline: float,
                       spans: list[tuple[str, tuple[int, int, int]]], family: str, size: int,
                       align: str = "left") -> float:
    font = get_font(family, size)
    full = "".join(s for s, _ in spans)
    total = font.getlength(full)
    if align == "center":
        x = (W - total) / 2
    elif align == "right":
        x = x - total
    cur = x
    for text, fill in spans:
        draw.text((cur, baseline), text, font=font, fill=fill, anchor="ls")
        cur += font.getlength(text)
    return total


def put_spaced(draw: ImageDraw.ImageDraw, x: float, y: float, text: str, family: str, size: int,
               fill: tuple[int, int, int], tracking: float, align: str = "left") -> float:
    font = get_font(family, size)
    advances = [font.getlength(ch) for ch in text]
    total = sum(advances) + tracking * max(0, len(text) - 1)
    if align == "center":
        x = (W - total) / 2
    elif align == "right":
        x = x - total
    bbox = font.getbbox("H", anchor="ls")
    baseline = y - bbox[1]
    cur = x
    for ch, adv in zip(text, advances):
        draw.text((cur, baseline), ch, font=font, fill=fill, anchor="ls")
        cur += adv + tracking
    return total


def rrect(draw: ImageDraw.ImageDraw, x0: float, y0: float, x1: float, y1: float, radius: float,
          fill: tuple[int, int, int], outline: tuple[int, int, int] | None = None, width: int = 1) -> None:
    draw.rounded_rectangle([round(x0), round(y0), round(x1), round(y1)], radius=radius, fill=fill,
                           outline=outline, width=width)


def draw_check(draw: ImageDraw.ImageDraw, cx: float, cy: float, color: tuple[int, int, int], r: float = 6.0) -> None:
    draw.line([(cx - r * 0.85, cy), (cx - r * 0.2, cy + r * 0.6), (cx + r * 0.9, cy - r * 0.65)],
              fill=color, width=2, joint="curve")


def draw_chevron(draw: ImageDraw.ImageDraw, cx: float, cy: float, color: tuple[int, int, int], size: float = 5.0) -> None:
    draw.line([(cx - size * 0.45, cy - size), (cx + size * 0.5, cy), (cx - size * 0.45, cy + size)],
              fill=color, width=2, joint="curve")


def draw_icon(draw: ImageDraw.ImageDraw, kind: str, cx: float, cy: float, color: tuple[int, int, int], r: float = 4.5) -> None:
    if kind in ("worker", "todo_wait"):
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
    elif kind == "reviewer":
        draw.polygon([(cx, cy - r - 1), (cx + r + 1, cy), (cx, cy + r + 1), (cx - r - 1, cy)], fill=color)
    elif kind == "todo":
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], outline=color, width=1)
    elif kind == "asks":
        draw.text((cx, cy - 1), "?", font=get_font("mono_b", 12), fill=color, anchor="mm")
    else:
        draw.polygon([(cx, cy - r - 1), (cx + r + 1, cy), (cx, cy + r + 1), (cx - r - 1, cy)], fill=color)


def draw_branch(draw: ImageDraw.ImageDraw, x: float, y: float, color: tuple[int, int, int]) -> None:
    draw.line([(x, y), (x, y + 10)], fill=color, width=1)
    draw.line([(x, y + 10), (x + 5, y + 10)], fill=color, width=1)
    draw.ellipse([x - 2, y - 2, x + 2, y + 2], fill=color)


def background() -> Image.Image:
    im = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(im)
    for x in range(0, W + 1, 40):
        d.line([(x, 0), (x, H)], fill=GRID, width=1)
    for y in range(0, H + 1, 40):
        d.line([(0, y), (W, y)], fill=GRID, width=1)
    return im


BG_IMG = background()


def draw_header(im: Image.Image) -> None:
    d = ImageDraw.Draw(im)
    put(d, LEFT, 32, "tern-wingman", "bold", 22, TEXT)
    put(d, RIGHT, 37, f"v{VERSION}", "mono", 15, MUTED, align="right")


# --------------------------------------------------------------------------- scene 1
CHIP_TEXT_SIZE = 15
CHIP_META_SIZE = 14


@lru_cache(maxsize=None)
def chip_size(id_: str, title: str, meta: str) -> tuple[int, int]:
    f1, f2 = get_font("mono_m", CHIP_TEXT_SIZE), get_font("mono", CHIP_META_SIZE)
    l1 = 18 + f1.getlength(id_) + 8 + f1.getlength(title)
    l2 = 18 + f2.getlength(meta)
    return int(max(l1, l2)) + 30, 66


def draw_chip(draw: ImageDraw.ImageDraw, x: float, y: float, id_: str, title: str, meta: str,
              kind: str, color: tuple[int, int, int], a: float, right: bool = False) -> None:
    if a <= 0:
        return
    w, h = chip_size(id_, title, meta)
    if right:
        x = RIGHT - w
    y = round(y + (1 - a) * 12)
    rrect(draw, x, y, x + w, y + h, 7, fade(BG, PANEL, a), fade(BG, BORDER, a))
    icon_cx, icon_cy = x + 23, y + 21
    draw_icon(draw, kind, icon_cx, icon_cy, fade(BG, color, a), 4.5)
    tx = x + 32
    f1 = get_font("mono_m", CHIP_TEXT_SIZE)
    put(draw, tx, y + 14, id_, "mono_m", CHIP_TEXT_SIZE, fade(BG, MUTED, a))
    put(draw, tx + f1.getlength(id_) + 8, y + 14, title, "mono_m", CHIP_TEXT_SIZE, fade(BG, TEXT, a))
    put(draw, tx, y + 38, meta, "mono", CHIP_META_SIZE, fade(BG, color, a))


def scene_hook(t: float) -> Image.Image:
    im = BG_IMG.copy()
    d = ImageDraw.Draw(im)

    size = fit_size("micromanaging", "bold", INK_W, 110)
    step = round(size * 0.90)
    lines = [("Stop", TEXT), ("micromanaging", ACCENT), ("agents.", TEXT)]
    # center the ink block around y = 324
    boxes = [get_font("bold", size).getbbox(s, anchor="ls") for s, _ in lines]
    top = boxes[0][1]
    bottom = 2 * step + boxes[2][3]
    baseline1 = round(324 - (top + bottom) / 2)
    for i, (text, color) in enumerate(lines):
        a = appear(t, 0.02 + i * 0.07, 0.42)
        if a <= 0:
            continue
        baseline = baseline1 + i * step + round((1 - a) * 16)
        put_spans_baseline(d, 0, baseline, [(text, fade(BG, color, a))], "bold", size, align="center")

    # tagline
    a = appear(t, 0.5, 0.5)
    if a > 0:
        put_spaced(d, 0, 486 + (1 - a) * 8, "TALK TO ONE COORDINATOR INSTEAD", "mono", 14,
                   fade(BG, MUTED, a), 3.0, align="center")

    chips = [
        (0.48, LEFT, 104, "TW-3", "Fix probe label", "worker · omp", "worker", GOLD, False),
        (0.62, 0, 128, "TW-4", "S21 step buttons", "reviewer · omp", "reviewer", GREEN, True),
        (0.76, LEFT, 540, "TW-6", "Docs link check", "to do", "todo", MUTED, False),
        (0.9, 0, 552, "TW-5", "No-probe legend", "worker · omp", "worker", GOLD, True),
        (1.04, 66, 612, "TW-7", "Marker line width", "asks you · omp", "asks", PINK, False),
        (1.18, 0, 620, "TW-2", "Library badge labels", "ready to approve", "reviewer", GREEN, True),
    ]
    for start, x, y, id_, title, meta, kind, color, right in chips:
        a = appear(t, start, 0.35)
        if a <= 0:
            continue
        drift = round(2.5 * math.sin(t * 1.5 + start * 5.0))
        draw_chip(d, x, y + drift, id_, title, meta, kind, color, a, right)
    return im


# --------------------------------------------------------------------------- scene 2
def scene_coordinator(t: float) -> Image.Image:
    im = BG_IMG.copy()
    d = ImageDraw.Draw(im)

    size = fit_size("Coordinator.", "bold", INK_W, 80)
    a1, a2 = appear(t, 0.0, 0.4), appear(t, 0.07, 0.4)
    if a1 > 0:
        put(d, LEFT, 88 + (1 - a1) * 14, "Talk to one", "bold", size, fade(BG, TEXT, a1))
    if a2 > 0:
        put(d, LEFT, 88 + round(size * 0.94) + (1 - a2) * 14, "Coordinator.", "bold", size, fade(BG, ACCENT, a2))

    px, py, pw, ph = LEFT, 270, INK_W, 392
    pa = appear(t, 0.18, 0.4)
    if pa > 0:
        rrect(d, px, py, px + pw, py + ph, 6, fade(BG, PANEL, pa), fade(BG, BORDER_ACCENT, pa))
        label = " Coordinator "
        lw = get_font("mono", 15).getlength(label)
        if pa > 0.35:
            d.rectangle([px + 16, py - 10, round(px + 16 + lw), py + 10], fill=BG)
            put(d, px + 20, py - 8, label, "mono", 15, fade(BG, ACCENT_LIGHT, pa))

    typed = "Fix probe labels and S21 buttons"
    t_enter = 1.80
    typed_n = int(clamp((t - 0.55) / 1.2) * len(typed))
    shown = typed[:typed_n]

    ia = appear(t, 0.35, 0.35)
    if ia > 0:
        draw_chevron(d, 62, 316, fade(BG, ACCENT, ia), 5)
        if shown:
            put(d, 86, 306, shown, "mono", 17, fade(BG, TEXT, ia))
        tw = get_font("mono", 17).getlength(shown)
        if t < t_enter and int(t * 4) % 2 == 0:
            d.rectangle([round(86 + tw + 3), 301, round(86 + tw + 11), 324], fill=fade(BG, ACCENT, ia))

        if t >= t_enter:
            line_a = appear(t, t_enter, 0.25)
            d.line([(px + 22, 362), (px + pw - 22, 362)], fill=fade(BG, (35, 33, 48), line_a), width=1)
            ha = appear(t, t_enter + 0.05, 0.3)
            if ha > 0:
                put(d, px + 24, 386 + (1 - ha) * 6, "3 tasks added to the board:", "mono", 14, fade(BG, MUTED, ha))
            rows = [
                ("TW-3", "Fix probe label", "worker · omp", GOLD, "worker"),
                ("TW-4", "S21 step buttons", "worker · omp", GOLD, "worker"),
                ("TW-5", "No-probe legend", "worker · omp", GOLD, "worker"),
            ]
            f15 = get_font("mono", 15)
            for i, (id_, title, meta, color, kind) in enumerate(rows):
                ra = appear(t, t_enter + 0.14 + i * 0.13, 0.3)
                if ra <= 0:
                    continue
                ry = 424 + i * 44 + (1 - ra) * 8
                draw_icon(d, kind, 66, ry + 7, fade(BG, color, ra), 4.5)
                put(d, 84, ry, id_, "mono", 15, fade(BG, MUTED, ra))
                put(d, 84 + f15.getlength(id_) + 10, ry, title, "mono_m", 15, fade(BG, TEXT, ra))
                put(d, px + pw - 24, ry, meta, "mono", 13, fade(BG, color, ra), align="right")
    return im


# --------------------------------------------------------------------------- scene 3
def scene_workers(t: float) -> Image.Image:
    im = BG_IMG.copy()
    d = ImageDraw.Draw(im)

    size = fit_size("Reviewers check.", "bold", INK_W, 72)
    a1, a2 = appear(t, 0.0, 0.4), appear(t, 0.07, 0.4)
    if a1 > 0:
        put(d, LEFT, 88 + (1 - a1) * 14, "Workers build.", "bold", size, fade(BG, TEXT, a1))
    if a2 > 0:
        put(d, LEFT, 88 + round(size * 0.94) + (1 - a2) * 14, "Reviewers check.", "bold", size, fade(BG, ACCENT, a2))

    pills = ["own worktree", "own Tern tab", "second-agent review"]
    px_ = LEFT
    for i, text in enumerate(pills):
        pa = appear(t, 0.18 + i * 0.07, 0.3)
        pw = round(get_font("mono", 13).getlength(text)) + 34
        if pa > 0:
            y = 222 + (1 - pa) * 8
            rrect(d, px_, y, px_ + pw, y + 34, 4, fade(BG, PANEL, pa), fade(BG, BORDER, pa))
            put(d, px_ + 17, y + 10, text, "mono", 13, fade(BG, MUTED, pa))
        px_ += pw + 10

    cards = [
        ("TW-3", "Fix probe label", "tw/3-fix-probe-label", "Checking unresolved input path", "worker", None, 26, 44),
        ("TW-4", "S21 step buttons", "tw/4-s21-step-buttons", "Reviewer checking +/- clicks", "reviewer", "R#1", None, None),
        ("TW-5", "No-probe legend", "tw/5-no-probe-legend", "Updating legend fallback", "worker", None, 64, 84),
    ]
    f15, f14 = get_font("mono_m", 15), get_font("mono", 14)
    for i, (id_, title, branch, status, role, rev, pct0, pct1) in enumerate(cards):
        ca = appear(t, 0.32 + i * 0.14, 0.35)
        if ca <= 0:
            continue
        y = 270 + i * 122 + (1 - ca) * 14
        rrect(d, LEFT, y, RIGHT, y + 114, 5, fade(BG, PANEL, ca), fade(BG, BORDER, ca))
        ia = smooth((ca - 0.15) / 0.85)
        if ia <= 0:
            continue
        put(d, LEFT + 18, y + 15, id_, "mono", 15, fade(PANEL, MUTED, ia))
        put(d, LEFT + 18 + f15.getlength(id_) + 10, y + 15, title, "mono_m", 15, fade(PANEL, TEXT, ia))
        if role == "worker":
            pct = round(pct0 + (pct1 - pct0) * smooth(t / 3.2))
            meta, color, kind = f"worker · omp · {pct}%", GOLD, "worker"
        else:
            dots = "." * (int(t * 2.0) % 4)
            meta, color, kind = f"reviewer · omp · {rev}", GREEN, "reviewer"
            status = "Reviewer checking +/- clicks" + dots
        meta_w = f14.getlength(meta)
        draw_icon(d, kind, RIGHT - 20 - meta_w - 14, y + 22, fade(PANEL, color, ia), 4.5)
        put(d, RIGHT - 20, y + 15, meta, "mono", 14, fade(PANEL, color, ia), align="right")
        draw_branch(d, LEFT + 20, y + 55, fade(PANEL, MUTED, ia))
        put(d, LEFT + 34, y + 50, branch, "mono", 14, fade(PANEL, MUTED, ia))
        put(d, LEFT + 18, y + 80, status, "mono", 14, fade(PANEL, SOFT, ia))

    ca = appear(t, 0.65, 0.4)
    if ca > 0:
        put(d, 0, 654 + (1 - ca) * 6, "Every task gets omp in its own Tern tab and worktree.", "mono", 13,
            fade(BG, MUTED, ca), align="center")
    return im


# --------------------------------------------------------------------------- scene 4
def scene_board(t: float) -> Image.Image:
    im = BG_IMG.copy()
    d = ImageDraw.Draw(im)

    size = fit_size("You only say yes.", "bold", INK_W, 74)
    a = appear(t, 0.0, 0.4)
    if a > 0:
        put_spans(d, LEFT, 86 + (1 - a) * 14,
                  [("You only ", fade(BG, TEXT, a)), ("say yes.", fade(BG, ACCENT, a))], "bold", size)
    merged = t >= 1.95
    px, py, pw, ph = LEFT, 176, INK_W, 344
    pa = appear(t, 0.12, 0.4)
    if pa > 0:
        rrect(d, px, py, px + pw, py + ph, 6, fade(BG, PANEL, pa), fade(BG, BORDER, pa))
        ready_meta = "merged · PR #4" if merged else "PR #4 · check passed"
        ready_color = MUTED if merged else GREEN
        ready_title = MUTED if merged else TEXT
        rows = [
            ("needs you", "TW-7", "Marker line width", "asks you · omp", PINK, "asks"),
            ("ready to approve", "TW-3", "Fix probe label", ready_meta, ready_color, "reviewer"),
            ("working", "TW-4", "S21 step buttons", "reviewer · R#1", GOLD, "worker"),
            ("to do", "TW-6", "Docs link check", "waiting", MUTED, "todo"),
            ("done", "TW-2", "Library badge labels", "merged · PR #2", MUTED, "reviewer"),
        ]
        f15 = get_font("mono", 15)
        for i, (group, id_, title, meta, color, kind) in enumerate(rows):
            ga = appear(t, 0.22 + i * 0.06, 0.3)
            if ga <= 0:
                continue
            gy = py + 16 + i * 64 + (1 - ga) * 8
            put_spaced(d, px + 22, gy, f"{group.upper()} · 1", "mono", 11, fade(BG, DIM, ga), 1.2)
            ry = gy + 23
            if group == "ready to approve":
                # highlight the row waiting for the user's yes
                hl = 0.55 + 0.25 * (0.5 + 0.5 * math.sin(t * 3.0))
                if merged:
                    hl = 0.0
                if hl > 0:
                    rrect(d, px + 12, ry - 6, px + pw - 12, ry + 21, 4, fade(PANEL, (25, 23, 38), hl * ga))
            is_ready = group == "ready to approve"
            id_color = fade(PANEL, MUTED if not is_ready else SOFT, ga)
            title_color = fade(PANEL, ready_title if is_ready else TEXT, ga)
            draw_icon(d, kind, px + 28, ry + 7, fade(PANEL, color, ga), 4.5)
            put(d, px + 44, ry, id_, "mono", 15, id_color)
            put(d, px + 44 + f15.getlength(id_) + 10, ry, title, "mono_m", 15, title_color)
            put(d, px + pw - 22, ry, meta, "mono", 13, fade(PANEL, color, ga), align="right")

    # merge confirmation
    qa = appear(t, 0.9, 0.4)
    if qa > 0:
        bx0, by0, bx1, by1 = LEFT, 540, RIGHT, 616
        border = fade(BG, (52, 96, 84), appear(t, 1.95, 0.35)) if merged else fade(BG, BORDER, qa)
        rrect(d, bx0, by0, bx1, by1, 6, fade(BG, PANEL, qa), border)
        line1_col = fade(BG, TEXT if not merged else MUTED, qa)
        put(d, bx0 + 20, by0 + 16, "Merge TW-3 Fix probe label (PR #4) into main?", "mono", 14, line1_col)
        put(d, bx1 - 20, by0 + 17, "[y/N]", "mono", 13, fade(BG, MUTED, qa), align="right")

        cy = by0 + 45
        if t < 1.74:
            # waiting for an answer: chevron + blinking cursor
            draw_chevron(d, bx0 + 28, cy + 7, fade(BG, ACCENT, qa), 4.5)
            if int(t * 4) % 2 == 0:
                d.rectangle([round(bx0 + 44), cy, round(bx0 + 52), cy + 18], fill=fade(BG, ACCENT, qa))
        elif not merged:
            draw_chevron(d, bx0 + 28, cy + 7, fade(BG, ACCENT, qa), 4.5)
            put(d, bx0 + 44, cy, "y", "mono", 15, TEXT)
        else:
            ma = appear(t, 1.95, 0.3)
            draw_check(d, bx0 + 28, cy + 7, fade(BG, GREEN, ma), 5)
            put(d, bx0 + 44, cy, "Merged into main", "mono", 15, fade(BG, GREEN, ma))

    ca = appear(t, 0.35, 0.4)
    if ca > 0:
        put(d, 0, 642 + (1 - ca) * 6, "Nothing merges unseen. Passing work waits for your Ctrl+L.", "mono", 13,
            fade(BG, MUTED, ca), align="center")
    return im


# --------------------------------------------------------------------------- scene 5
def scene_outro(t: float) -> Image.Image:
    im = BG_IMG.copy()
    d = ImageDraw.Draw(im)

    size = fit_size("Wingman.", "bold", INK_W, 140)
    step = round(size * 0.90)
    font = get_font("bold", size)
    b1 = font.getbbox("Tern", anchor="ls")
    top = 222
    baseline1 = round(top - b1[1])
    baseline2 = baseline1 + step
    for i, (text, color, start) in enumerate([("Tern", TEXT, 0.04), ("Wingman.", ACCENT, 0.12)]):
        aa = appear(t, start, 0.45)
        if aa <= 0:
            continue
        dy = (1 - aa) * 18
        put_spans_baseline(d, LEFT, (baseline1 if i == 0 else baseline2) + dy,
                           [(text, fade(BG, color, aa))], "bold", size)

    sa = appear(t, 0.20, 0.4)
    if sa > 0:
        subtitle = "A work board for omp agents, inside Tern"
        ssize = fit_size(subtitle, "semibold", INK_W, 24)
        put(d, LEFT, 482 + (1 - sa) * 8, subtitle, "semibold", ssize, fade(BG, SOFT, sa))

    ca = appear(t, 0.42, 0.35)
    if ca > 0:
        put(d, LEFT, 548 + (1 - ca) * 6, "unpack the release, then", "mono", 13, fade(BG, MUTED, ca))
    cmd_a = appear(t, 0.5, 0.4)
    if cmd_a > 0:
        put_spans(d, LEFT, 576 + (1 - cmd_a) * 6,
                  [("$ ", fade(BG, ACCENT, cmd_a)), ("tern-wingman install", fade(BG, TEXT, cmd_a))], "mono_m", 21)
    la = appear(t, 0.58, 0.4)
    if la > 0:
        put(d, LEFT, 616 + (1 - la) * 6, "github.com/striderZA/tern-wingman/releases", "mono", 12,
            fade(BG, DIM, la))
    fa = appear(t, 0.66, 0.4)
    if fa > 0:
        put(d, LEFT, 660 + (1 - fa) * 6, "free · MIT · runs on your machine · Tern 1.0.1+ · omp", "mono", 12,
            fade(BG, MUTED, fa))
    return im


SCENES = [
    (0.0, 3.0, scene_hook),
    (3.0, 6.0, scene_coordinator),
    (6.0, 9.5, scene_workers),
    (9.5, 12.5, scene_board),
    (12.5, 15.0, scene_outro),
]


def render_frame(n: int) -> Image.Image:
    t = n / FPS
    idx = len(SCENES) - 1
    for i, (start, end, _) in enumerate(SCENES):
        if t < end:
            idx = i
            break
    start, end, fn = SCENES[idx]
    frame = fn(t - start)
    if idx > 0 and t - start < 0.3:
        pstart, pend, pfn = SCENES[idx - 1]
        prev = pfn(pend - pstart)
        frame = Image.blend(prev, frame, smooth((t - start) / 0.3))
    draw_header(frame)
    return frame


def main() -> int:
    ap = argparse.ArgumentParser(description="Build the Tern Wingman README animation GIF")
    ap.add_argument("--out", default=str(ROOT / "assets" / "tern-wingman-launch.gif"))
    ap.add_argument("--fonts", default=str(default_font_dir()))
    args = ap.parse_args()

    setup_fonts(Path(args.fonts))

    # A shared 192-colour palette sampled from every scene keeps the GIF small
    # and stops colours flickering between frames.
    samples = [SCENES[i][2]((SCENES[i][1] - SCENES[i][0]) * 0.8) for i in range(len(SCENES))]
    for sample in samples:
        draw_header(sample)
    strip = Image.new("RGB", (W, H * len(samples)))
    for i, sample in enumerate(samples):
        strip.paste(sample, (0, i * H))
    palette = strip.quantize(colors=192, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)

    frames = []
    for n in range(FRAMES):
        frame = render_frame(n)
        frames.append(frame.quantize(palette=palette, dither=Image.Dither.NONE))

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=1000 // FPS, loop=0,
                   optimize=True, disposal=1)
    print(f"wrote {out} ({out.stat().st_size / 1024 / 1024:.2f} MiB, {len(frames)} frames, {W}x{H}, {DURATION:.0f}s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
