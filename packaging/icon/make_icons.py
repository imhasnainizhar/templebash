#!/usr/bin/env python3
"""Draws templebash.png, .ico and .icns from templebash.svg.

Run after editing the SVG and commit the result. Needs Pillow. Only <rect> is
read, which is all the icon uses.
"""

import pathlib
import xml.etree.ElementTree as ET

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
SCALE = 4  # 256 units in the SVG -> 1024 pixels


def draw() -> Image.Image:
    image = Image.new("RGBA", (256 * SCALE, 256 * SCALE), (0, 0, 0, 0))
    canvas = ImageDraw.Draw(image)
    for rect in ET.parse(HERE / "templebash.svg").getroot():
        x, y, w, h = (int(rect.get(k)) * SCALE for k in ("x", "y", "width", "height"))
        box = (x, y, x + w - 1, y + h - 1)
        radius = int(rect.get("rx", "0")) * SCALE
        canvas.rounded_rectangle(box, radius=radius, fill=rect.get("fill"))
    return image


def main() -> None:
    big = draw()

    def at(size: int) -> Image.Image:
        return big.resize((size, size), Image.LANCZOS)

    at(256).save(HERE / "templebash.png", optimize=True)
    at(256).save(HERE / "templebash.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
    big.save(HERE / "templebash.icns", append_images=[at(s) for s in (32, 64, 128, 256, 512)])


if __name__ == "__main__":
    main()
