# Yuka port audit
Upstream https://github.com/kesmeey/YUka-Rs 276b1b2bb5622379e2e64c96615d12d0dd063471 (0.3.1 GPL-3.0-only). Preserve LICENSE, THIRD_PARTY_NOTICES.md and corresponding source. Development candidate. CoreKit b521f323d8ae3d6fedbe38d842fab1955886271f v4 layout 2. Plugin yuka-rs / yuka-system.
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

## Native CI

The 0.1.0 release used the original adapter commit 37b5408e59b3716995643a517486c5b9ad631385.
Its tag, existing archives and upstream attribution remain unchanged.
The proposed 0.3.1-shinki-1 release uses the upstream Cargo version at
276b1b2bb5622379e2e64c96615d12d0dd063471 on main. The upstream repository
published no tags at review time. The release attribution records sequence 1
for the first fork-format release. CoreKit derives the canonical package
identity from this attribution and the exact adapter commit.

The new Android x86_64 path shares the ARM64 session, software compositor,
input, persistence and PCM paths. Both Android builds require an NDK linker
for the requested ABI. Cross builds skip loading the ELF on the build host.
This does not certify game rendering, audio output or emulator compatibility.

The CoreKit workflow checks Windows x64 on pull requests.
Manual checks select one of Windows x64, Linux x64, Android arm64,
Android x86_64 and Web. Only the reviewed release tag stages all five
for publication. CoreKit validates the browser bundle against the tracked
adapter. Its movie dependencies are bundled into the worker bindings.
Use `git submodule update --init .shinki/sdk` to obtain the exact runtime SDK.
The CI tools pin is independent of the SDK recorded by the original release.
From the repository root, run
`python .shinki/core-ci.py --mode standalone --target x86_64-pc-windows-msvc --out shinki/target/ci`
on a machine with the target toolchain. This runs host checks and writes the
locked Cargo build log for the shared dependency and license closure.
No native archive is generated or published by the local browser packager.

## Build and review

Use PowerShell 7 and the reviewed CoreKit checkout. From the producer root run
`./shinki/build.ps1 -Kit .shinki/sdk` for Windows x64 or append
`-Web` for Emscripten. Each invocation takes the workspace shinki-new-build.lock
with FileShare.None, releases only its own handle, and uses offline Cargo -j2.
Run `node shinki/worker-test.mjs` and
`python -B shinki/verify.py .shinki/sdk` for metadata checks.
After a verified browser build, `python shinki/package.py wasm32-unknown-emscripten` creates a local-only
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
digits 1-9, arrows, Escape or secondary click, F5/F9 and pause. F5 writes
savedata.999. F9 prefers .999 then .099, as in MainActivity. Previously written
.001 remains available in the manual load menu.
Audio uses upstream grouped volume/events and Lewton mono/stereo Vorbis,
nearest-neighbor resampling and CoreKit host PCM progress. No headless session
or game run. Browser maps numbered archives via host.readAt and flushes
save/<game-id>/ files, excluding cached audio. Deletion sync remains unverified.

## Verification checkpoint at f679e605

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
At that checkpoint other native targets were unverified.

## Frontend and movie coverage

The desktop host's PlayUi and software renderer supply menus, native slot
selection and hit testing. The generated crate retains the upstream actions,
substituting the Android native save codec and slot names for desktop JSON.
The title VM stays paused. Start, load, resume and title transitions share the
same dispatcher in the native worker and cooperative Web pump.

|Original path|Candidate mapping|Remaining gap|
|---|---|---|
|FdOriginalFrontend and MainActivity.drawOriginalDousei|Original YKG title, five hero buttons and three variants each, Runtime::restart_dousei, play_title_audio and play_route_audio|Name changes require WindowService WINDOW_MODAL with MODAL_TEXT_INPUT. Web lacks the modal provider.|
|LovedereFrontend.drawTitle|Original title sprites and action geometry, VM restart, original global flags|Native WindowService prompts before New Game. Five-page CG and replay catalogue, music, hair and costume controls follow LovedereExtrasMenu. LovedereSettingsMenu flag groups and detents use desktop menu rendering. Web lacks the name prompt. Manager player.js confirmPrompt supports button answers and mappedKey forwards virtual keys. Neither returns committed IME text. A shared text modal provider is required for parity with WINDOW_MODAL / MODAL_TEXT_INPUT. Original settings skins, hover and fullscreen controls remain host gaps.|
|DouseiExtrasMenu|Original page, style, thumbnail, music, image and replay calls. Runtime::extras_info and extras_image enforce original progress.|Hover, navigation confirmations and complete replay return flow unverified.|
|Settings|Runtime::update_settings for text and automatic wait values within profile ranges|LoveDere also exposes voice groups and radio flags. Host fullscreen stays outside the VM.|
|Runtime::movie_request|Wait until completion, pass request ID to complete_movie once on EOF, skip or error. Pause suspends pulls. Reuse the same PCM producer for audio and video.|Decoder availability varies by host. No real movie observed.|

CoreKit Source/SDK/shinki-emu-sdk/src/video/mpeg.rs provides synchronous
MpegProgramStreamDecoder for raw MPEG-1 PS and MP2 on a worker. poll Opened,
then request_next/poll bounded batches. DecodedMediaPacket carries relative
microsecond PTS, BGRA8 and stereo i16. PcmQueue mixes 48 kHz audio, then
HostAudioSink reports played_frames relative to the first accepted batch.
The CoreKit PCM stream remains active for silent sequences. Skip drops the
decoder and calls flush. Flush cannot retract already consumed samples.

AndroidMovieHost.localMovie can also use movies/<stem>.mp4 or a sibling MP4.
Windows delegates these to VideoDecoderWorker::open_preferred_bytes with
the SDK's private temporary staging, automatic cleanup and platform fallback.
video/platform.rs requires a PlatformHostClient outside Windows. The v4
OpenRequest has no such service and the browser bridge cannot spawn that
decoder thread. Web uses CoreKit browser-movie instead. The Worker bundles
installMovie, indexes only granted MP4 names and feeds BrowserMovieDecoder
via synchronous readAt. Pull up to four packets per tick, yield on pending,
use PCM generation 1 and drop on cancellation. Fall back to the original
MPEG PS before the first MP4 packet on unsupported open. No mid-stream
restart, seeking or archive MP4 access. AudioResampler from the pinned
Mediabunny distribution converts 32 and 44.1 kHz input. The SDK accepts
mono/stereo at those rates and at 48 kHz. Output is 48 kHz stereo. Video-only
sources still use the existing PCM clock.

Use a clean checkout of the pinned kit. Run
`npm ci --prefix shinki/movie-tools --ignore-scripts --no-audit --no-fund`
before the local PowerShell Web build. The CoreKit Web entry installs the
same locked tools and runs bundle.cjs before worker-test.mjs.
The ZIP includes Mediabunny MPL-2.0 license, package metadata and source.
check_web.py requires ffmpeg and Chrome. It opens the packaged adapter
up to the session boundary, then exercises its JS service with generated
one-second H.264 B-frame MP4 clips with 48 kHz stereo, 32/44.1 kHz mono AAC
and no audio. It uses SharedArrayBuffer views under COOP/COEP and checks
cancellation during open and after pre-roll, BGRA, monotone PTS, PCM packet
positions within two output frames, nonzero PCM and equal mono channels.
The clocked null sink schedules delivery and drain by performance.now()
without opening a device.
AAC padding is included in counts. This does not measure device latency.
It does not run the Rust movie loop or verify audiovisual sync in a game.
No APK manifest, Android MediaPlayer, system browser, external transcoder,
game-specific replacement movie or private host service is introduced.

## Frontend candidate checks

Windows x64 and Emscripten built with the same kit and toolchains as above.
The native descriptor, v4 query, v3 rejection and Worker grant checks passed.
Run cargo test --offline --locked -j2 --lib _contract:: in shinki under the
workspace lock for the three non-game tests (route hit gaps, quick/manual
slot isolation and movie path confinement). All three passed. Clippy
completed with warnings. No game or actual movie was available.

## Additional native candidates

For Android arm64 use cargo-ndk with ANDROID_NDK_HOME set, plus
-AndroidArm64 on build.ps1. Tested with NDK 30.0.16248370, platform 26.
The Manager minimum API remains 28. This raw-data ABI plugin excludes
the upstream Android installer JNI module. The ELF exports shinki_emu_query,
requires only libc, libdl and libm and uses 16 KiB LOAD alignment. No
Android device installation or runtime test.

For Linux x86_64 use -LinuxDistro Arch with a Rust-enabled WSL distribution
and its offline Cargo cache. To use a separate cache, pass the Linux path
as YUKA_LINUX_CARGO_HOME via WSLENV. linux.py builds from copied sources
in a temporary directory and queries the ABI before staging the ELF.
The native CI entry accepts both Android ABIs (aarch64-linux-android and
x86_64-linux-android), x86_64-unknown-linux-gnu and x86_64-pc-windows-msvc.
The Windows Manager intake check only covers the Windows package.
No mobile or Linux platform MP4 decoder is wired in this candidate.

The Arch x86_64 build passed dlopen, query v4 layout 2, rejection of v3
and descriptor checks. Its highest imported glibc symbol version is
GLIBC_2.35. Dynamic inputs are libgcc_s.so.1, libm.so.6, libc.so.6 and
ld-linux-x86-64.so.2. Older distributions have not been validated.
