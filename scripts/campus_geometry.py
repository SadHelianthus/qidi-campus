"""Flat-shaded mesh writer. Local metres, y up, north on negative z."""

import math
import struct
from contextlib import contextmanager

# Palette indices correspond to campusScene.ts. Meshes use flat-shaded
# triangles and one instanced draw call for all tree crowns.
WHITE, GLASS, STONE, ASPHALT, BLUE, TRACK, TURF, LAKE, ROOF, GREEN = range(10)
WATER, SAND, BRICK, DARK, MINT, HIGHLIGHT, GOLD, SHRUB = range(10, 18)
LAWN, CITY, STREET, SHALLOW, COURT, PINK = range(18, 24)
full, lite = bytearray(), bytearray()


_frame = (0, 0, 1, 0)


@contextmanager
def frame(x, z, angle=0):
    """Locate a detail model without changing its local coordinate system."""
    global _frame
    prev = _frame
    _frame = (x, z, math.cos(angle), math.sin(angle))
    try:
        yield
    finally:
        _frame = prev


def tri(a, b, c, color, detail=False):
    # Consistent upward normals on horizontal surfaces keep shadow bias
    # independent of the winding used by polygon and ribbon builders.
    if a[1] == b[1] == c[1] and (b[2] - a[2]) * (c[0] - a[0]) < (b[0] - a[0]) * (c[2] - a[2]):
        b, c = c, b
    u, v, cs, sn = _frame
    data = struct.pack(
        "<9hB",
        *(
            round(value * scale)
            for x, y, z in (a, b, c)
            for value, scale in ((u + x * cs - z * sn, 32), (y, 600), (v + x * sn + z * cs, 32))
        ),
        color,
    )
    full.extend(data)
    if not detail:
        lite.extend(data)


def quad(a, b, c, d, color, detail=False):
    tri(a, b, c, color, detail)
    tri(a, c, d, color, detail)


def plane(points, y, color, detail=False):
    vs = [(x, y, z) for x, z in points]
    for i in range(1, len(vs) - 1):
        tri(vs[0], vs[i], vs[i + 1], color, detail)


def prism(points, y, h, color, detail=False):
    top = [(x, y + h, z) for x, z in points]
    if h:
        for a, b in zip(top, top[1:] + top[:1]):
            quad((a[0], y, a[2]), a, b, (b[0], y, b[2]), color, detail)
    plane(points, y + h, color, detail)


def rectangle(x, z, w, d, angle=0):
    a, b = math.cos(angle), math.sin(angle)
    return [
        (x + i * w * a - j * d * b, z + j * d * a + i * w * b)
        for i, j in [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)]
    ]


def box(x, z, w, d, y, h, color, angle=0, detail=False):
    prism(rectangle(x, z, w, d, angle), y, h, color, detail)


def disk(x, z, r, y, color, d=1, h=0, steps=24):
    pts = [
        (x + r * math.cos(i * math.tau / steps), z + d * r * math.sin(i * math.tau / steps))
        for i in range(steps)
    ]
    prism(pts, y, h, color)


def strip(a, b, w, y, color, detail=False):
    x, z = a
    i, j = b
    angle = math.atan2(j - z, i - x)
    box((x + i) / 2, (z + j) / 2, math.hypot(i - x, j - z) + 0.18, w, y, 0, color, angle, detail)


def line(points, w, y, color, detail=False):
    for a, b in zip(points, points[1:]):
        strip(a, b, w, y, color, detail)


# Architectural vocabulary. Window ribbons are retained on the small model,
# with mullions, parapets and rooftop service rooms added in the full view.
def building(x, z, w, d, floors=5, style=0, angle=0):
    a, b = math.cos(angle), math.sin(angle)
    h = floors * 3.3 + 1

    def part(i, j, dx, dz, y, dy, c, detail=False):
        box(x + a * i - b * j, z + b * i + a * j, dx, dz, y, dy, c, angle, detail)

    part(0, 0, w + 3, d + 3, 0.15, 0.6, STONE)
    part(0, 0, w, d, 0.6, h, WHITE if style != 2 else SAND)
    for sign in (-1, 1):
        for i in range(floors):
            pane = HIGHLIGHT if (i + round(x + z) + sign) % 3 == 1 else GLASS
            part(0, sign * d / 2, w - 3, 0.45, 2.2 + i * 3.3, 1.78, pane)
        for i in range(2, int(w) - 1, 4 if style == 1 else 6):
            part(i - w / 2, sign * d / 2, 0.68, 0.8, 1, h, WHITE, True)
    part(0, 0, w + 1, d + 1, h + 0.6, 0.8, ROOF if style != 2 else BRICK)
    part(0, 0, w - 1, d - 1, h + 1.45, 0, STONE if style == 0 else (BLUE if style == 1 else BRICK))
    part(-w * 0.22, 0, w * 0.18, d * 0.43, h + 1.44, 1.5, WHITE, True)
    part(w * 0.27, 0, 4, 3, h + 1.44, 1.3, ROOF, True)
    part(0, d / 2, 4, 1, 1, 3, DARK)
    part(0, d / 2 + 1.2, 6, 3, 4, 0.6, WHITE, True)
    if style == 0:
        part(0, d / 2 - 1, 5, 3, 4, h - 3, BLUE)
        part(0, d / 2 - 1, 3, 3.3, 4, h - 4, GLASS)
    if style == 2:
        # Warm tiled gables.
        pts = [
            (x + a * u - b * v, h + 1.5 + y, z + b * u + a * v)
            for u, v, y in [
                (-w / 2, -d / 2, 0),
                (w / 2, -d / 2, 0),
                (-w / 2, 0, 3),
                (w / 2, 0, 3),
                (-w / 2, d / 2, 0),
                (w / 2, d / 2, 0),
            ]
        ]
        quad(*[pts[i] for i in (0, 1, 3, 2)], BRICK)
        quad(*[pts[i] for i in (2, 3, 5, 4)], TRACK)
