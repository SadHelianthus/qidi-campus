"""Create a host-native portable Qidi archive from clean release builds."""
import hashlib
import json
import os
import platform
import re
import shutil
import signal
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path

from package_notices import cargo_notices, web_notices


ROOT = Path(__file__).resolve().parents[1]
WIN = sys.platform == "win32"
MAC = sys.platform == "darwin"
PROGRAM = "qidi.exe" if WIN else "qidi"
OUTPUT = ROOT / "target/packages"
MAC_LAUNCHER = "启动栖递.command"

# No custom data, hidden files, source maps, or extra executables in web/dist.
PUBLIC = """
admin.svg app-192.png app-512.png app.webmanifest avenues.json campus-lite.bin
campus-view.webp campus.bin index.html mark.svg offline.html sample-waybill.png
student.svg sw.js
""".split()

WINDOWS_LAUNCHER = r"""@echo off
cd /d "%~dp0" || exit /b 1
echo Qidi - open http://127.0.0.1:8787/ when ready. Press Ctrl+C to stop.
start "" /b powershell.exe -NoProfile -Command "for($i=0;$i -lt 40;$i++){Start-Sleep -Milliseconds 500; try {if((Invoke-RestMethod http://127.0.0.1:8787/api/health -TimeoutSec 1).app -eq 'qidi-rust'){Start-Process 'http://127.0.0.1:8787/';break}} catch {}}"
bin\qidi.exe
if errorlevel 1 pause
"""
LINUX_LAUNCHER = """#!/bin/sh
set -eu
cd "$(dirname "$0")"
exec ./bin/qidi "$@"
"""


def stage(folder):
    for name in ["LICENSE", "NOTICE.md", "SECURITY.md", "docs/DEPLOYMENT.md"]:
        shutil.copyfile(ROOT / name, folder / Path(name).name)
    bin_dir = folder / "bin"
    bin_dir.mkdir()
    shutil.copy(ROOT / "target/release" / PROGRAM, bin_dir)
    if MAC:
        shutil.copy(ROOT / "bin/waybill", bin_dir)
        shutil.copy(ROOT / MAC_LAUNCHER, folder)
    elif WIN:
        (folder / "Start-Qidi.cmd").write_text(WINDOWS_LAUNCHER, encoding="ascii")
    else:
        launch = folder / "start.sh"
        launch.write_text(LINUX_LAUNCHER, encoding="ascii")
        launch.chmod(0o755)
    dist = folder / "web/dist"
    (dist / "assets").mkdir(parents=True)
    source = ROOT / "web/dist"
    for name in PUBLIC:
        src = source / name
        if src.is_symlink():
            raise RuntimeError(f"Unexpected symlink {name}")
        shutil.copyfile(src, dist / name)
    for src in (source / "assets").iterdir():
        if src.is_symlink() or not re.fullmatch(
            r"[\w.-]+-[\w-]{8,}\.(?:js|css|png|webp|woff2|svg)", src.name
        ):
            raise RuntimeError(f"Unexpected generated asset {src.name}")
        shutil.copyfile(src, dist / "assets" / src.name)
    (folder / "THIRD-PARTY.txt").write_text(cargo_notices() + web_notices(), encoding="utf-8")


def smoke(folder, scratch):
    # Bind to an ephemeral port and use a separate database outside the archive.
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    client = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    url = f"http://127.0.0.1:{port}"
    proc = subprocess.Popen(
        [str(folder / "bin" / PROGRAM), "--port", str(port), "--db", str(scratch / "test.sqlite3")],
        cwd=folder,
    )
    try:
        for _ in range(120):
            if proc.poll() is not None:
                raise RuntimeError(f"Server exited with {proc.returncode}")
            try:
                with client.open(url + "/api/health", timeout=2) as res:
                    if json.load(res) == {"app": "qidi-rust"}:
                        break
            except OSError:
                pass
            time.sleep(0.25)
        else:
            raise RuntimeError("Server did not become ready")
        with client.open(url, timeout=5) as res:
            page = res.read().decode()
        entries = re.findall(r'(?:src|href)="(/assets/[^"]+)"', page)
        if 'id="app"' not in page or not entries:
            raise RuntimeError("Web app missing")
        for name in [*entries, "/campus.bin", "/campus-lite.bin"]:
            with client.open(url + name, timeout=5) as res:
                if res.read() != (folder / "web/dist" / name.lstrip("/")).read_bytes():
                    raise RuntimeError(f"Unusable asset {name}")
    finally:
        if proc.poll() is None:
            proc.terminate() if WIN else proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


def archive(folder, name):
    path = OUTPUT / (name + (".dmg" if MAC else ".zip" if WIN else ".tar.gz"))
    if MAC:
        subprocess.run(
            ["hdiutil", "create", "-srcfolder", str(folder.parent), "-volname", "Qidi",
             "-format", "UDZO", "-fs", "HFS+", "-ov", str(path)], check=True,
            env={**os.environ, "COPYFILE_DISABLE": "1"},
        )
        subprocess.run(["hdiutil", "verify", str(path)], check=True)
    elif WIN:
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as out:
            for item in sorted(folder.rglob("*")):
                if item.is_file():
                    out.write(item, item.relative_to(folder.parent))
        with zipfile.ZipFile(path) as package:
            if package.testzip() is not None:
                raise RuntimeError("Zip checksum failed")
    else:
        def anonymous(info):
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            return info
        with tarfile.open(path, "w:gz") as out:
            out.add(folder, arcname=folder.name, filter=anonymous)
        with tarfile.open(path) as package:
            package.getmember(folder.name + "/bin/qidi")
    checksum = hashlib.sha256(path.read_bytes()).hexdigest()
    path.with_name(path.name + ".sha256").write_bytes(f"{checksum}  {path.name}\n".encode())
    print(path.name, checksum)


def main(target):
    os.chdir(ROOT)
    system = "macos" if MAC else "windows" if WIN else "linux"
    arch = {"arm64": "arm64", "x86_64": "x64", "amd64": "x64"}[platform.machine().lower()]
    if target != f"{system}-{arch}":
        raise SystemExit(f"Wrong host for {target}")
    version = json.loads(Path("web/package.json").read_text(encoding="utf-8"))["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise SystemExit("Unexpected version")
    name = f"qidi-{version}-{target}"
    OUTPUT.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as temp:
        scratch = Path(temp)
        folder = scratch / "image" / name
        folder.mkdir(parents=True)
        stage(folder)
        smoke(folder, scratch)
        archive(folder, name)


if __name__ == "__main__":
    main(sys.argv[1])
