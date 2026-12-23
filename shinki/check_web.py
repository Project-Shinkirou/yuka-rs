"""Check the packaged worker through Manager's unchanged checkedQuery."""
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import hashlib
import subprocess
import sys
import zipfile
from playwright.sync_api import sync_playwright

with TemporaryDirectory() as directory:
    root=Path(directory)
    loader=subprocess.check_output(["git","-C",sys.argv[1],"show","263ebc0b3db7ac9eeaa5a1a334ac02b2c94d566e:Platforms/Web/core-loader.js"])
    (root/"loader.mjs").write_bytes(loader)
    (root/"index.html").write_text("<!doctype html>")
    with zipfile.ZipFile(sys.argv[2]) as z:
        manifest=json.loads(z.read("core.json"))
        assert all(i.compress_type==zipfile.ZIP_STORED for i in z.infolist())
        assert all(hashlib.sha256(z.read(f["path"])).hexdigest()==f["sha256"] for f in manifest["files"])
        for name in ["bindings.js","adapter.js","shinki_emu_core.wasm","web.json"]:
            (root/name).write_bytes(z.read(name))
    (root/"test.mjs").write_text("""
import {instantiate} from './loader.mjs'
const bytes=async path=>(await fetch(path)).arrayBuffer()
try {
 const loaded=await instantiate({glue:await bytes('bindings.js'),adapter:await bytes('adapter.js'),
  wasm:await bytes('shinki_emu_core.wasm'),spec:await (await fetch('web.json')).json()})
 if(typeof loaded.adapter.open!=='function'||typeof loaded.module.openPortableSession!=='function')
   throw Error('Missing worker adapter')
 postMessage('PASS')
} catch(e){postMessage(String(e)+' '+e.stack)}
""")
    SimpleHTTPRequestHandler.extensions_map.update({".mjs":"text/javascript",".js":"text/javascript",".wasm":"application/wasm"})
    server=ThreadingHTTPServer(("127.0.0.1",0),partial(SimpleHTTPRequestHandler,directory=directory))
    Thread(target=server.serve_forever,daemon=True).start()
    try:
        with sync_playwright() as pw:
            browser=pw.chromium.launch(channel="chrome",headless=True)
            page=browser.new_page()
            page.on("console",lambda m:print(m.text[:320]))
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            result=page.evaluate("""()=>new Promise(resolve=>{
            const w=new Worker('./test.mjs',{type:'module'})
            w.onmessage=e=>resolve(e.data)
            w.onerror=e=>resolve(e.message)
            setTimeout(()=>resolve('timeout'),30000)
            })""")
            browser.close()
            assert result=="PASS",result
            print("Chrome Worker v4 layout 2 PASS")
    finally:
        server.shutdown()
        server.server_close()
