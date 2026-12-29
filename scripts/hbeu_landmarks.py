"""Hubei Engineering University landmarks, in the campus model's local metres.

+x points east, +z south. Photos and published descriptions:
https://hbeu.edu.cn/xxgk/xyss.htm
https://www.hbeu.edu.cn/info/1025/21121.htm  (library)
https://www.hbeu.edu.cn/info/1025/21131.htm  (gymnasium)
https://www.hbeu.edu.cn/info/1025/21161.htm  (north gate)

The outlines and elevations are scaled interpretations for a diorama.
"""

from math import atan2, cos, hypot, pi, sin, tau

from campus_geometry import (
    ASPHALT,
    BRICK,
    DARK,
    GLASS,
    GOLD,
    HIGHLIGHT,
    ROOF,
    STONE,
    WHITE,
    box,
    disk,
    prism,
    quad,
    tri,
)


def _beam(p, q, width, base, height, material, detail=False):
    """Horizontal member along a line in the ground plane."""
    x, z = p
    u, v = q
    box(
        (x + u) / 2,
        (z + v) / 2,
        hypot(u - x, v - z) + 0.08,
        width,
        base,
        height,
        material,
        atan2(v - z, u - x),
        detail,
    )


def _wall(a, b, floor, top, color, detail=False):
    """Planar glazing or cladding, no invisible sides behind the facade."""
    x, z = a
    u, v = b
    quad((x, floor, z), (x, top, z), (u, top, v), (u, floor, v), color, detail)


def _wing(x, z, side):
    # Six-storey concave reading wings. Each bay is tangent to the curve,
    # with a deep curtain wall inboard and punched windows on the outer bays.
    def pt(u, offset):
        return x + side * (22 + 57 * u), z + 8.5 * u * u + offset

    for bay in range(9):
        u, v = bay / 9, (bay + 1) / 9
        prism([pt(u, -14), pt(v, -14), pt(v, 14), pt(u, 14)], 0.7, 22.6, WHITE)
        for face in (-1, 1):

            def facade(t, depth=0.16):
                return pt(u + t / 9, face * (14 + depth))

            if bay < 5:
                _wall(facade(0), facade(1), 1.4, 19.7, DARK if bay == 0 else GLASS)
                for level in (5, 8.6, 12.2, 15.8, 18.9):
                    _wall(facade(0, 0.3), facade(1, 0.3), level, level + 0.4, ROOF, True)
                _beam(facade(0), facade(0.08), 0.75, 0.9, 22.4, WHITE)
            else:
                for level in range(5):
                    h = 1.9 + level * 3.6
                    _wall(facade(0.18), facade(0.82), h, h + 2.25, GLASS)
                    _wall(facade(0.47, 0.31), facade(0.53, 0.31), h, h + 2.25, STONE, True)
            _wall(facade(0.03), facade(0.97), 20.2, 22.9, GLASS)
            _wall(facade(0.48, 0.31), facade(0.52, 0.31), 20.2, 22.9, STONE, True)

        # A continuous, slightly upturned white cornice.
        def roof(t, d, dy=0):
            a, b = pt(t, d)
            return a, 23.8 + 2.4 * t**3 + dy, b

        quad(roof(u, -15.6), roof(v, -15.6), roof(v, 15.6), roof(u, 15.6), STONE)
        for d in (-15.6, 15.6):
            quad(roof(u, d), roof(v, d), roof(v, d, -0.8), roof(u, d, -0.8), WHITE)
        if bay == 8:
            quad(roof(v, -15.6), roof(v, 15.6), roof(v, 15.6, -0.8), roof(v, -15.6, -0.8), WHITE)
            end = x + side * 79.16
            for height in (4, 8, 12, 16, 20):
                _wall((end, z - 4), (end, z + 21), height, height + 2.1, GLASS)


def library(x, z):
    """Library facing Chunhui Lake. North stairs, twin cores and lake terrace."""
    box(x, z, 161, 42, 0.24, 0.66, STONE)
    # Recessed central atrium and the five bridge floors joining the towers.
    box(x, z, 23, 30, 0.8, 39.2, DARK)
    for level in range(5):
        y = 20 + level * 4.1
        box(x, z, 22, 32.5, y, 2.8, GLASS if level % 2 == 0 else HIGHLIGHT)
        box(x, z, 22, 33, y + 2.8, 1.3, WHITE)
    box(x, z, 22, 30.8, 40.5, 0.5, ROOF)
    for dx in (-6, 0, 6):
        box(x + dx, z, 0.65, 31, 8, 12, WHITE)

    for side in (-1, 1):
        _wing(x, z, side)
        cx = x + 16.8 * side
        # Eleven storeys, including the tall glazed crown.
        box(cx, z, 14.8, 38, 0.8, 41.8, WHITE)
        box(cx, z, 16, 39.6, 42.6, 0.95, WHITE)
        box(cx, z, 14.2, 37.8, 43.55, 0.24, ROOF)
        box(cx - 4.2 * side, z, 6.2, 34.4, 43.76, 3.7, STONE)
        box(cx - 4.2 * side, z, 6.7, 35, 47.46, 0.6, WHITE)
        for face in (-1, 1):
            q = z + face * 19.15
            _wall((cx - 2, q), (cx + 2, q), 2.8, 32.6, GLASS)
            _wall((cx - 6.5, q), (cx + 6.5, q), 34, 42.4, DARK)
            # Pale vertical stairwell strips with a row of small windows.
            sx = cx - side * 5.5
            box(sx, q, 4.1, 1.15, 0.75, 46.55, WHITE)
            for level in range(10):
                y = 5.4 + 3.85 * level
                _wall((sx - 0.78, q + face * 0.72), (sx + 0.78, q + face * 0.72), y, y + 1.9, GLASS, True)
            disk(sx, q, 0.2, 47.3, ASPHALT, h=3.3, steps=6)
        outer = cx + side * 7.57
        _wall((outer, z - 17), (outer, z + 17), 23.6, 42.3, GLASS)
        for dz in range(-16, 17, 8):
            box(outer, z + dz, 0.9, 0.9, 23.4, 19.1, WHITE)
        for h in (27.2, 31.2, 35.2):
            box(outer, z, 0.78, 34, h, 0.66, WHITE)

        # Small rectangular reading pavilions and open colonnades on the lake.
        px = x + 65 * side
        box(px, z + 29, 18, 14, 0.4, 14.5, STONE)
        box(px, z + 29, 19.4, 15.4, 14.9, 0.74, WHITE)
        for h in (2, 6.5, 11):
            _wall((px - 7.3, z + 36.2), (px + 7.3, z + 36.2), h, h + 2.2, DARK)
        for i in range(7):
            dx = side * (15 + 6.8 * i)
            box(x + dx, z + 30, 0.83, 0.83, 0.3, 10.1, WHITE)
        for h in (1.7, 6.1, 10.2):
            box(x + side * 36.3, z + 28.5, 40, 4.5, h, 0.56, STONE)

    # Round lake-facing rotunda with projecting balcony rings.
    for y, r, h, mat in (
        (0.3, 20.7, 1.6, STONE),
        (1.9, 18, 8.9, DARK),
        (5.8, 20, 0.82, WHITE),
        (10.8, 20.5, 0.96, WHITE),
        (11.76, 17.8, 0.58, ROOF),
    ):
        disk(x, z + 18, r, y, mat, h=h, steps=40)
    for i in range(-8, 9):
        a = pi * i / 16
        box(x + 18.1 * sin(a), z + 18 + 18.1 * cos(a), 0.46, 0.46, 1.86, 8.95, STONE, detail=True)
    # North entrance porch and the stairs facing the main gate.
    box(x, z - 18, 37, 13, 0.7, 10.4, GLASS)
    box(x, z - 22, 39.6, 12.4, 11.1, 0.93, WHITE)
    for dx in (-17, -10, 10, 17):
        box(x + dx, z - 26, 1.35, 1.35, 1, 10.4, STONE)
    for step in range(9):
        box(x, z - 37.2 + step * 1.45, 27, 1.47, 0.3, 0.42 + step * 0.38, STONE)


def gym(x, z):
    """Zhanlin Gymnasium. Glazed drum with a scalloped roof and open rim."""
    disk(x, z, 43, 0.18, STONE, h=2.4, steps=72)
    disk(x, z, 39.8, 2.58, DARK, h=1.35, steps=72)

    # Eight continuous, curved petals. Their lower valleys line up with
    # supports on the glass drum, and the metal lattice sits beyond the eave.
    def vertex(a, r, lift=0):
        f = r / 47
        wave = abs(cos(4 * a)) ** 1.4
        y = 30 - 10.8 * f**2 + (wave * 8.6 - 1.9) * f**3
        return x + r * cos(a), y + lift, z + r * sin(a)

    def at(a, r, y):
        return x + r * cos(a), y, z + r * sin(a)

    segments = 112
    for i in range(segments):
        a, b = tau * i / segments, tau * (i + 1) / segments
        tri((x, 30, z), vertex(a, 9), vertex(b, 9), ROOF)
        for r, s in ((9, 18), (18, 26), (26, 33), (33, 39), (39, 43), (43, 47)):
            quad(vertex(a, r), vertex(b, r), vertex(b, s), vertex(a, s), WHITE if r >= 43 else ROOF)
        quad(vertex(a, 47), vertex(b, 47), vertex(b, 47, -0.75), vertex(a, 47, -0.75), STONE)
        # The two silver tracks and radial ribs around the outer edge.
        for lift in (0, -0.58):
            quad(
                vertex(a, 48.55, lift),
                vertex(b, 48.55, lift),
                vertex(b, 49, lift - 0.32),
                vertex(a, 49, lift - 0.32),
                WHITE,
            )
        quad(vertex(a, 47), vertex(a, 49), vertex(b - 0.046, 49), vertex(b - 0.046, 47), ASPHALT)
        if i % 14 == 7:
            for r, s in ((9, 18), (18, 26), (26, 33), (33, 39), (39, 43), (43, 47)):
                quad(
                    vertex(a - 0.012, r, 0.16),
                    vertex(a - 0.012, s, 0.16),
                    vertex(a + 0.012, s, 0.16),
                    vertex(a + 0.012, r, 0.16),
                    ASPHALT,
                    True,
                )
        quad(
            at(a, 39, 3.93),
            at(b, 39, 3.93),
            vertex(b, 39),
            vertex(a, 39),
            GLASS if i % 14 in (0, 1, 12, 13) else DARK,
        )
        quad(
            at(a, 39.15, 3.92),
            at(a + 0.009, 39.15, 3.92),
            vertex(a + 0.009, 39.15),
            vertex(a, 39.15),
            STONE,
            True,
        )
        for y in (7.85, 12.25, 16.65):
            quad(
                at(a, 39.22, y),
                at(b, 39.22, y),
                at(b, 39.22, y + 0.16),
                at(a, 39.22, y + 0.16),
                ASPHALT,
                True,
            )
    for side in (-1, 1):
        box(x, z + side * 39.2, 29, 7, 7.15, 0.92, STONE)
        box(x, z + side * 39.5, 26, 1.15, 8.1, 1.32, BRICK)
        for i in range(6):
            box(x, z + side * (47 - i * 1.2), 23, 1.24, 0.32, 0.35 + i * 0.42, STONE)
        for dx in (-12, -7, 7, 12):
            disk(x + dx, z + side * 40.6, 0.47, 2.46, WHITE, h=4.75, steps=8)


def gate(x, z):
    """North gate. An 89 m inner arc opens toward the approach from the north."""
    radius = 88

    def along(s, offset=0):
        a = s / radius
        return x + (radius + offset) * sin(a), z + (radius + offset) * cos(a) - radius + 4.8

    # Curved transoms and a daylight slot above the carriageway.
    for i in range(36):
        u, v = (i - 18) * 89 / 36, (i - 17) * 89 / 36
        for offset, h in ((-4.1, 11.55), (0, 11.25), (4.1, 11.55)):
            _beam(along(u, offset), along(v, offset), 0.76, h, 1.2, WHITE)
        _beam(along(u, -4.2), along(u, 4.2), 0.51, 11.6, 0.57, ASPHALT)
    _beam(along(44.5, -4.2), along(44.5, 4.2), 0.51, 11.6, 0.57, ASPHALT)
    # Six wall panels on either side with glazed separations.
    for sign in (-1, 1):
        for i in range(7):
            s = sign * (11.2 + 5.38 * i)
            for offset in (-2.95, 2.95):
                px, pz = along(s, offset)
                disk(px, pz, 0.76, 0.18, ASPHALT, h=8.92, steps=12)
                disk(px, pz, 0.54, 9.1, WHITE, h=2.83, steps=10)
            if i == 6:
                continue
            a, b = along(s + sign * 0.53, 4.5), along(s + sign * 4.85, 4.5)
            _beam(a, b, 0.89, 0.32, 4.62, STONE)
            _beam(a, b, 1.02, 4.94, 0.39, WHITE)
            _beam(along(s - sign * 0.53, 4.5), a, 0.28, 0.34, 4.48, GLASS)
        for s in (11, 16):
            px, pz = along(sign * s, -5.6)
            box(px, pz, 1.14, 1.14, 0.21, 6.77, STONE)
    box(x, z - 2.45, 35.8, 9.2, 6.96, 0.94, WHITE)
    box(x, z - 7.06, 21, 0.41, 7.14, 0.62, GOLD)
