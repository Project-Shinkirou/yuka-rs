// Exercise only path grants, persistence and bridge options. No game or VM.
import assert from 'node:assert/strict'
import {open} from './target/adapter.mjs'
import {installYukaMovie} from './target/movie.mjs'
const directories = new Map()
const files = new Map()
const entries = []
let stream
const fs = {
  mkdir(path){ directories.set(path, []) },
  mkdirTree(path){ directories.get('/user').push(path.split('/').pop()); this.mkdir(path) },
  createDataFile(dir, path){ entries.push(dir+'/'+path); stream={};return stream },
  writeFile(path, bytes){
    const i = path.lastIndexOf('/')
    if (!files.has(path)) directories.get(path.slice(0,i)).push(path.slice(i+1))
    files.set(path, bytes.slice())
  },
  readFile(path){ return files.get(path) },
  readdir(path){ return directories.get(path.replace(/\/$/,'')) }
}
const m = {FS:fs}
const module={installYukaMovie,instance:()=>m,openPortableSession:(_,opts)=>opts}
const writes=[]
const name='save/0123456789abcdef/savedata.001'
const host = {paths:['../dat1.dat','unrelated.dat','../movie.mpg','movies/../bad.mpeg','movies/test.mpg'],files:[{},{},{},{},{size:48}],readAt:(id,offset,dst)=>{assert.equal(id,4);assert.equal(offset,46);return dst.length},yukaFont:new Uint8Array(),saves:new Map([[name,Uint8Array.of(1)],['save/../escape',Uint8Array.of(1)]]),write:(...args)=>writes.push(args)}
const options = open(module,null,host)
assert.deepEqual(entries,['/game/movies/test.mpg'])
assert.equal(stream.stream_ops.read(null,new Uint8Array(8),0,8,46),2)
assert.equal(stream.stream_ops.read(null,new Uint8Array(8),0,8,48),0)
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
