"""Build compact SVG-ready footprints in the same local metres as campus.py."""

import json
import math
from pathlib import Path

from campus_geometry import rectangle
from hbeu_layout import local

HERE = Path(__file__).resolve().parent


def outlines(group):
    return [[local(p) for p in row[0]] for row in group]


def main():
    raw = json.loads((HERE / "hbeu_plan.json").read_text())
    buildings = outlines(raw["halls"])
    buildings.extend(
        [local(p) for p in rectangle(x, z, w, d, angle)]
        for x, z, w, d, angle, *_ in raw["blocks"]
    )
    # Main library, gym and north gate are separate meshes in the 3D view.
    for center, w, d, angle in [((3440, 550), 160, 36, 0.1), ((3540, 93), 89, 13, 0.13)]:
        buildings.append([[round(x, 2), round(z, 2)] for x, z in rectangle(*local(center), w, d, angle)])
    x, z = local((2308, 1010))
    buildings.append([
        [round(x + 43 * math.cos(i * math.tau / 24), 2), round(z + 48 * math.sin(i * math.tau / 24), 2)]
        for i in range(24)
    ])
    result = dict(grounds=outlines(raw["grounds"]), buildings=buildings, city=outlines(raw["city"]))
    (HERE.parent / "web/src/campusPlan.json").write_text(json.dumps(result, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
