#!/usr/bin/env python3
"""Cross-platform release packager and verifier for WorldWideWar (Step 23).

Bundles native release binaries, runtime assets/scenarios/mods, matching GPLv3
source snapshot, LICENSE, THIRD_PARTY_NOTICES.md, LAUNCH.txt, and SHA256SUMS.txt
into target/release-pkg/WorldWideWar-<ver>-<os>-<arch>.(tar.gz|zip).

Pass --verify to extract the archive into a temporary directory, verify every
SHA-256 checksum, check required files, and run headless smoke checks from the
extracted directory.
"""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

BINARIES = ["desktop", "server", "mp_client", "validate", "bench", "sim", "duel"]

LAUNCH_TEXT = """WorldWideWar — Native Launch & Verification Guide
==================================================

License: GPL-3.0-or-later (see LICENSE and THIRD_PARTY_NOTICES.md).
Matching source code is bundled in source/.

Quick launch (run from this extracted directory):
  Linux:   ./bin/desktop
  Windows: bin\\desktop.exe

Common flags:
  --region                 111-province Kestrel Crossing map
  --diplomacy              Three Valleys (v5)
  --maritime               Skerry Strait (v6)
  --intel                  Three Valleys Intel & Fog (v7)
  --narvik                 Narvik 1940 historical campaign (v7)
  --meuse                  Meuse & Scheldt 1940 historical campaign (v7)
  --long                   Extended 336-hour (14-day) campaign duration
  --hours <24..4320>       Custom campaign duration in hours
  --lang en|es             UI language (press L in-game to toggle)
  --mod mods/example_baltic_1939
  --ui-scale 100|115|130   Text scale percentage
  --high-contrast          High-contrast color palette
  --non-color              Hatching, pin shapes and text tags on the map
  --a11y                   Enable 115% scale + high contrast + non-color cues
  --window 1600x900        Custom startup window size (--small / --full-hd)
  --classic                Original two-route Kestrel Crossing (v1)

Accessibility & onboarding:
  F1                       Isolated Supply Drill (keyboard: 1 -> Tab -> Enter -> Enter -> Enter)
  A or F2                  Accessibility, Keyboard Controls & Onboarding guide
  Tab / Shift+Tab          Cycle province selection (auto-pans camera)
  1-9 / [ / ]              Select friendly formation
  Enter / O                Issue march order to selected province
  Backspace / X            Cancel selected formation's order
  Space / F                Play or Pause / Toggle 6x fast-forward
  V / R / K                Cycle map layer / Battle Reports / Save campaign
  M                        Scenarios, Mods, 72h/336h duration & Language

Dedicated server & multiplayer:
  ./bin/server --bind 127.0.0.1:7878 --scenario narvik_1940 --mode lockstep --min-humans 2
  ./bin/desktop --connect 127.0.0.1:7878 --country 1 --name Player1 --token tok-1

Headless verification tools:
  ./bin/validate           Validate scenarios, locales, licenses & example mod
  ./bin/bench              Headless Kestrel and synthetic 25k BFS benchmarks
  ./bin/bench --long-campaign
  ./bin/sim                Headless campaign smoke simulation

Linux desktop builds require X11 or XWayland and OpenGL.
"""


def read_version(repo: Path) -> str:
    txt = (repo / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', txt, re.M)
    if not m:
        raise RuntimeError("Could not parse version from Cargo.toml")
    return m.group(1)


def os_arch() -> tuple[str, str]:
    sys_name = platform.system().lower()
    if sys_name.startswith("win"):
        os_tag = "windows"
    elif sys_name == "darwin":
        os_tag = "macos"
    else:
        os_tag = "linux"
    mach = platform.machine().lower()
    arch_map = {"amd64": "x86_64", "x86_64": "x86_64", "arm64": "aarch64", "aarch64": "aarch64"}
    return os_tag, arch_map.get(mach, mach)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()


def copy_source(repo: Path, dst: Path) -> None:
    res = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=repo,
        capture_output=True,
        check=False,
    )
    if res.returncode == 0 and res.stdout:
        for raw in res.stdout.split(b"\0"):
            if not raw:
                continue
            rel = Path(raw.decode("utf-8"))
            src = repo / rel
            if src.is_file():
                out = dst / rel
                out.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, out)
        # Include any new untracked files under src/, tests/, tools/, docs/, assets/, scenarios/, mods/
        # only if not ignored.
        untracked = subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard", "-z"],
            cwd=repo,
            capture_output=True,
            check=False,
        )
        if untracked.returncode == 0 and untracked.stdout:
            for raw in untracked.stdout.split(b"\0"):
                if not raw:
                    continue
                rel = Path(raw.decode("utf-8"))
                src = repo / rel
                if src.is_file():
                    out = dst / rel
                    out.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(src, out)
    else:
        for item in ["Cargo.toml", "Cargo.lock", "LICENSE", "THIRD_PARTY_NOTICES.md", "README.md"]:
            p = repo / item
            if p.is_file():
                shutil.copy2(p, dst / item)
        for d in ["src", "scenarios", "assets", "mods", "tests", "tools", "docs"]:
            p = repo / d
            if p.is_dir():
                shutil.copytree(p, dst / d)


def build_package(repo: Path, bin_dir: Path, out_dir: Path) -> Path:
    ver = read_version(repo)
    os_tag, arch = os_arch()
    ext = ".exe" if os_tag == "windows" else ""
    pkg_name = f"WorldWideWar-{ver}-{os_tag}-{arch}"
    out_dir.mkdir(parents=True, exist_ok=True)
    stage = out_dir / pkg_name
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)

    (stage / "bin").mkdir()
    for name in BINARIES:
        src = bin_dir / f"{name}{ext}"
        if not src.is_file():
            raise FileNotFoundError(f"Missing release binary: {src}")
        dst = stage / "bin" / f"{name}{ext}"
        shutil.copy2(src, dst)
        if os_tag != "windows":
            os.chmod(dst, 0o755)

    for d in ["scenarios", "assets", "mods"]:
        shutil.copytree(repo / d, stage / d)

    for f in ["LICENSE", "THIRD_PARTY_NOTICES.md", "README.md"]:
        shutil.copy2(repo / f, stage / f)

    (stage / "LAUNCH.txt").write_text(LAUNCH_TEXT, encoding="utf-8")

    src_dir = stage / "source"
    src_dir.mkdir()
    copy_source(repo, src_dir)

    sums = []
    for p in sorted(stage.rglob("*")):
        if p.is_file():
            rel = p.relative_to(stage).as_posix()
            sums.append(f"{sha256_file(p)}  {rel}")
    (stage / "SHA256SUMS.txt").write_text("\n".join(sums) + "\n", encoding="utf-8")

    if os_tag == "windows":
        archive = out_dir / f"{pkg_name}.zip"
        if archive.exists():
            archive.unlink()
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for p in sorted(stage.rglob("*")):
                if p.is_file():
                    zf.write(p, f"{pkg_name}/{p.relative_to(stage).as_posix()}")
    else:
        archive = out_dir / f"{pkg_name}.tar.gz"
        if archive.exists():
            archive.unlink()
        with tarfile.open(archive, "w:gz") as tf:
            tf.add(stage, arcname=pkg_name)

    shutil.rmtree(stage)
    print(f"[package] created {archive} ({archive.stat().st_size} bytes)")
    return archive


def verify_archive(archive: Path) -> None:
    os_tag, _ = os_arch()
    ext = ".exe" if os_tag == "windows" else ""
    with tempfile.TemporaryDirectory(prefix="www_pkg_verify_") as td:
        tmp = Path(td)
        if archive.suffix == ".zip":
            with zipfile.ZipFile(archive, "r") as zf:
                zf.extractall(tmp)
        else:
            with tarfile.open(archive, "r:gz") as tf:
                try:
                    tf.extractall(tmp, filter="data")
                except TypeError:
                    tf.extractall(tmp)

        roots = [p for p in tmp.iterdir() if p.is_dir()]
        if len(roots) != 1:
            raise RuntimeError(f"Expected 1 top-level directory, found {len(roots)}")
        root = roots[0]

        for req in ["LICENSE", "THIRD_PARTY_NOTICES.md", "LAUNCH.txt", "SHA256SUMS.txt", "source/Cargo.toml", "source/Cargo.lock"]:
            if not (root / req).is_file():
                raise RuntimeError(f"Missing required packaged file: {req}")

        for line in (root / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            expected, rel = line.split("  ", 1)
            target = root / rel
            if not target.is_file():
                raise RuntimeError(f"Checksum target missing: {rel}")
            got = sha256_file(target)
            if got != expected:
                raise RuntimeError(f"SHA-256 mismatch for {rel}: expected {expected}, got {got}")

        for name in BINARIES:
            bp = root / "bin" / f"{name}{ext}"
            if not bp.is_file():
                raise RuntimeError(f"Missing packaged binary: bin/{name}{ext}")
            if os_tag != "windows" and not os.access(bp, os.X_OK):
                os.chmod(bp, 0o755)

        for cmd in [
            [str(root / "bin" / f"validate{ext}")],
            [str(root / "bin" / f"server{ext}"), "--help"],
            [str(root / "bin" / f"mp_client{ext}"), "--help"],
            [str(root / "bin" / f"sim{ext}")],
        ]:
            res = subprocess.run(cmd, cwd=root, capture_output=True, text=True, timeout=30)
            if res.returncode != 0:
                raise RuntimeError(f"Smoke check failed ({cmd}): rc={res.returncode}\n{res.stdout}\n{res.stderr}")
            print(f"[verify] OK: {' '.join(Path(cmd[0]).name if i == 0 else c for i, c in enumerate(cmd))}")

        print(f"PASS: verified {archive.name} (SHA-256 manifest, source, licenses, 7 binaries, smoke checks)")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", default=".")
    parser.add_argument("--bin-dir", default="target/release")
    parser.add_argument("--out-dir", default="target/release-pkg")
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()

    archive = build_package(Path(args.repo).resolve(), Path(args.bin_dir).resolve(), Path(args.out_dir).resolve())
    if args.verify:
        verify_archive(archive)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
