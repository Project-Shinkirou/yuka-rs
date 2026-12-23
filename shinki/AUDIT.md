# Yuka port audit
Upstream https://github.com/kesmeey/YUka-Rs 276b1b2bb5622379e2e64c96615d12d0dd063471 (0.3.1 GPL-3.0-only). Preserve LICENSE, THIRD_PARTY_NOTICES.md and corresponding source. Development candidate. CoreKit c727bf162d479431254d859184dfad5d27778a6a v4 layout 2. Plugin yuka-rs / yuka-system.
No numbered DAT, YKC or YKS samples found in the local library. No original, standalone or packaged gameplay comparison possible. No measured game branch totals.

|Path|Upstream baseline|Host gap|
|---|---|---|
|archive.rs|numbered data*.ykc or DAT*.dat, YKC001/002 with two NULs, LE32 at 16/20 bounds a table of 20-byte name offset/length, payload offset/length, reserved records|require indexed script, reject malformed input|
|script.rs YKS001|Call with arguments, Label, Target|reuse parser and VM, all branches unobserved|
|runtime.rs|drive, tick, advance, unsupported operations report failure|clock and cancellation|
|desktop.rs|800x600 software layers and fontdue text|frame leases, font supply|
|runtime/persistence.rs|game_id, choose, save/load, pause|host writable paths|
|sound_android.rs and runtime/movie.rs|command generation and completion|PCM, movie playback|
|desktop.rs and android.rs|platform input and menus|unified input and worker|

## Build and review

Use PowerShell 7 and the reviewed CoreKit checkout. From the producer root run
`./shinki/build.ps1 -Kit ../.worktrees/codex/corekit-portable` for Windows x64 or append
`-Web` for Emscripten. Each invocation takes the workspace shinki-new-build.lock
with FileShare.None, releases only its own handle, and uses offline Cargo -j2.
Run `node shinki/worker-test.mjs` and
`python -B shinki/verify.py ../.worktrees/codex/corekit-portable` for metadata checks.
After a verified build, `python shinki/package.py x86_64-pc-windows-msvc` or
`python shinki/package.py wasm32-unknown-emscripten` creates a local-only
ZIP in shinki/target. No release identity, receipt or publication is implied.

The generated crate selects YUka-Rs software composition and the Android
command-based media and persistence paths without JNI or a native window.
prepare.py reads the pinned source tree, strips the desktop window loop, retains
choice hit testing, and allows CoreKit-compatible serde/serde_json patch releases.
The lockfile fixes actual resolutions. No engine source edits. The native ABI and
lease/session scaffolding derive from Project-Shinkirou/ShinkiEMU
cac5153548799df73fe255dc852dc4f1f67525a4 Source/Examples/shinki-emu-tilefix
(MIT OR Apache-2.0). Retain those notices with the GPL-3.0-only combined work.
Do not redistribute without dependency notices, source and release review.

Runtime inputs are numbered raw archives. Android APK manifests require an
installer and are excluded. Probe parses the entry script without running it.
Profile order follows src/android.rs (all Dousei routes when PLAY_SCRIPT is
absent, Lovedere common+PROLOGUE_A, normal root), then the desktop demo entry.
CJK font from host data/yuka.ttf or platform path. Web requires host.yukaFont
or a user-provided yuka.ttf/ttc and a 48 kHz audio worklet with acknowledgements.
No font is bundled. Input uses primary displayed-frame clicks, Enter/Space,
digits 1-9, F5/F9 native slot 1 and pause. No original menu, extras frontend,
route dispatcher or video playback. Movie completion reports failure upstream.
Audio uses upstream grouped volume/events and Lewton mono/stereo Vorbis,
nearest-neighbor resampling and CoreKit host PCM progress. No headless session
or game run. Browser maps numbered archives via host.readAt and flushes
save/<game-id>/ files, excluding cached audio. Deletion sync remains unverified.

## Verification checkpoint

Windows x86_64-pc-windows-msvc and wasm32-unknown-emscripten built locally
with rustc 1.100.1. Emscripten 6.0.6 uses Wasm exceptions. Native DLL query,
v3 rejection, descriptor and package integrity passed. Manager 263ebc0b
core-distribution and metadata libraries verified isolated preview, staging,
apply, readback and selection using the unchanged choices function and a
family-level YKC detection record. Run intake.py under the build lock with
the prebuilt Manager checkout and Windows ZIP. A separate Manager headless
empty-directory check used nullaudiodevice and returned unrecognized as
expected. This is no gameplay or PCM clock test.

Use check_web.py with the Manager checkout and Web ZIP. Chrome loaded the
real Wasm through the unmodified Manager worker loader and checked the layout,
callbacks and adapter exports. The desktop package installer rejects the
Web target. Node checks path filtering and save writeback independently.
No game boot, rendering, input, save compatibility or audio timing measured.
Other native target builds and runtime acceptance remain unverified.
