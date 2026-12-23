import {AudioResampler} from 'corekit-resampler'
import {installMovie} from 'corekit-movie'
export function open(module, query, host) {
  const m = module.instance()
  const fs = m.FS
  if (!fs || m.yukaMounted) throw Error("A fresh Emscripten FS is required")
  installMovie(m, host, AudioResampler)
  m.yukaMounted = true
  fs.mkdir("/game")
  fs.mkdir("/user")
  for (const [id, path] of host.paths.entries()) {
    const archive = /^(data[0-9]+\.ykc|dat[0-9]+\.dat)$/i.test(path)
    const movie = /\.(mpg|mpeg)$/i.test(path) && !/[\\:\0]/.test(path) &&
      path.split('/').every(s=>s && s!=='.' && s!=='..')
    if (!archive && !movie) continue
    const size = host.files[id].size
    if (!Number.isSafeInteger(size) || size < 24) throw Error("Invalid archive size")
    const parts = path.split('/')
    const file = parts.pop()
    const parent = parts.length ? '/game/'+parts.join('/') : '/game'
    if (parts.length) fs.mkdirTree(parent)
    const node = fs.createDataFile(parent, file, new Uint8Array(), true, false)
    node.usedBytes = size
    node.stream_ops = {...node.stream_ops, read(stream, buffer, offset, length, position) {
      const n = Math.min(length, Math.max(0, size - position))
      if (n && host.readAt(id, position, buffer.subarray(offset, offset+n)) !== n)
        throw Error("Short archive read")
      return n
    }}
  }
  const names = host.paths.filter(path => /\.mp4$/i.test(path) &&
    !/[\\:\0\r\n]/.test(path) && path.split('/').every(s=>s && s!=='.' && s!=='..'))
  if (names.length) fs.writeFile('/game/.mp4-paths', new TextEncoder().encode(names.join('\n')))
  // The host supplies a licensed CJK font. Never persist it with saves.
  let font = host.yukaFont
  if (!(font instanceof Uint8Array)) {
    const index = host.paths.findIndex(path=>/^yuka\.tt[fc]$/i.test(path))
    const length = host.files[index]?.size
    if (!Number.isSafeInteger(length) || length < 1 || length > 64*1024*1024)
      throw Error("Supply a CJK font as yuka.ttf or yuka.ttc")
    font = new Uint8Array(length)
    if (host.readAt(index,0,font) !== length) throw Error("Short font read")
  }
  fs.writeFile("/user/yuka.ttf", font)
  const previous = new Map()
  for (const [name, bytes] of host.saves) {
    if (!/^save\/[a-f0-9]{16}\/[a-zA-Z0-9_-]+\.[a-zA-Z0-9]+$/.test(name)) continue
    fs.mkdirTree("/user/"+name.split("/")[1])
    fs.writeFile("/user/"+name.slice(5), bytes)
    previous.set(name, bytes.slice())
  }
  function flush() {
    for (const id of fs.readdir("/user").filter(x=>/^[a-f0-9]{16}$/.test(x))) {
      const directory = "/user/"+id+"/"
      for (const file of fs.readdir(directory)) {
        if (!/^[a-zA-Z0-9_-]+\.[a-zA-Z0-9]+$/.test(file)) continue
        const key = "save/"+id+"/"+file
        const data = fs.readFile(directory+file)
        const old = previous.get(key)
        if (old?.length === data.length && data.every((v,i)=>old[i]===v)) continue
        host.write(key, data.slice())
        previous.set(key, data)
      }
    }
  }
  return module.openPortableSession(host, {userFiles:["save/"],audio:true,periodic:true,flush})
}
