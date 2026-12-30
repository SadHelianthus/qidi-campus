"""Collect copyright notices from the installed immutable dependency trees."""
import json
import re
import subprocess
from pathlib import Path


def notice(name, license_id, folder):
    texts = []
    for path in sorted(folder.iterdir()):
        if path.is_file() and re.match(r"^(license|licence|notice|copyright|ofl|copying)($|[-_.])", path.name, re.I):
            texts.append(path.read_text(encoding="utf-8", errors="replace"))
    return "\n--- " + name + " (" + (license_id or "see upstream") + ") ---\n" + "\n".join(texts) + "\n"


def cargo_notices():
    target = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]))
    return "".join(notice(p["name"] + " " + p["version"], p["license"], Path(p["manifest_path"]).parent)
                   for p in meta["packages"] if p["source"])


def web_notices():
    result = {}
    modules = Path("web/node_modules/.pnpm")
    for item in sorted(modules.glob("*/node_modules/*")):
        if item.is_symlink() or not item.is_dir():
            continue
        for sub in (item.iterdir() if item.name.startswith("@") else [item]):
            file = sub / "package.json"
            if sub.is_symlink() or not file.is_file():
                continue
            info = json.loads(file.read_text(encoding="utf-8"))
            name = info["name"] + " " + info["version"]
            result[name] = notice(name, str(info.get("license", "")), sub)
    if not result:
        raise RuntimeError("pnpm dependencies missing")
    return "".join(result[n] for n in sorted(result))
