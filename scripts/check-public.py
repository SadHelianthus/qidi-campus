"""Check the staged snapshot before sharing. Does not inspect ignored files or history."""
import gzip
import hashlib
import json
import re
import struct
import subprocess
import sys
import zlib
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
# Generated assets have a repeatable local source. Review new binaries explicitly.
IMAGES = {
    "docs/social.png", "docs/home.png", "docs/campus.png", "docs/student.png", "docs/walk.png",
    "docs/command.png", "docs/insights.png", "docs/peak.png",
    "docs/multi.png", "docs/delivery.png", "docs/plan.png", "docs/preview.png",
    "web/public/app-192.png", "web/public/app-512.png", "web/public/sample-waybill.png",
    "web/src/art/collection.png", "web/src/art/collection-night.png",
}
WEBP_IMAGES = {
    "web/public/campus-view.webp", "docs/cover-light.webp", "docs/cover-dark.webp",
    "docs/qidi-poster.webp", "docs/library.webp", "docs/warehouse.webp", "docs/shelves.webp",
}
MESHES = {"web/public/campus.bin", "web/public/campus-lite.bin"}
RULES = {
    "private key": r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----",
    "provider token": r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[\w]{30,}|sk-[\w-]{32,}|AKIA[0-9A-Z]{16})\b",
    "credential in URL": r"(?i)\b(?:https?|postgres(?:ql)?|mysql|redis)://[^/\s:@]+:[^\s/@]+@",
    "home directory": r"(?:/(?:Users|home)/[A-Za-z0-9_.-]+/|[A-Za-z]:\\Users\\[^\\\s]+\\)",
    "identity number": r"(?<!\d)[1-9]\d{5}(?:19|20)\d{2}[01]\d[0-3]\d\d{3}[\dxX](?!\d)",
}
PHONE = re.compile(r"(?<![a-fA-F\d])1[3-9]\d{9}(?![a-fA-F\d])")
EMAIL = re.compile(r"[\w.+-]+@([a-zA-Z0-9.-]+\.[A-Za-z]{2,})\b")
TEST_DATA = {"src/dispatch.rs", "src/seed.rs", "tests/workflows.rs", "scripts/load-test.py"}
BLOCKED = re.compile(
    r"(?i)(?:^|/)(?:\.env(?:\..*)?|\.data|bin|node_modules|target|dist|local-ai|\.DS_Store|\.npmrc|\.netrc)(?:/|$)"
    r"|\.(?:sqlite\d*|db)(?:[-.].*)?$|\.(?:crt|key|pem|cer|der|p12|pfx|log|zip|gz|csv|bak|bkp|gguf|docx?|xlsx?|tar|tgz)$"
)


def chunks(data, png):
    offset = 8 if png else 12
    if png:
        if not data.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError
    elif data[:4] != b"RIFF" or data[8:12] != b"WEBP":
        raise ValueError
    while offset < len(data):
        if png:
            size, tag = struct.unpack_from(">I4s", data, offset)
            offset += size + 12
        else:
            tag, size = struct.unpack_from("<4sI", data, offset)
            offset += size + 8 + (size & 1)
        yield tag
    if offset != len(data):
        raise ValueError


def numeric_geometry(value):
    # A model point, index or style is a small number in the local design grid.
    if isinstance(value, list):
        return all(numeric_geometry(item) for item in value)
    return type(value) in (int, float) and -5000 <= value <= 5000


def check(name, data):
    if BLOCKED.search(name):
        return "private or generated file"
    if name.endswith("hbeu_plan.json"):
        if name != "scripts/hbeu_plan.json":
            return "unexpected campus plan location"
        fields = {"grounds", "water", "streets", "city", "blocks", "halls", "trees"}
        # Reject duplicate keys, extra metadata, embedded images and arbitrary strings.
        pairs = json.loads(data.decode("utf-8"), object_pairs_hook=lambda items: items)
        if (not isinstance(pairs, list) or len(pairs) != len(fields)
                or any(type(pair) is not tuple for pair in pairs)
                or {key for key, _ in pairs} != fields
                or not all(isinstance(items, list) and numeric_geometry(items) for _, items in pairs)):
            return "review campus geometry fields"
    if name == "docs/qidi-tour.mp4":
        # Only this reviewed silent capture of the disposable demo is allowed.
        if hashlib.sha256(data).hexdigest() != "41ca710c23dae0367bef78f430300e875e7e98d86b7bff3148cb92f291c791d4":
            return "review new film frames and metadata"
        return
    if name in IMAGES:
        labels = set(chunks(data, True))
        if b"IDAT" not in labels or labels - {b"IHDR", b"IDAT", b"IEND", b"sRGB", b"gAMA", b"cHRM", b"pHYs"}:
            return "review PNG metadata"
        return
    if name in WEBP_IMAGES:
        labels = set(chunks(data, False))
        if not labels & {b"VP8 ", b"VP8L"} or labels - {b"VP8X", b"VP8 ", b"VP8L", b"ICCP", b"ALPH"}:
            return "review WebP metadata"
        return
    if name in MESHES:
        if data[:4] != b"\x1f\x8b\x08\0":
            return "unexpected mesh or gzip metadata"
        mesh = gzip.decompress(data)
        if not mesh or len(mesh) % 19 or max(mesh[18::19]) >= 24:
            return "invalid campus mesh"
        return
    if b"\0" in data or name.endswith((".png", ".webp", ".bin")):
        return "unknown binary"
    text = data.decode("utf-8")
    for label, pattern in RULES.items():
        if re.search(pattern, text):
            return label
    if any(not domain.lower().endswith(".example") for domain in EMAIL.findall(text)):
        return "review email address"
    for number in PHONE.findall(text):
        if not ((name in TEST_DATA or name.startswith("web/tests/"))
                and re.fullmatch(r"1700000\d{4}", number)):
            return "review phone number"


def main():
    entries = subprocess.check_output(["git", "ls-files", "-sz"], cwd=ROOT).split(b"\0")[:-1]
    failed = 0
    if not entries:
        sys.exit("No staged files. Run from a Git checkout after git add.")
    with subprocess.Popen(["git", "cat-file", "--batch"], cwd=ROOT,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        for entry in entries:
            fields, raw_name = entry.split(b"\t", 1)
            mode, oid, stage = fields.split()
            name = raw_name.decode("utf-8")
            proc.stdin.write(oid + b"\n")
            proc.stdin.flush()
            header = proc.stdout.readline().split()
            data = proc.stdout.read(int(header[2]))
            assert proc.stdout.read(1) == b"\n"
            if mode not in (b"100644", b"100755") or stage != b"0" or ".." in PurePosixPath(name).parts:
                issue = "symlink, submodule or unresolved entry"
            else:
                try:
                    issue = check(name, data)
                except (ValueError, OSError, EOFError, struct.error, zlib.error):
                    issue = "unexpected file encoding or metadata"
            if issue:
                print(f"{name!r}: {issue}", file=sys.stderr)
                failed += 1
        proc.stdin.close()
    print(f"Checked {len(entries)} Git index entries, {failed} flagged. Review screenshots manually.")
    return int(bool(failed or proc.returncode))


if __name__ == "__main__":
    sys.exit(main())
