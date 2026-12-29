"""HBEU sports grounds centred at the local origin, with north toward -z.

The stepped west stand follows the campus photos at
https://www.hbeu.edu.cn/info/1025/21071.htm. Seat blocks and court counts
are illustrative. Sizes are in model metres.
"""

from math import cos, pi, sin

from campus_geometry import (
    BRICK,
    COURT,
    DARK,
    GLASS,
    GREEN,
    PINK,
    ROOF,
    STONE,
    TRACK,
    TURF,
    WHITE,
    box,
    disk,
    line,
    plane,
    quad,
)


def _oval(radius):
    # 84.39 m straights and a 36.80 m measurement radius give a 400 m lap.
    for end in (1, -1):
        for i in range(21):
            a = pi * i / 20
            yield end * radius * cos(a), end * (42.195 + radius * sin(a))


def _grandstand():
    box(-70, 0, 22, 149, 0.1, 3.4, WHITE)
    box(-59, 0, 0.25, 146, 1, 1.9, GLASS)
    for z in range(-72, 73, 6):
        box(-58.85, z, 0.4, 0.6, 0.4, 3, WHITE, detail=True)
    # Each seating bank rises away from the field. Leave white aisles.
    for row in range(9):
        x, h = -61 - 2.2 * row, 3.6 + row * 0.95
        box(x, 0, 2.2, 148, 3.5, h - 3.5, WHITE)
        for j, color in enumerate((PINK, COURT, BRICK, COURT, PINK)):
            box(x, (j - 2) * 29.2, 2.15, 27.9, h, 0.23, color)
    for z in (-58.4, -29.2, 29.2, 58.4):
        box(-63, z, 6, 3.6, 3.6, 3.3, WHITE)
        box(-60, z, 0.2, 2.7, 3.6, 2.6, DARK)
    # Central viewing platform and cantilevered blue sunshade.
    box(-61, 0, 5.5, 20, 3.5, 3.4, WHITE)
    for z in (-16, -8, 0, 8, 16):
        box(-76, z, 0.7, 0.7, 10, 8, WHITE)
        box(-70, z, 21, 0.45, 17.7, 0.3, ROOF, detail=True)
    box(-69, 0, 23, 37, 18, 1.1, GLASS)
    box(-69, 0, 22, 36, 19.1, 0.12, COURT)


def stadium(stand=True):
    """Eight-lane track and football pitch. Tongda omits the west stand."""
    plane(list(_oval(46.5)), 0.1, TRACK)
    plane(list(_oval(36.5)), 0.2, TURF)
    for lane in range(9):
        r = 36.5 + 1.22 * lane
        edges = list(zip(_oval(r - 0.11), _oval(r + 0.11)))
        for (a, b), (c, d) in zip(edges, edges[1:] + edges[:1]):
            quad(*[(x, 0.32, z) for x, z in (a, b, d, c)], WHITE, lane % 2 == 1)
    for z in (-42.195, 42.195):
        box(-41.4, z, 9.8, 0.28, 0.42, 0, WHITE)
    for i in range(10):
        box(0, (i - 4.5) * 10.5, 68, 10.5, 0.4, 0, GREEN if i % 2 else TURF)
    disk(0, 0, 9.35, 0.5, WHITE)
    disk(0, 0, 8.95, 0.6, GREEN)
    box(0, 0, 68, 0.42, 0.7, 0, WHITE)
    for side in (-1, 1):
        z = 52.5 * side
        box(34 * side, 0, 0.42, 105, 0.5, 0, WHITE)
        box(0, z, 68, 0.42, 0.6, 0, WHITE)
        for half, depth in ((20.16, 16.5), (9.16, 5.5)):
            t = z - depth * side
            line([(-half, z), (-half, t), (half, t), (half, z)], 0.4, 0.7, WHITE)
        for post in (-3.66, 3.66):
            box(post, z, 0.28, 0.28, 0.5, 2.44, WHITE)
        box(0, z, 7.6, 0.28, 2.94, 0.28, WHITE)
    if stand:
        _grandstand()


def courts(w, d):
    """Fit rows of painted basketball courts inside the mapped apron."""
    cols, rows = max(1, int(w / 17)), max(1, round(d / 30))
    width, depth = min(15, w / cols - 1.5), min(28, d / rows - 2)
    box(0, 0, w, d, 0.1, 0, STONE)
    for i in range(cols):
        for j in range(rows):
            x = (i + 0.5 - cols / 2) * w / cols
            z = (j + 0.5 - rows / 2) * d / rows
            box(x, z, width + 0.5, depth + 0.5, 0.2, 0, WHITE)
            box(x, z, width, depth, 0.3, 0, COURT if j % 2 else TURF)
            disk(x, z, 1.8, 0.4, WHITE, steps=12)
            box(x, z, width, 0.28, 0.5, 0, WHITE)
            for s in (-1, 1):
                end = z + s * depth / 2
                box(x, end - s * 2.9, 4.9, 5.8, 0.4, 0, TRACK)
                box(x, end + s * 0.35, 0.26, 0.26, 0.1, 3.4, DARK)
                box(x, end, 1.95, 0.55, 3.2, 1.2, WHITE)
                box(x, end - s * 0.55, 0.6, 0.7, 3.1, 0.13, BRICK, detail=True)
