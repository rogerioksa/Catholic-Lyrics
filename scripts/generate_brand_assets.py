#!/usr/bin/env python3
"""Generate the Catholic Lyrics logo, application icon, and favicon files."""

from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "brand"
NAVY = "#0F172A"
SLATE = "#334155"
AMBER = "#F59E0B"
PAPER = "#F8FAFC"
GOLD_PAPER = "#FFF0C2"
SCALE = 3


def bezier(
    start: tuple[float, float],
    control1: tuple[float, float],
    control2: tuple[float, float],
    end: tuple[float, float],
    steps: int = 36,
) -> list[tuple[float, float]]:
    points = []
    for step in range(1, steps + 1):
        t = step / steps
        inverse = 1 - t
        points.append(
            (
                inverse**3 * start[0]
                + 3 * inverse**2 * t * control1[0]
                + 3 * inverse * t**2 * control2[0]
                + t**3 * end[0],
                inverse**3 * start[1]
                + 3 * inverse**2 * t * control1[1]
                + 3 * inverse * t**2 * control2[1]
                + t**3 * end[1],
            )
        )
    return points


def scale_points(points: list[tuple[float, float]]) -> list[tuple[int, int]]:
    return [(round(x * SCALE), round(y * SCALE)) for x, y in points]


def mark_image(size: int = 512) -> Image.Image:
    canvas = Image.new("RGBA", (512 * SCALE, 512 * SCALE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(canvas)
    draw.rounded_rectangle(
        (0, 0, 512 * SCALE - 1, 512 * SCALE - 1),
        radius=104 * SCALE,
        fill=NAVY,
    )

    left = [(84, 140)]
    left += bezier((84, 140), (145, 117), (207, 126), (250, 164))
    left += [(250, 370)]
    left += bezier((250, 370), (204, 341), (141, 325), (84, 346))
    draw.polygon(scale_points(left), fill=PAPER)

    right = [(512 - x, y) for x, y in left]
    draw.polygon(scale_points(right), fill=GOLD_PAPER)

    draw.rounded_rectangle(
        (247 * SCALE, 158 * SCALE, 265 * SCALE, 378 * SCALE),
        radius=8 * SCALE,
        fill=AMBER,
    )

    for bounds in (
        (120, 198, 208, 212),
        (120, 242, 198, 256),
        (120, 286, 214, 300),
        (303, 198, 391, 212),
        (314, 242, 391, 256),
    ):
        draw.rounded_rectangle(
            tuple(value * SCALE for value in bounds),
            radius=7 * SCALE,
            fill=SLATE,
        )
    draw.rounded_rectangle(
        (303 * SCALE, 286 * SCALE, 375 * SCALE, 300 * SCALE),
        radius=7 * SCALE,
        fill=AMBER,
    )

    return canvas.resize((size, size), Image.Resampling.LANCZOS)


def find_wordmark_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    candidates = (
        Path("C:/Windows/Fonts/segoeuib.ttf"),
        Path("C:/Windows/Fonts/arialbd.ttf"),
    )
    for path in candidates:
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def logo_image(text_color: str) -> Image.Image:
    icon_size = 224
    mark = mark_image(icon_size)
    canvas = Image.new("RGBA", (1360, 256), (0, 0, 0, 0))
    canvas.alpha_composite(mark, (16, 16))
    draw = ImageDraw.Draw(canvas)
    draw.text(
        (280, 128),
        "Catholic Lyrics",
        font=find_wordmark_font(92),
        fill=text_color,
        anchor="lm",
    )
    return canvas


def mark_svg() -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<rect width="512" height="512" rx="104" fill="{NAVY}"/>
<path d="M84 140c61-23 123-14 166 24v206c-46-29-109-45-166-24z" fill="{PAPER}"/>
<path d="M428 140c-61-23-123-14-166 24v206c46-29 109-45 166-24z" fill="{GOLD_PAPER}"/>
<path d="M256 166v203" fill="none" stroke="{AMBER}" stroke-width="16" stroke-linecap="round"/>
<g fill="{SLATE}">
  <rect x="120" y="198" width="88" height="14" rx="7"/>
  <rect x="120" y="242" width="78" height="14" rx="7"/>
  <rect x="120" y="286" width="94" height="14" rx="7"/>
  <rect x="303" y="198" width="88" height="14" rx="7"/>
  <rect x="314" y="242" width="77" height="14" rx="7"/>
</g>
<rect x="303" y="286" width="72" height="14" rx="7" fill="{AMBER}"/>
</svg>
"""


def logo_svg(text_color: str) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1360 256">
<g transform="translate(16 16) scale(.4375)">
  <rect width="512" height="512" rx="104" fill="{NAVY}"/>
  <path d="M84 140c61-23 123-14 166 24v206c-46-29-109-45-166-24z" fill="{PAPER}"/>
  <path d="M428 140c-61-23-123-14-166 24v206c46-29 109-45 166-24z" fill="{GOLD_PAPER}"/>
  <path d="M256 166v203" fill="none" stroke="{AMBER}" stroke-width="16" stroke-linecap="round"/>
  <g fill="{SLATE}">
    <rect x="120" y="198" width="88" height="14" rx="7"/>
    <rect x="120" y="242" width="78" height="14" rx="7"/>
    <rect x="120" y="286" width="94" height="14" rx="7"/>
    <rect x="303" y="198" width="88" height="14" rx="7"/>
    <rect x="314" y="242" width="77" height="14" rx="7"/>
  </g>
  <rect x="303" y="286" width="72" height="14" rx="7" fill="{AMBER}"/>
</g>
<text x="284" y="163" fill="{text_color}" font-family="Segoe UI, Arial, sans-serif"
      font-size="96" font-weight="700" letter-spacing="-3">Catholic Lyrics</text>
</svg>
"""


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    svg = mark_svg()
    (OUT / "mark.svg").write_text(svg, encoding="utf-8")
    (OUT / "favicon.svg").write_text(svg, encoding="utf-8")
    (OUT / "logo.svg").write_text(logo_svg(NAVY), encoding="utf-8")
    (OUT / "logo-inverse.svg").write_text(logo_svg(PAPER), encoding="utf-8")

    app_icon = mark_image(512)
    app_icon.save(OUT / "app-icon.png", optimize=True)
    mark_image(32).save(OUT / "favicon.png", optimize=True)
    mark_image(16).save(OUT / "favicon-16.png", optimize=True)
    app_icon.save(
        OUT / "app-icon.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    mark_image(256).save(
        OUT / "favicon.ico",
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48)],
    )
    logo_image(NAVY).save(OUT / "logo.png", optimize=True)
    logo_image(PAPER).save(OUT / "logo-inverse.png", optimize=True)


if __name__ == "__main__":
    main()
