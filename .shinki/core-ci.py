#!/usr/bin/env python3
"""Prepare, test, and build the standalone Yuka RS core."""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent / "shinki"
TARGETS = {
    "standalone": {
        "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu",
        "aarch64-linux-android", "x86_64-linux-android",
        "wasm32-unknown-emscripten",
    },
}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True)
    parser.add_argument("--mode", required=True, choices=TARGETS)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    if args.target not in TARGETS[args.mode]:
        parser.error(f"unsupported target: {args.target}")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    sdk = ROOT.parent / ".shinki/sdk"
    revision = subprocess.check_output(["git", "-C", sdk, "rev-parse", "HEAD"], text=True).strip()
    if revision != "b521f323d8ae3d6fedbe38d842fab1955886271f":
        parser.error("initialize the pinned .shinki/sdk submodule")
    subprocess.run([sys.executable, "-X", "utf8", "prepare.py", sdk], cwd=ROOT, env=env, check=True)
    subprocess.run([sys.executable, "-B", "verify.py", sdk, "--target", args.target], cwd=ROOT, env=env, check=True)
    if args.target == "wasm32-unknown-emscripten":
        from web_build import build_web
        build_web(ROOT, sdk, out, args.target)
        return 0
    # Never try to execute cross-built tests on the build host.
    host = subprocess.check_output(["rustc", "-vV"], text=True, env=env)
    if f"host: {args.target}" in host.splitlines():
        subprocess.run(
            ["cargo", "test", "--locked", "--lib", "--target", args.target],
            cwd=ROOT,
            env=env,
            check=True,
        )
    with (out / "cargo.jsonl").open("wb") as log:
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "--lib",
                "--target",
                args.target,
                "--message-format=json",
            ],
            cwd=ROOT,
            env=env,
            stdout=log,
            check=True,
        )
    if f"host: {args.target}" in host.splitlines():
        import json
        libraries = [Path(file) for line in (out / "cargo.jsonl").read_bytes().splitlines()
                     if (row := json.loads(line))["reason"] == "compiler-artifact"
                     and row["target"]["name"] == "shinki_emu_yuka_rs"
                     for file in row["filenames"] if file.endswith((".dll", ".so"))]
        if len(libraries) != 1:
            raise RuntimeError("expected one adapter library from Cargo")
        subprocess.run([sys.executable, "-B", "verify.py", sdk, libraries[0], args.target],
                       cwd=ROOT, env=env, check=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
