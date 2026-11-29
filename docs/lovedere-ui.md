# LoveDere original Android interface

This profile uses the supplied `LoveDere.exe` and `DAT01.dat`–`DAT05.dat` read-only.
It is a Yuka game: the archives are YKC001, the scripts YKS001 and the artwork
YKG000. Its UI assets and layout differ from Loverable and Dousei; those games'
blue/pink option artwork and settings flag IDs are not reused for this profile.

## Title and message window

`LovedereFrontend` composes `ld_newtitle2` and `ld_newtitle` at (0,0), then
`ld_newtitlebt` at (288, 280 + 54 × button). Normal sequences are 0–4 and hover
sequences 5–9, with extras gated by the native catalogue. These coordinates come
from `yks\title\title_main.yks`.

The original name screen is `ld_namebace`; family and given names occupy
(134,265,239,48) and (428,265,239,48). The original globals are GlobalString 19
and 20. Its YES/NO targets are (421,361,122,38) and (553,361,122,38).

`createText.yks` places `ld_window` at (0,408), the speaker at (13,411) and the
dialogue at (32,466). `createFont.yks` specifies 28-pixel body text and a
40-pixel line advance. The original window side buttons use `ld_winbt` and
`ld_winalt`; the top menu uses `ld_optalt` and `ld_optbt1`. The independent window
opacity affects the window plane and leaves controls opaque.

The Auto/Skip indicator at (411,420) uses the original `mode_icon` frames. Each
sequence has nine frames with source rows 4,3,2,1,0,1,2,3,4: 50 ms per frame,
except the central frame held for 2000 ms, giving a 2400 ms cycle. This is not the
Dousei twelve-frame animation.

## Settings, saves and history

`OriginalAssets.loadLovedere` and `OriginalSettingsAssets.loadLovedere` load only
LoveDere's corresponding original images. Existing menu host interfaces delegate
to LoveDere-specific draw and input handlers. The eight option pages retain the
original full-screen backgrounds, sidebar, radio controls, ten volume/speed
detents, page tabs and eleven voice sample buttons.

The volume flags are GlobalFlag 20 (BGM), 21 (SE), 22–31 (voice groups) and 32
(all voice). The displayed master voice page uses 32,30,31; female page 1 uses
22,24,25,23; female page 2 uses 26,27; male uses 28,29. Master 30 changes 28–29,
31 changes 22–27, and 32 changes 22–31. Sample IDs follow `opt_vo_test.yks` 0–10.
Text speed uses 54,48,…,0 ms; Auto delay uses 7200,6400,…,0 ms. Default values
are verified separately by the runtime profile, including 24/3200 for text/Auto.

Save/load pages use `option_svbace` / `option_ldbace`, the four original item
states, sixty page-button states, 20 pages and five rows. Slots retain the
original `page * 10 + row` numbering. Confirmation prompts use `ld_yn*` artwork;
the save comment field is at (302,295,360,24). History uses `ld_back`,
`ld_bacbtn` and `ld_bacicon`, original button coordinates, scrolling and voice
callbacks.

The four communication-word lists use `m_CommuWd` through `m_CommuWd04`.
They are read-only in the original scripts: navigation has character tabs and
Return, but no word-editing controls. The lists read story Flag banks 500–504,
700–704,800–804,600–604 respectively; Flag 552 selects the background variant.
These must not be confused with GlobalFlag settings.

`LovedereExtrasMenu` renders the original five gallery pages and thumbnail hover
states, original appearance controls, twenty music buttons and music transport
controls. Native catalogue gates determine whether a CG or replay is actionable.
The Android Back action leaves a full-screen CG; normal taps advance through the
native list of variants and return after its final image.

## Fidelity boundary and verification

The interface loads the original game images and uses their script coordinates.
This does not establish frame-by-frame equivalence to the PC executable. The
title's opening logo sequence and menu transition sequences are presented at their
stable final state; the history voice icon uses its first frame. Font rasterization
uses Android's Japanese-capable fonts rather than the Windows MS font renderer.
Auto/Skip mode indicators do retain their complete original timing sequence.

`LovedereInstrumentation` checks the twelve settings/word-list pages, original
hit targets, volume and text detents, voice sample ordering, original 0x68
System.dat persistence, save-page addressing, history controls and actual Activity
touch interaction. Test saves are separate from user saves. Detailed pass/failure
results and APK-level validation belong in `android/TESTING.md` after execution.

The EXE has one icon group (220, Japanese resource language 1041) with one bitmap:
RT_ICON 1, 32×32 RGBA. Build with `-IconResourceId 1`; its decoded RGBA SHA-256 is
`1c56d7919369e49c4227f947ba272ce218c27ad577452bf3b21ea5899752794f`.
