"""Build the two HBEU meshes and the shared delivery network, offline.

Run python3 scripts/campus.py (Python 3.9+). See NOTICE.md for
orientation, source references and the limits of the illustrative model.
"""

import gzip
import json
import math
from pathlib import Path

from campus_geometry import (
    ASPHALT,
    BRICK,
    CITY,
    COURT,
    DARK,
    GLASS,
    GOLD,
    GREEN,
    HIGHLIGHT,
    LAWN,
    ROOF,
    SAND,
    SHALLOW,
    STONE,
    STREET,
    WATER,
    WHITE,
    box,
    building,
    disk,
    frame,
    full,
    line,
    lite,
    quad,
    tri,
)
from hbeu_landmarks import gate, gym, library
from hbeu_layout import SCALE, dorms, landmarks, local, nearby, roads, sites, widths
from hbeu_sports import courts, stadium

root = Path(__file__).resolve().parents[1] / "web"
out = root / "public"
plan = json.loads(Path(__file__).with_name("hbeu_plan.json").read_text())


def check_graph():
    adjacent = {}
    for road in roads:
        for a, b in zip(road, road[1:]):
            adjacent.setdefault(a, set()).add(b)
            adjacent.setdefault(b, set()).add(a)
    seen, todo = set(), [sites[0]]
    while todo:
        p = todo.pop()
        if p not in seen:
            seen.add(p)
            todo.extend(adjacent[p] - seen)
    assert seen == set(adjacent)
    stops = sites + sum(dorms.values(), [])
    assert set(stops) <= seen
    assert len(set(stops)) == len(stops)
    assert not seen.intersection(p for _, _, p, _ in nearby)


check_graph()


def points(path):
    return [local(p) for p in path]


def surface(path, indices, y, material):
    """Indexed triangles retain indentations, e.g. around the lake and courtyards."""
    vertices = [(x, y, z) for x, z in points(path)]
    for i in range(0, len(indices), 3):
        tri(*(vertices[j] for j in indices[i : i + 3]), material)


def pairs(path):
    return zip(path, path[1:] + path[:1])


def facade(path, indices, floors=0, style=0):
    """Extrude measured plan edges, keeping the inner faces of U-shaped blocks."""
    h = 3.3 * floors + 1 if floors else 4 + (path[0][0] % 6)
    roof = [STONE, ROOF, BRICK][style] if floors else CITY
    surface(path, indices, h, roof)
    for (x, z), (u, v) in pairs(points(path)):
        length = math.hypot(u - x, v - z)
        if length < 0.1:
            continue

        def wall(i, j, y, t, c, detail=False):
            a, b = x + (u - x) * i, z + (v - z) * i
            d, e = x + (u - x) * j, z + (v - z) * j
            quad((a, y, b), (a, t, b), (d, t, e), (d, y, e), c, detail)

        if not floors:
            wall(0, 1, 0, h, CITY)
            continue
        base = SAND if style == 2 else WHITE
        if length < 5:
            wall(0, 1, 0, h, base)
            continue
        edge = 0.9 / length
        wall(0, edge, 0, h, base)
        wall(1 - edge, 1, 0, h, base)
        wall(edge, 1 - edge, 0, 1, STONE)
        for k in range(floors):
            y = k * 3.3 + 1
            wall(edge, 1 - edge, y, y + 1.4, base)
            wall(edge, 1 - edge, y + 1.4, y + 3.3, HIGHLIGHT if (k + int(x)) % 3 == 0 else GLASS)
        with frame(x, z, math.atan2(v - z, u - x)):
            box(length / 2, 0, length + 0.24, 0.6, h, 0.45, roof)
            for i in range(3, int(length) - 1, 5):
                box(i, 0, 0.5, 0.5, 1, h - 0.8, base, detail=True)
            if length > 30:
                box(length / 2, 0, 4, 0.75, 0.2, 3.8, DARK)
                box(length / 2, 0, 5.8, 3.2, 4, 0.42, WHITE, detail=True)
                box(length * 0.26, 0, 5.3, 3.4, h, 0.92, STONE, detail=True)


def road(path, w, street=False):
    chain = points(path)
    edge, roadway = (0.14, 0.23) if street else (0.37, 0.47)
    line(chain, w + 2.2, edge, STONE if street else SAND)
    line(chain, w, roadway, STREET if street and w < 9 else ASPHALT)
    for p in chain[1:-1]:
        disk(*p, w * 0.5, roadway, ASPHALT if not street or w >= 9 else STREET, steps=10)
    if street and w >= 9:
        for (x, z), (u, v) in zip(chain, chain[1:]):
            length = math.hypot(u - x, v - z)
            with frame(x, z, math.atan2(v - z, u - x)):
                for i in range(2, int(length) - 2, 10):
                    box(i, 0, 4, 0.48, 0.31, 0, WHITE, detail=True)


def bridge(a, b, w):
    x, z = local(a)
    u, v = local(b)
    d = math.hypot(x - u, z - v)
    with frame((x + u) / 2, (z + v) / 2, math.atan2(v - z, u - x)):
        box(0, 0, d, w + 2.8, 0.32, 0.46, STONE)
        box(0, 0, d, w, 0.79, 0, ASPHALT)
        for s in (-1, 1):
            box(0, s * (w / 2 + 0.9), d, 0.46, 0.77, 0.6, WHITE)
            box(0, s * (w / 2 + 0.9), d, 0.22, 1.69, 0.12, GLASS)
            for i in range(0, int(d) + 1, 2):
                box(i - d / 2, s * (w / 2 + 0.9), 0.23, 0.23, 1.36, 0.36, GLASS)


def storefront(w, accent):
    """Illustrative pickup pavilion with an awning facing the access lane."""
    box(0, 0, w + 1.1, 7.3, 0.04, 0.38, STONE)
    box(0, 0, w, 6, 0.42, 3.7, WHITE)
    box(0, 3.02, w - 0.65, 0.1, 0.6, 2.6, GLASS)
    box(0, 3.15, 2.25, 0.15, 0.42, 2.84, DARK)
    box(0, 3.72, w + 0.5, 1.98, 3.24, 0.48, accent)
    box(0, 0, w + 0.55, 6.6, 4.12, 0.32, WHITE)
    box(0, 0, w - 0.35, 5.8, 4.45, 0, ROOF)
    for side in (-1, 1):
        box(side * (w / 2 - 0.3), 4.25, 0.17, 0.17, 0.42, 2.82, WHITE)
        box(side * 1.13, 3.25, 0.15, 0.18, 0.42, 2.82, WHITE, detail=True)
        box(side * (w / 2 - 1.25), 3.72, 1.55, 0.94, 0.42, 1.65, accent, detail=True)
    # A small parcel symbol on the roof identifies the stop from above.
    box(0, 0, 3.35, 2.55, 4.48, 0.16, accent)
    box(0, 0, 0.46, 2.55, 4.64, 0.06, WHITE)


for g in plan["grounds"]:
    surface(*g, 0, LAWN)
for i, g in enumerate(plan["water"]):
    surface(*g, 0.17, WATER if i == 0 else SHALLOW)
    shore = points(g[0])
    line(shore + [shore[0]], 4, 0.19, SHALLOW)
    line(shore + [shore[0]], 1.5, 0.28, SAND)
for w, path in plan["streets"]:
    road(path, w, True)
for path, w in zip(roads, widths):
    road(path, w)
bridge((2415, 1257), (2488, 1272), 8)
bridge((2840, 862), (2887, 919), 7)

for g in plan["city"]:
    facade(*g)
for x, z, w, d, a, n, s in plan["blocks"]:
    building(*local((x, z)), w * SCALE, d * SCALE, n, s, a)
for g in plan["halls"]:
    facade(*g)

# Each storefront lies beside its entrance, leaving the route centreline free.
shop_ranges = []
for x, z, angle, width, accent in [
    (3734, 1657, 0.09, 14, COURT),  # 东苑
    (1131, 1779, math.pi / 2, 16, GREEN),  # 邮政韵达
    (2679, 1310, math.pi + 0.07, 14, COURT),  # 菜鸟
    (1130, 1860, math.pi / 2, 8, BRICK),  # 京东
    (1823, 1752, math.pi - 0.04, 13, DARK),  # 顺丰
    (2639, 1354, math.pi, 8, GOLD),  # 申通拼多多
]:
    start = [len(full) // 19, len(lite) // 19]
    with frame(*local((x, z)), angle):
        storefront(width, accent)
    shop_ranges.append([start, [len(full) // 19, len(lite) // 19]])

with frame(*local((3440, 550)), 0.1):
    library(0, 0)
with frame(*local((3540, 93)), 0.13):
    gate(0, 0)
with frame(*local((2308, 1010)), 0.09):
    disk(0, 0, 51, 0.12, STONE, d=1.17, steps=60)
    gym(0, 0)
with frame(*local((3151, 1013))):
    stadium()
with frame(*local((890, 1700))):
    stadium(False)
with frame(*local((2537, 886)), 0.12):
    courts(75, 83)
with frame(*local((3335, 1112)), 0.08):
    courts(45, 68)

# The paved north forecourt, circular walk, flagpoles, and a second roundabout by 生科楼.
with frame(*local((3491, 322)), 0.17):
    box(0, -39, 29, 112, 0.3, 0, STONE)
    disk(0, 0, 27, 0.53, SAND, steps=48)
    disk(0, 0, 22, 0.6, STONE, steps=48)
    disk(0, 0, 13, 0.69, GREEN, steps=40)
    disk(0, 0, 6, 0.72, WHITE, h=0.74)
    for i in (-1, 0, 1):
        disk(i * 2, 0, 0.23, 1.46, GOLD, h=14 - abs(i) * 1.5, steps=8)
    for side in (-1, 1):
        line(
            [(0, -76), (side * 29, -54), (side * 39, -41), (side * 34, -23), (side * 22, 0), (side * 30, 37)],
            3,
            0.34,
            SAND,
        )
        line([(side * 29, -54), (0, 0), (side * 34, 39)], 3, 0.34, SAND)
        for k in range(9):
            box(side * 9, -39 - 5 * k, 3.3, 3.8, 0.35, 0.4, GREEN)
with frame(*local((1670, 1169))):
    disk(0, 0, 15, 0.55, ASPHALT)
    disk(0, 0, 10, 0.62, GREEN, h=0.8)
    disk(0, 0, 4, 1.42, WHITE, h=0.85)
    disk(0, 0, 3.4, 2.29, SHALLOW)

# Restrained markers at the south and west entries.
for x, z, angle in [(3285, 1888, 0.33), (709, 1661, 1.61), (1676, 1420, 0)]:
    with frame(*local((x, z)), angle):
        for side in (-1, 1):
            box(12 * side, 0, 5, 4, 0.2, 6.1, WHITE)
            box(12 * side, 0, 5.2, 4.2, 2.5, 2.1, GLASS)
        box(0, 0, 34, 5.2, 6.3, 0.84, ROOF)
        box(0, 0, 32, 5.4, 7.16, 0.22, WHITE)

trees = [[*local((x, z)), h / 10, v] for x, z, h, v in plan["trees"]]
for name, buf in [("campus", full), ("campus-lite", lite)]:
    packed = gzip.compress(buf, compresslevel=9, mtime=0)
    (out / (name + ".bin")).write_bytes(packed)
    print(name, len(buf) // 19, "faces,", len(packed), "bytes")
(out / "avenues.json").write_text(json.dumps({"trees": trees, "shops":shop_ranges}, separators=(",", ":")))
# Focused labels attach to rooftops. Near ground level they would cover facades.
pin_heights = {
    "图书馆": 50,
    "北正门": 14,
    "湛林体育馆": 37,
    "春晖湖": 2,
    "东区操场": 2,
    "西区操场": 2,
    "南大门": 9,
}
network = {
    "streetLabels": [
        {"name": name, "point": local((x, z)), "angle": angle}
        for name, x, z, angle in [
            ("交通大道", 950, 22, 0),
            ("航空路", 1990, 620, -88),
            ("宝成路", 778, 815, -85),
            ("学院路", 2625, 1653, 21),
            ("分丝南路", 4280, 1000, -77),
        ]
    ],
    "sites": [local(p) for p in sites],
    "nearby": [
        {"name": name, "area": area, "point": local(point), "uncertain": uncertain}
        for name, area, point, uncertain in nearby
    ],
    "dorms": {k: [local(p) for p in points] for k, points in dorms.items()},
    "roads": [[local(p) for p in road] for road in roads],
    "landmarks": [
        {"name": name, "point": local((x, z)), "height": pin_heights.get(name, 23)}
        for name, x, z in landmarks
    ],
    "lake": points(plan["water"][0][0]),
    "ponds": [points(g[0]) for g in plan["water"][1:]],
}
(root / "src/hbeu.json").write_text(json.dumps(network, ensure_ascii=False, separators=(",", ":")) + "\n")

# Keep the editor and walking map in the same local coordinate frame.
(root / "src/walkStreets.json").write_text(
    json.dumps(
        [{"width": w, "points": points(path)} for w, path in plan["streets"]],
        separators=(",", ":"),
    ) + "\n"
)
import campus_plan
campus_plan.main()
