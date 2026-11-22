# Android resource storage

The 0.3.0 full builds of Loverable and Dousei read game resources from the installed
APK. They no longer expand the original YKC archives into application data.
Save files, native System.dat/Already.dat, player settings and temporary audio
continue to use the existing application directories and formats.

## Packaging and reads

`prepare-game.py --storage apk-blocks` splits each original archive into independent
4 MiB XZ3/CRC64 streams. Incompressible blocks are stored raw. A bounded index maps
the original byte positions to compressed blocks. Original archive names, logical
lengths, directory records, member offsets and name bytes are preserved, including
their Shift-JIS/UTF-8 encoding. This keeps the existing resource identity and save
validation unchanged.

Each archive also has a small `.yki` directory asset. Some supplied archives place
member names throughout the payload; scanning those names through compressed blocks
would decode gigabytes at every startup. The sidecar copies the original header,
directory records and names, so opening a resource directory requires no payload
decompression. Payload integrity is checked separately as resources are read.

Both `.ykb` containers and `.yki` indexes are ZIP_STORED entries. AssetManager.openFd
provides their 64-bit APK offsets and lengths. The Java host verifies the backing
file identity and atomically writes a small `.apk-resources.json` mount description
on every launch. Rust seeks within those bounded regions of the installed APK.
The mount always takes precedence over any old expanded YKC files.

Each block is verified against its uncompressed SHA-256 on first use. Decoder output
cannot exceed one declared block; the XZ decoder has a separate 16 MiB memory limit.
Decoded block caches are bounded to 16 MiB per archive and live in RAM, not on disk.
Container metadata, regions, lengths, codecs, checksums and sidecar bytes are checked
before use. Corrupt mappings report an error instead of silently reverting to old
expanded resources.

## Upgrade and installation

Package names and signing keys remain unchanged. Install the corresponding full
APK over the existing application and launch it once. After the native session,
title and original UI resources open successfully, the host deletes only the old
manifest-listed regular `dataNN.ykc` files and their abandoned partial files from
that game's private bundle directory. It preserves Save, unrelated files and
symbolic links. An initialization failure leaves the expanded files and saves in
place.

The installed APK path can change during package upgrades; the host refreshes the
mount before opening the engine. Optimized builds require full resource-containing
APKs for subsequent updates. The old `-ThinUpdate` mechanism cannot reuse resources
from an APK which Android removes during replacement, so the build script rejects
that combination. Legacy raw/XZ extraction and its thin updates remain supported
for games using that storage mode.

The APK itself can be slightly larger than the previous solid-XZ package because
independent blocks trade some compression for random access. Total installed usage
falls by removing the separate 4.1/4.4 GB expanded copy. Android code optimization,
native libraries, saves and audio cache add small device-dependent amounts. A
downloaded APK retained outside the installed application occupies additional
storage. Upgrading still needs Android's temporary installation space before the
first launch can reclaim the old expanded copy.

## Container layout

All integers are little endian. The 64-byte `YUKABLK1` header is
`<8sIIQIIQQ16s>`: magic, version 1, block size, logical raw size, block count,
record size 64, table offset 64, payload offset, and zero reserved bytes.
The table has one 64-byte `<QIIII32s8s>` record per block: encoded offset relative
to the container, encoded length, decoded length, codec, zero reserved word,
decoded SHA-256, and zero reserved bytes. Blocks are consecutive; codec 0 is raw,
1 is zlib (compatibility), and 2 is an independent XZ stream. The default encoder
uses 2 or 0. There are no trailing bytes.

An index starts with `YUKAIDX1`, followed by the original 24-byte YKC header.
For every original directory entry, it stores the exact 20-byte original record
followed by its original `name_size` bytes including the terminating NUL. There is
no padding or trailing data. Indexes are limited to 16 MiB and have their own
SHA-256 in the signed bundle manifest and private mount description.
