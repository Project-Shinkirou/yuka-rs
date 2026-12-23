"""Stage a local development package. Never publish these unreviewed binaries."""
from pathlib import Path
import hashlib
import json
import sys
import subprocess
import re
import zipfile

root = Path(__file__).resolve().parents[1]
here = root/"shinki"
target = sys.argv[1]
web = target == "wasm32-unknown-emscripten"
runtime = json.loads((root/".shinki/runtime.json").read_text())
runtime["target"] = target
plugin = runtime["implementations"][0]["plugin_id"]
files = {"licenses/"+Path(name).name:(root/name).read_bytes() for name in ["LICENSE","THIRD_PARTY_NOTICES.md","shinki/AUDIT.md","shinki/Cargo.lock","shinki/LICENSE-ShinkiEMU-MIT"]}
# Include declared licenses and local notices only. Never copy a package tree.
metadata=json.loads(subprocess.check_output(["cargo","metadata","--offline","--locked",
    "--format-version","1","--manifest-path",str(here/"Cargo.toml"),"--filter-platform",target]))
licenses=[]
for crate in sorted(metadata["packages"],key=lambda p:(p["name"],p["version"])):
    folder=Path(crate["manifest_path"]).parent
    key=crate["name"]+"-"+crate["version"]
    licenses.append(key+"  "+str(crate["license"]))
    if crate["name"].startswith("shinki-emu-") and folder!=here:
        folder=folder.parents[2]
    for item in folder.iterdir():
        if not re.fullmatch(r"(LICENSE|LICENCE|COPYING|NOTICE)([-_.][a-zA-Z0-9_.-]+)?",item.name,re.I):
            continue
        if not item.is_file() or item.is_symlink() or item.stat().st_size>256*1024:
            continue
        data=item.read_bytes()
        if b"\0" in data:
            continue
        files["licenses/"+key+"/"+item.name]=data
files["licenses/dependencies.txt"]=("\n".join(licenses)+"\n").encode()
build = here/"target"
if web:
    directory = build/target/"debug"
    library = "shinki_emu_core.wasm"
    files[library] = (directory/"core.wasm").read_bytes()
    assert files[library].startswith(b"\x00asm\x01\0\0\0")
    files["bindings.js"] = (directory/"module.mjs").read_bytes()
    files["adapter.js"] = (build/"adapter.mjs").read_bytes()
    for path in (build/"mediabunny").rglob("*"):
        if path.is_file():
            files["licenses/mediabunny-1.66.8/"+path.relative_to(build/"mediabunny").as_posix()]=path.read_bytes()
    assert "licenses/mediabunny-1.66.8/LICENSE" in files
    files["web.json"] = (here/"web.json").read_bytes()
elif target == "x86_64-pc-windows-msvc":
    library = "shinki_emu_yuka_rs.dll"
    files[library] = (build/"debug"/library).read_bytes()
    assert files[library][:2] == b"MZ"
elif target in ("x86_64-unknown-linux-gnu","aarch64-linux-android"):
    library="libshinki_emu_yuka_rs.so"
    files[library]=(build/target/"debug"/library).read_bytes()
    assert files[library][:6]==b"\x7fELF\x02\x01"
    assert int.from_bytes(files[library][18:20],"little")== (183 if target=="aarch64-linux-android" else 62)
else:
    raise ValueError("Unverified target")
commit = subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"]).strip()
assert re.fullmatch(rb"[0-9a-f]{40}",commit)
files["source-commit.txt"] = commit
manifest = dict(schema="shinki.emu.core_package.v2",plugin_id=plugin,version="0.1.0",
    library=library,runtime=runtime,abi="shinki.emu.native.c.v4",
    files=[dict(path=name,sha256=hashlib.sha256(data).hexdigest()) for name,data in sorted(files.items())])
files["core.json"] = (json.dumps(manifest,indent=2)+"\n").encode()
archive = build/f"{plugin}-{target}.zip"
with zipfile.ZipFile(archive,"w") as z:
    for name,data in sorted(files.items()):
        z.writestr(zipfile.ZipInfo(name),data,compress_type=zipfile.ZIP_STORED if web else zipfile.ZIP_DEFLATED)
with zipfile.ZipFile(archive) as z:
    assert sorted(z.namelist()) == sorted(files)
    for entry in manifest["files"]:
        assert hashlib.sha256(z.read(entry["path"])).hexdigest()==entry["sha256"]
print(archive, hashlib.sha256(archive.read_bytes()).hexdigest())
