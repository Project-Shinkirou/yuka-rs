"""Load the ZIP through an unchanged Manager and require an empty-directory rejection."""
from pathlib import Path
import os
import subprocess
import sys
from tempfile import TemporaryDirectory

with TemporaryDirectory() as temp:
    root=Path(temp)
    empty=root/"empty"
    empty.mkdir()
    manager=Path(sys.argv[1]).resolve()
    package=Path(sys.argv[2]).resolve(strict=True)
    env=dict(os.environ,SHINKI_EMU_DATA_DIR=str(root/"profile"))
    flags=getattr(subprocess,"CREATE_NO_WINDOW",0)
    args=[manager,"headless","--core",package,"--game-dir",empty,
          "--output",root/"out","--audio-device","nullaudiodevice","--frames","1"]
    result=subprocess.run(args,env=env,creationflags=flags,capture_output=True,timeout=45)
    text=(result.stdout+result.stderr).decode(errors="replace")
    print(result.returncode,text[-1400:])
    if not result.returncode or not any(x in text.lower() for x in ("shinki_emu_game_engine_unrecognized","no_match","no match","not recognized","did not recognize","does not match")):
        raise SystemExit("Inconclusive Manager rejection")
