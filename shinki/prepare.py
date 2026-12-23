from pathlib import Path
import shutil
import sys

here = Path(__file__).resolve().parent
src = here.parent / "src"
out = here / "generated"
out.mkdir(exist_ok=True)
manifest = (here.parent / "Cargo.toml").read_text().split("[dependencies]")[1].split("[target.")[0]
deps = "\n".join(line for line in manifest.splitlines() if not line.startswith("clap ")).replace("=1.0.228","1.0.228").replace("=1.0.150","1.0.150")
kit = Path(sys.argv[1]).resolve() / "Source/FamilyApi/shinki-emu-abi"
assert "0x53484b4900040002" in (kit/"src/core.rs").read_text()
(here/"Cargo.toml").write_text(f'''[package]
name="shinki-emu-yuka-rs"
version="0.1.0"
edition="2024"
license="GPL-3.0-only"
publish=false
[lib]
path="generated/lib.rs"
crate-type=["rlib","cdylib"]
[dependencies]
lewton="=0.10.2"
shinki-emu-abi={{path="{kit.as_posix()}"}}
{deps}
''')
for name in ["archive","apk_blocks","graphics","native_save","resources","script","vm","sound_android","display_text","android_bundle"]:
    shutil.copyfile(src/f"{name}.rs", out/f"{name}.rs")
for file in [src/"runtime.rs", *(src/"runtime").glob("*.rs")]:
    dst = out/file.relative_to(src)
    dst.parent.mkdir(exist_ok=True)
    dst.write_text(file.read_text().replace('target_os = "android"', 'all()'))
desktop=(src/"desktop.rs").read_text()
desktop=desktop[:desktop.index('#[cfg(not(target_os = "android"))]\nstruct PlayUi')] + desktop[desktop.index('fn menu_top('):desktop.index('#[cfg(not(target_os = "android"))]\nfn latest_save')]
desktop='\n'.join(line for line in desktop.splitlines() if not line.startswith(('use minifb', '#[cfg(not(target_os = "android"))]', 'use std::time::')))
original=(src/"desktop.rs").read_text()
hit=original[original.index('fn menu_hit('):original.index('fn framebuffer_position(')].split('#[cfg')[0]
(out/"desktop.rs").write_text(desktop+'\npub(crate) '+hit)
lib=(src/"lib.rs").read_text().replace('mod android;', '').replace('#[cfg(target_os = "android")]','').replace('#[cfg(any(target_os = "android", test))]','').replace('#[cfg(not(target_os = "android"))]\npub mod sound;', '')
(out/"lib.rs").write_text(lib+'\n#[path="../adapter.rs"] pub mod adapter;\n')
manifest_path = here/"Cargo.toml"
sdk=kit.parents[1]/"SDK/shinki-emu-sdk"
manifest_path.write_text(manifest_path.read_text()+f'shinki-emu-sdk={{path="{sdk.as_posix()}",default-features=false,features=["runtime"]}}\n')
(out/"lib.rs").write_text((out/"lib.rs").read_text()+'#[path="../plugin.rs"] pub mod plugin;\n')
