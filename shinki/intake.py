from pathlib import Path
import sys
import subprocess
import tempfile
here=Path(__file__).parent.resolve()
manager=Path(sys.argv[1]).resolve()
build=manager/"target/debug/build"
out=here/"target"
src=(manager/"Source/Manager/shinki-emu-manager-domain/src/lib.rs").read_text(encoding="utf8")
start=src.rindex("#[derive",0,src.index("pub struct Candidate"))
source="""use shinki_emu_core_distribution::core_package::*;
use shinki_emu_metadata::{RuntimeDescriptor,CoreImplementation};
use shinki_emu_probe::detection::EngineDetection;
"""+src[start:src.index("pub fn cmp_ascii",start)]+"""
fn main(){
 let mut args=std::env::args_os().skip(1);
 let archive=args.next().unwrap();
 let cores=args.next().unwrap();
 let cores=std::path::Path::new(&cores);
 let archive=std::path::Path::new(&archive);
 let preview=preview_local_package_v2(archive,cores).unwrap();
 let intent=InstallIntent::InstallPreviewed(preview.archive_sha256.clone());
 let staged=stage_package_v2(archive,cores,InstallSource::Local,intent,None).unwrap();
 assert!(apply_pending_v2(cores).is_empty());
 let dest=cores.join(&staged.receipt.stem);
 let installed=read_package_v2(&dest).unwrap();
 verify_package_v2(&dest,&installed).unwrap();
 let runtime=installed.manifest.runtime;
 let hits=[EngineDetection{family_id:"yuka-system".into(),format:"yuka-system.ykc".into(),declared:None}];
 let selected=choices(runtime.implementations.iter().map(|e|(&runtime,e)),&hits);
 assert_eq!(selected[0].plugin_id,"yuka-rs");
 println!("install/read/verify/choices OK {}",preview.archive_sha256);
}
"""
(out/"intake.rs").write_text(source,encoding="utf8")
args=["--edition=2024",str(out/"intake.rs"),"-o",str(out/"intake.exe")]
for directory in build.glob("*/*/out"):
    args+=["-Ldependency="+str(directory)]
for name in ["shinki_emu_core_distribution","shinki_emu_metadata","shinki_emu_probe"]:
    lib=max(build.glob("*/*/out/lib"+name+"-*.rlib"),key=lambda p:p.stat().st_mtime)
    args+=["--extern",name+"="+str(lib)]
(out/"intake.args").write_text("\n".join(args),encoding="utf8")
subprocess.run(["rustc","@"+str(out/"intake.args")],check=True)
for package in sys.argv[2:]:
    with tempfile.TemporaryDirectory() as temp:
        subprocess.run([out/"intake.exe",Path(package).resolve(),temp],check=True)
