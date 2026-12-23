// Exercise only path grants, persistence and bridge options. No game or VM.
import assert from 'node:assert/strict'
import {open} from './adapter.js'
const directories = new Map()
const files = new Map()
const entries = []
const fs = {
  mkdir(path){ directories.set(path, []) },
  mkdirTree(path){ directories.get('/user').push(path.split('/').pop()); this.mkdir(path) },
  createDataFile(dir, path){ entries.push(path); return {} },
  writeFile(path, bytes){
    const i = path.lastIndexOf('/')
    if (!files.has(path)) directories.get(path.slice(0,i)).push(path.slice(i+1))
    files.set(path, bytes.slice())
  },
  readFile(path){ return files.get(path) },
  readdir(path){ return directories.get(path.replace(/\/$/,'')) }
}
const m = {FS:fs}
const module={instance:()=>m,openPortableSession:(_,opts)=>opts}
const writes=[]
const name='save/0123456789abcdef/savedata.001'
const host = {paths:['../dat1.dat','unrelated.dat'],files:[],yukaFont:new Uint8Array(),saves:new Map([[name,Uint8Array.of(1)],['save/../escape',Uint8Array.of(1)]]),write:(...args)=>writes.push(args)}
const options = open(module,null,host)
assert.deepEqual(entries,[])
assert.equal(options.audio,true)
assert.equal(files.size,2)
options.flush()
assert.equal(writes.length,0)
fs.writeFile('/user/'+name.slice(5),Uint8Array.of(2))
options.flush()
options.flush()
assert.deepEqual(writes,[[name,Uint8Array.of(2)]])
assert.throws(()=>open(module,null,host),/fresh/)
console.log('worker grant and writeback checks passed')
