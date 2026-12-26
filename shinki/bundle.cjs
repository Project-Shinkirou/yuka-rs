const fs = require("node:fs")
const path = require("node:path")
const assert = require("node:assert/strict")
const kit = path.resolve(process.argv[2])
const tools = path.resolve(process.env.COREKIT_MOVIE_TOOLS || path.join(__dirname,"movie-tools"))
const modules = path.join(tools,"node_modules")
const src = path.join(modules,"mediabunny")
const pkg = require(path.join(src,"package.json"))
assert.equal(pkg.version,"1.66.8")
assert.equal(pkg.license,"MPL-2.0")
assert.equal(require(path.join(tools,"package-lock.json")).packages["node_modules/mediabunny"].integrity,
  "sha512-/1FZuI/nWLOxvDSNTyTh5dYaVenQvAzfBm3c+jkVCiaPeuR1rSoEKS5plM8l8cJxp2TLD3BhNNtYVp4lHkh4Og==")
const build = require(path.join(modules,"esbuild"))
assert.equal(build.version,"0.25.12")
const dest = path.join(__dirname,"target","mediabunny")
fs.mkdirSync(dest,{recursive:true})
for (const item of ["src","LICENSE","package.json"])
  fs.cpSync(path.join(src,item),path.join(dest,item),{recursive:true})
build.buildSync({entryPoints:[path.join(__dirname,"movie.js")],format:"iife",globalName:"yukaMovie",
  footer:{js:"export const installYukaMovie = yukaMovie.installYukaMovie;"},legalComments:"inline",platform:"browser",
  bundle:true,nodePaths:[modules],alias:{"corekit-resampler":path.join(src,"dist/modules/src/resample.js"),"corekit-movie":path.join(kit,"Source/SDK/shinki-emu-browser/movie.js")},
  outfile:path.join(__dirname,"target","movie.mjs")})
fs.copyFileSync(path.join(__dirname,"adapter.js"),path.join(__dirname,"target","adapter.mjs"))
if (process.argv.includes("--worker-test")) process.exit(0)
const dir = path.join(__dirname,"target","wasm32-unknown-emscripten","debug")
const bridge = path.join(kit,"Source/SDK/shinki-emu-browser")
const parts = [path.join(dir,"core.js"),path.join(bridge,"bindings.js"),
  path.join(bridge,"portable.js"),path.join(__dirname,"target","movie.mjs")]
fs.writeFileSync(path.join(dir,"module.mjs"),parts.map(f=>fs.readFileSync(f,"utf8")).join("\n"))
