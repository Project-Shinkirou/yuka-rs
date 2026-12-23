param([Parameter(Mandatory)][string]$Kit,[switch]$Web,[switch]$Check,[switch]$AndroidArm64,[string]$LinuxDistro)
$ErrorActionPreference = 'Stop'
$Kit = (Resolve-Path -LiteralPath $Kit).Path
if ((git -C $Kit rev-parse HEAD) -ne 'b521f323d8ae3d6fedbe38d842fab1955886271f') { throw 'Wrong CoreKit revision' }
$lockPath = Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'shinki-new-build.lock'
$handle = [IO.File]::Open($lockPath,'OpenOrCreate','ReadWrite','None')
Push-Location $PSScriptRoot
try {
    python -X utf8 prepare.py $Kit
    if ($LASTEXITCODE) { throw 'Preparation failed' }
    if ($AndroidArm64) {
        $debugBefore = $env:CARGO_PROFILE_DEV_DEBUG
        try {
            $env:CARGO_PROFILE_DEV_DEBUG='0'
            cargo ndk -t arm64-v8a --platform 26 build --offline --locked -j2
        } finally {
            $env:CARGO_PROFILE_DEV_DEBUG=$debugBefore
        }
    } elseif ($LinuxDistro) {
        $linuxKit = wsl -d $LinuxDistro --exec wslpath -a ($Kit.Replace('\','/'))
        if ($LASTEXITCODE) { throw 'Could not resolve WSL kit path' }
        wsl -d $LinuxDistro --exec python3 linux.py $linuxKit
    } elseif ($Web) {
        $em = if ($env:EMSDK) { Join-Path $env:EMSDK 'upstream/emscripten' } elseif ($env:SCOOP) { Join-Path $env:SCOOP 'apps/emscripten/current/upstream/emscripten' } elseif (Get-Command em++ -ErrorAction SilentlyContinue) { Split-Path (Get-Command em++).Source } else { Join-Path (Split-Path (Split-Path (Get-Command scoop).Source)) 'apps/emscripten/current/upstream/emscripten' }
        if (Test-Path "$em/em++.exe") {
            $env:PATH="$em;$em/../bin;$env:PATH"
            $env:EM_LLVM_ROOT=(Resolve-Path "$em/../bin").Path
            $env:EM_BINARYEN_ROOT=(Resolve-Path "$em/..").Path
        }
        $env:EM_CACHE=Join-Path $PSScriptRoot 'target/emcache'
        $env:EMCC_USE_NINJA='1'
        $env:EMCC_CORES='2'
        $env:BINARYEN_CORES='2'
        $bridge = Join-Path $Kit 'Source/SDK/shinki-emu-browser'
        $headers = Join-Path $Kit 'Source/FamilyApi/shinki-emu-abi/include'
        $target = 'wasm32-unknown-emscripten'
        $dest = "target/$target/debug"
        if ($Check) {
            cargo check --locked --offline -j2 --target $target
            if ($LASTEXITCODE) { throw 'Web check failed' }
            return
        }
        cargo rustc --locked --offline -j2 --target $target --lib --crate-type staticlib
        if ($LASTEXITCODE) { throw 'Web compilation failed' }
        em++ -O1 -fwasm-exceptions -sSTACK_SIZE=4194304 -std=c++17 "-I$headers" "$bridge/session.cpp" "$bridge/movie.cpp" "$dest/libshinki_emu_yuka_rs.a" --no-entry -sMODULARIZE -sEXPORT_NAME=createCore -sENVIRONMENT=worker -sALLOW_MEMORY_GROWTH -sFORCE_FILESYSTEM '-sEXPORTED_FUNCTIONS=_malloc,_free,_shinki_emu_query' '-sEXPORTED_RUNTIME_METHODS=UTF8ToString,HEAPU8,FS' -o "$dest/core.js"
        if ($LASTEXITCODE) { throw 'Web link failed' }
        Get-Content "$dest/core.js","$bridge/bindings.js","$bridge/portable.js" | Set-Content "$dest/module.mjs" -Encoding utf8NoBOM
        Copy-Item "$dest/module.mjs" "$dest/yuka_worker.js"
        Copy-Item "$dest/core.wasm" "$dest/yuka_worker_bg.wasm"
        node bundle.cjs $Kit
        if ($LASTEXITCODE) {throw 'Movie bundle failed'}
        node --check "$dest/module.mjs"
    } elseif ($Check) {
        cargo check --locked --offline -j2
    } else {
        cargo build --locked --offline -j2
        if ($LASTEXITCODE) { throw 'Native compilation failed' }
        python -B verify.py $Kit target/debug/shinki_emu_yuka_rs.dll
    }
    if ($LASTEXITCODE) {throw 'Check failed'}
} finally {
    Pop-Location
    $handle.Dispose()
}
