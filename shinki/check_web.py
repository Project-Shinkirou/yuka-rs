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
    subprocess.run(["ffmpeg","-nostdin","-v","error","-f","lavfi","-i","color=c=red:size=128x96:rate=24:duration=1",
        "-f","lavfi","-i","sine=frequency=440:sample_rate=48000:duration=1","-threads","1","-c:v","libx264",
        "-bf","2","-pix_fmt","yuv420p","-c:a","aac","-ac","2",str(root/"clip.mp4")],check=True)
    subprocess.run(["ffmpeg","-nostdin","-v","error","-i",str(root/"clip.mp4"),"-an","-c:v","copy",str(root/"silent.mp4")],check=True)
    for rate in [44100,32000]:
        subprocess.run(["ffmpeg","-nostdin","-v","error","-i",str(root/"clip.mp4"),"-c:v","copy",
            "-ar",str(rate),"-ac","1","-c:a","aac",str(root/f"{rate}.mp4")],check=True)
    (root/"test.mjs").write_text("""
import {instantiate} from './loader.mjs'
const bytes=async path=>(await fetch(path)).arrayBuffer()
try {
 const loaded=await instantiate({glue:await bytes('bindings.js'),adapter:await bytes('adapter.js'),
  wasm:await bytes('shinki_emu_core.wasm'),spec:await (await fetch('web.json')).json()})
 if(typeof loaded.adapter.open!=='function'||typeof loaded.module.openPortableSession!=='function')
   throw Error('Missing worker adapter')
 // Stop before VM open. Exercise the actual adapter and its per-instance movie service.
 const m=loaded.module.instance()
 const files=await Promise.all(['clip.mp4','silent.mp4','44100.mp4','32000.mp4'].map(async name=>new Uint8Array(await bytes(name))))
 const paths=['Movies/Clip.MP4','silent.mp4','44100.mp4','32000.mp4']
 let reads=0
 loaded.adapter.open({...loaded.module,instance:()=>m,openPortableSession:()=>null},null,{
    paths,files:files.map(f=>({size:f.length})),yukaFont:new Uint8Array(),saves:new Map(),
    readAt(id,offset,dst){if(dst.length>65536)throw Error('oversize')
      reads++;dst.set(files[id].subarray(offset,offset+dst.length));return dst.length}
 })
 if(reads || m.FS.readFile('/game/.mp4-paths',{encoding:'utf8'}).split(String.fromCharCode(10)).join('|')!==paths.join('|'))throw Error('MP4 mount')
 const svc=m.shinkiMovie
 const heap=new Uint8Array(new WebAssembly.Memory({initial:16,maximum:16,shared:true}).buffer),meta=new DataView(heap.buffer,128,32)
 for (const [i,name] of paths.entries()){
   const str=new TextEncoder().encode(name)
   heap.set(str,1)
   const open=()=>svc.open(heap,1,str.length,1<<20,1<<19,1<<18)
   let id=open()
   if(!id)throw Error('open')
   svc.close(id)
   if(svc.poll(heap,id,128,256,1<<19)!==5)throw Error('cancel')
   id=open()
   // Cancel after the first decoded packet, then reopen on the same heap.
   let rc
   while((rc=svc.poll(heap,id,128,256,1<<19))===10)await new Promise(r=>setTimeout(r,1))
   if(rc || !meta.getUint32(0,true))throw Error('empty pre-roll')
   svc.close(id)
   if(svc.poll(heap,id,128,256,1<<19)!==5)throw Error('late packet')
   id=open()
   // Clocked null sink. Drop samples only after their presentation time.
   let video=0,samples=0,last=-1n,start,end=0,peak=0
   const waitFor=async us=>{
     start??=performance.now()
     const due=start+us/1000
     while(performance.now()<due)await new Promise(r=>setTimeout(r,Math.max(1,due-performance.now())))
   }
   for(;;){
     let result=svc.poll(heap,id,128,256,1<<19)
     if(result===10){await new Promise(r=>setTimeout(r,1));continue}
     if(result!==0)throw Error('poll '+result)
     const kind=meta.getUint32(0,true),pts=meta.getBigUint64(16,true)
     if(!kind)break
     if(pts<last)throw Error('PTS')
     last=pts
     await waitFor(Number(pts))
     end=Math.max(end,Number(pts+meta.getBigUint64(24,true)))
     if(kind===1){video++;if(heap[258]<200||heap[256]>40)throw Error('BGRA')}
     else {
       const n=meta.getUint32(4,true)/4
       if(Math.abs(Number(pts)*0.048-samples)>2)throw Error('PCM clock '+pts+' '+samples)
       const pcm=new Int16Array(heap.buffer,256,n*2)
       if(i>=2)for(let j=0;j<n;j++)if(pcm[2*j]!==pcm[2*j+1])throw Error('Mono expansion')
       for(const value of pcm)peak=Math.max(peak,Math.abs(value))
       samples+=n
     }
   }
   svc.close(id)
   await waitFor(end)
   if((i!==1 && !peak) || end<995000 || end>1050000)throw Error('clock or empty signal '+end)
   if(video!==24 || (i===1?samples!==0:Math.abs(samples-48000)>2048))throw Error('drain '+video+' '+samples)
   console.log(name,video,samples,end,Math.round(performance.now()-start))
 }
 postMessage('PASS')
} catch(e){postMessage(String(e)+' '+e.stack)}
""")
    SimpleHTTPRequestHandler.extensions_map.update({".mjs":"text/javascript",".js":"text/javascript",".wasm":"application/wasm"})
    class SharedHandler(SimpleHTTPRequestHandler):
        def end_headers(self):
            self.send_header("Cross-Origin-Opener-Policy","same-origin")
            self.send_header("Cross-Origin-Embedder-Policy","require-corp")
            super().end_headers()
    server=ThreadingHTTPServer(("127.0.0.1",0),partial(SharedHandler,directory=directory))
    Thread(target=server.serve_forever,daemon=True).start()
    try:
        with sync_playwright() as pw:
            browser=pw.chromium.launch(channel="chrome",headless=True,args=["--mute-audio"])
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
