"""Create the worker input consumed by CoreKit stage_web.py."""
from pathlib import Path
import os
import shutil
import subprocess
import sys


def build_web(root: Path, sdk: Path, out: Path, target: str):
    env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"),
               COREKIT_MOVIE_TOOLS=str(root / "movie-tools"))

    def run(*cmd, **kwargs):
        subprocess.run(cmd, cwd=root, check=True, env=env, **kwargs)

    if target not in subprocess.check_output(["rustup", "target", "list", "--installed"],
                                    text=True).splitlines():
        run("rustup", "target", "add", target)
    run(shutil.which("npm.cmd" if os.name == "nt" else "npm") or "npm",
        "ci", "--prefix", "movie-tools", "--ignore-scripts", "--no-audit", "--no-fund")
    with (out / "cargo.jsonl").open("wb") as log:
        run("cargo", "rustc", "--locked", "--target", target, "--lib",
            "--crate-type", "staticlib", "--message-format=json", stdout=log)
    bridge = sdk / "Source/SDK/shinki-emu-browser"
    headers = sdk / "Source/FamilyApi/shinki-emu-abi/include"
    dest = root / "target" / target / "debug"
    run("em++", "-O1", "-fwasm-exceptions", "-sSTACK_SIZE=4194304", "-std=c++17",
        f"-I{headers}", bridge / "session.cpp", bridge / "movie.cpp",
        dest / "libshinki_emu_yuka_rs.a", "--no-entry", "-sMODULARIZE",
        "-sEXPORT_NAME=createCore", "-sENVIRONMENT=worker", "-sALLOW_MEMORY_GROWTH",
        "-sFORCE_FILESYSTEM", "-sEXPORTED_FUNCTIONS=_malloc,_free,_shinki_emu_query",
        "-sEXPORTED_RUNTIME_METHODS=UTF8ToString,HEAPU8,FS", "-o", dest / "core.js")
    run("node", "bundle.cjs", sdk)
    run("node", "--check", dest / "module.mjs")
    run("node", "worker-test.mjs")
    run(sys.executable, "-B", "package.py", target)
    shutil.copyfile(root / "target" / f"yuka-rs-{target}.zip", out / "core.zip")
