"""Run from build.ps1 with its exclusive lock and an offline WSL Cargo cache."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

here=Path(__file__).resolve().parent
kit=Path(sys.argv[1]).resolve(strict=True)
target="x86_64-unknown-linux-gnu"
with tempfile.TemporaryDirectory(prefix="yuka-build-") as temp:
    root=Path(temp)
    work=root/"shinki"
    work.mkdir()
    shutil.copytree(here.parent/"src",root/"src")
    for name in ("Cargo.toml","LICENSE","THIRD_PARTY_NOTICES.md"):
        shutil.copy2(here.parent/name,root)
    for name in ("LICENSE-ShinkiEMU-MIT","AUDIT.md"):
        shutil.copy2(here/name,work)
    for path in [*here.glob("*.rs"),here/"prepare.py",here/"Cargo.lock"]:
        shutil.copy2(path,work)
    subprocess.run([sys.executable,"prepare.py",kit],cwd=work,check=True)
    env=dict(os.environ,CARGO_PROFILE_DEV_DEBUG="0",CARGO_TARGET_DIR=str(work/"target"))
    if os.environ.get("YUKA_LINUX_CARGO_HOME"):
        env["CARGO_HOME"]=os.environ["YUKA_LINUX_CARGO_HOME"]
    subprocess.run(["cargo","build","--offline","--locked","-j2"],cwd=work,check=True,env=env)
    lib=work/"target/debug/libshinki_emu_yuka_rs.so"
    subprocess.run([sys.executable,"-B",here/"verify.py",kit,lib,target],check=True)
    dest=here/"target"/target/"debug"
    dest.mkdir(exist_ok=True,parents=True)
    shutil.copy2(lib,dest)
