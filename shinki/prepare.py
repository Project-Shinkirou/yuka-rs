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
version="0.3.1-shinki-1"
edition="2024"
license="GPL-3.0-only"
publish=false
[build-dependencies]
serde_json="1"
[dev-dependencies]
lzma-rust2={{version="=0.25.0",default-features=false,features=["std","xz","optimization","encoder"]}}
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
# Shinki hosts raw archives directly. Exclude only the upstream APK installer JNI entry points.
bundle=out/"android_bundle.rs"
guard='#[cfg(target_os = "android")]\nmod jni_api'
assert bundle.read_text().count(guard)==1
bundle.write_text(bundle.read_text().replace(guard,'#[cfg(any())]\nmod jni_api'))
for file in [src/"runtime.rs", *(src/"runtime").glob("*.rs")]:
    dst = out/file.relative_to(src)
    dst.parent.mkdir(exist_ok=True)
    dst.write_text(file.read_text().replace('target_os = "android"', 'all()'))
desktop=(src/"desktop.rs").read_text()
desktop=desktop[:desktop.index('fn framebuffer_position(')].rsplit('#[cfg',1)[0]
desktop='\n'.join(line for line in desktop.splitlines() if not line.startswith(('use minifb', 'use std::time::', '#[cfg(not(target_os = "android"))]')))
# Keep PlayUi's actions and hit testing but use the same native slot codec as the Android host.
desktop=desktop.replace('use crate::Result;', 'use crate::Result;\nuse std::time::Instant;')
desktop=(desktop.replace('fn menu_hit(', 'pub(crate) fn menu_hit(')
    .replace('runtime.save(&','runtime.save_native(&').replace('runtime.load(&','runtime.load_native(&')
    .replace('let quick = directory.join("quick.json").is_file();','let quick = quick_name(directory).is_some();')
    .replace('MenuAction::AutoLoad => "auto.json".into(),','MenuAction::AutoLoad => "auto.json".into(), MenuAction::QuickLoad => quick_name(directory).ok_or("missing quick save")?.into(),')
    .replace('quick.json','savedata.999').replace('auto.json','savedata.000')
    .replace('slot{slot}.json','savedata.{slot:03}')
    .replace('slot1.json','savedata.001').replace('slot2.json','savedata.002').replace('slot3.json','savedata.003'))
(out/"desktop.rs").write_text(desktop+'\ninclude!("../frontend.rs");\n')
lib=(src/"lib.rs").read_text().replace('mod android;', '').replace('#[cfg(target_os = "android")]','').replace('#[cfg(any(target_os = "android", test))]','').replace('#[cfg(not(target_os = "android"))]\npub mod sound;', '')
(out/"lib.rs").write_text(lib+'\n#[path="../adapter.rs"] pub mod adapter;\n')
manifest_path = here/"Cargo.toml"
sdk=kit.parents[1]/"SDK/shinki-emu-sdk"
manifest_path.write_text(manifest_path.read_text()+f'shinki-emu-sdk={{path="{sdk.as_posix()}",default-features=false,features=["runtime","video","browser-movie"]}}\n')
(out/"lib.rs").write_text((out/"lib.rs").read_text()+'#[path="../plugin.rs"] pub mod plugin;\n')
