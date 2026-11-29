# LoveDere compatibility

The supplied `LoveDere.exe` identifies Yuka System and opens `Start.yks`.
Its five `DATnn.dat` files have the `YKC001` signature, with `YKS001` scripts,
`YKG000` images and Ogg Vorbis sounds. The title identifies version 1.02.
Archive names, Shift-JIS bytes and original directory order remain unchanged.
The source directory is read-only throughout packaging and testing.

## Android package

The full build uses `org.yukars.lovedere`, versionName 0.3.1 / versionCode 12,
ARM64 and x86_64, minimum Android 8.0, and the existing development signer.
It includes the five independently compressed archives and their small original
directory indexes, plus the supplied opening movie converted to H.264/AAC.
It reads directly from APK assets using the same bounded block storage as 0.3.0.
The original EXE, loader DLLs, user saves and full injector configuration are excluded.

The EXE contains one icon, RT_ICON 1 in group 220, 32x32. This exact image is
selected explicitly; its RGBA SHA-256 is
`1c56d7919369e49c4227f947ba272ce218c27ad577452bf3b21ea5899752794f`.

```powershell
$game = 'D:\gal\らぶでれーしょん！【生肉】 (1)\らぶでれーしょん！\SMEE\らぶでれーしょん！'
$bundle = 'D:\yuka-rs-work\bundled-lovedere\assets'
python .\android\prepare-game.py $game $bundle --profile lovedere --storage apk-blocks
python .\android\prepare-video.py $game $bundle --movie lovedere_act01.mpg
.\android\build.ps1 -BundleDirectory $bundle -IconExecutable (Join-Path $game 'LoveDere.exe') -IconResourceId 1
```

Explicit tool/cache arguments can reuse an existing SDK/NDK and Cargo target;
see [toolchains](toolchains.md). Resource storage and upgrade limits are described
in [Android storage](android-storage.md).

## Runtime and original interface

Story entry is `yks\common\common.yks`, rather than Loverable's root script.
The host installs this game's original protagonist strings, dialogue layout,
sound groups and menu bindings before entering the story. Title and menus do not
execute or mark story instructions as read.

The frontend loads LoveDere's own `ld_*` / `option_*` artwork and original sprite
crops. It implements the title, name entry, message controls, choices, eight option
pages, four read-only acquired-word pages, save/load and history. Extras follow
the original progress flags: five character pages, CG variants, scene replay styles
and twenty music tracks. Synthetic catalogue discovery never publishes unlocks
to the live game. The auto/skip icon follows the original nine-frame, 2400 ms loop.

LoveDere uses voice slots 10-19; SE slots 20/21/99/150 are excluded from voice
handoff. A new page's first voice stops the previous page before playing, while
same-page chorus remains possible. Audio groups and aggregate voice controls use
the original flags 20-32, including synchronization of character gains.

This game stores transparency rather than opacity in YKG mask planes: 0 is opaque,
255 is transparent, and intermediate values require `255-value`. Both ordinary
image planes and separate alpha-only masks in GraphicLoad calls use this rule.
The later two game profiles retain their existing mask interpretation. Mask
resource paths survive JSON/native saves and are recomposed when restored.
The external-mask regression checks all 480,000 pixels of a real scene, including
6,214 antialiased intermediate values, and compares restored layer RGBA bytes.
Static Sprite creation and the original menu area registrations are implemented
for replay scripts; arbitrary unknown host commands still stop with their position.
Normal story animations also support the original flags-4 forward-once mode, while
flags 2 loops. Completed transparent chapter-card children are reclaimed so they
cannot permanently block saving. All 46 normal story sprite sources were checked.
Five original credit rolls complete using native TimerGet millisecond semantics;
timer polling yields to the host in ordinary and fast modes. GraphicFilter mode 0
creates the original normal empty layer, and five-argument GraphicScroll preserves
the distance/speed parameter and final coordinates. Message-window and speaker
movement survive both native and JSON saves, with Android controls following the window.

The acquired-word notification executes the real `sys_massage` helper, including
its original image, separate text rectangle, colors, font size and key wait. The
full KeyWaitFunction bitmask is kept in the existing native field at state+0x154;
the original default is 0x7ff. Zero disables menus/saving during the notification.
It does not become an ordinary dialogue history entry, and clicking completes
the script and restores the prior functions. No test-only production entry point
is needed to exercise this behavior.

## Text and saves

Despite the source directory's label, the supplied story contains translated text
encoded with substitute Shift-JIS characters. The enabled PC injector's source
and target tables contain 1138 unique characters each. Only this reversible table
is included in the signed manifest. JNI translates user-visible text and restores
entered names/comments before encoding native saves. VM values, script data,
voice/resource paths and saved script positions remain original.

System.dat uses a 0x68-byte header, unlike the later games' 0x7c layout. The codec
preserves either layout and opaque data. New LoveDere slots use the original 80x60
24-bit BMP thumbnail. Pages retain the native page*10+row numbering, with automatic
slot 001 protected, previous choice slot 000 and quick slot 999. Native saves keep
their original binary format and nested selection state; they are not JSON wrappers.

## Validation and limits

Static validation passed for 278 YKS scripts, 10,310 YKG containers and 18,425 Ogg
capture patterns, with 419,010 script instructions and no reported format failures.
This validates structure, not a full playthrough. A real runtime test advanced
1500 pages across both prologues into common story. Tests also cover original PC
slot load/resave/reload/continuation, new slots in external-mask scenes, 0x68 settings
roundtrips and persistence, all voice preview resources, aggregate gains and Android
stop-before-play events.
The conservative call graph audit covers 218 reachable story/helper scripts.
Thirty-one absent HP costume mask references are confined to the supplied corpus's
unassigned Flag499==1 branch; no substitute resources or silent failure fallback
were introduced for those references.

The Android host uses installed Android fonts for dynamic text. Menu entrance
transitions and some multi-frame sequences retain the existing host's approximations;
the use of original artwork does not establish frame-by-frame equivalence with the
PC executable or completion of every route. Native thumbnails contain rendered game
layers. No translation DLL or PC executable is run on Android.

Local source-specific proofs and screenshots are kept in the ignored
`evidence/lovedere/` directory. Final APK/device results are recorded in
[Android testing](../android/TESTING.md).
