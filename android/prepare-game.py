"""Losslessly prepare supplied Yuka archives for a self-contained APK."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import lzma
import os
from pathlib import Path
import re
import struct
import zlib


CHUNK_SIZE = 1024 * 1024
PRESET = 3
BLOCK_SIZE = 4 * 1024 * 1024
BLOCK_LEVEL = 3
BLOCK_HEADER = struct.Struct("<8sIIQIIQQ16s")
BLOCK_RECORD = struct.Struct("<QIIII32s8s")
BLOCK_MAGIC = b"YUKABLK1"
INDEX_MAGIC = b"YUKAIDX1"
MAX_INDEX_SIZE = 16 * 1024 * 1024
YKC_RECORD = struct.Struct("<IIIII")
PROFILES = {
    "loverable": ("loverable-cn", "情侣热恋中"),
    "dousei": ("dousei-cn", "同居情侣热恋中"),
    "lovedere": ("lovedere-jp", "らぶでれーしょん！"),
}


def archive_names(game, profile):
    """Keep each game's original archive names, which also identify save resources."""
    pattern = r"DAT[0-9]+\.dat" if profile == "lovedere" else r"data[0-9]+\.ykc"
    return sorted(path for path in game.iterdir()
                  if path.is_file() and re.fullmatch(pattern, path.name, re.IGNORECASE))


def display_text(game):
    """Retain only an enabled character table from the local PC font/display shim."""
    configuration = game / "uif_config.json"
    if not configuration.is_file():
        return None
    if configuration.stat().st_size > 1024 * 1024:
        raise ValueError("Display substitution configuration exceeds 1 MiB")
    substitution = json.loads(configuration.read_text(encoding="utf-8-sig")).get("character_substitution", {})
    if not isinstance(substitution, dict):
        raise ValueError("Display substitution configuration is not an object")
    if substitution.get("enable", False) is not True:
        return None
    source = substitution.get("source_characters")
    target = substitution.get("target_characters")
    if (not isinstance(source, str) or not isinstance(target, str) or not source
            or len(source) != len(target) or len(source) > 65536 or len(set(source)) != len(source)):
        raise ValueError("Display substitution needs equally sized nonempty strings and unique source characters")
    return {"source": source, "target": target}


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(CHUNK_SIZE), b""):
            digest.update(chunk)
    return digest.hexdigest()


def index_metadata_bytes(source, expected_size):
    """Copy original YKC directory bytes without scanning/decompressing game payloads at runtime."""
    with source.open("rb") as archive:
        header = archive.read(24)
        if len(header) != 24 or header[:8] not in (b"YKC001\0\0", b"YKC002\0\0"):
            raise ValueError("Invalid original YKC header: " + str(source))
        index_offset, index_size = struct.unpack_from("<II", header, 16)
        if (index_offset < 24 or index_size % YKC_RECORD.size
                or index_offset > expected_size or index_size > expected_size - index_offset):
            raise ValueError("Original YKC index is out of bounds: " + str(source))
        count = index_size // YKC_RECORD.size
        if 32 + count * (YKC_RECORD.size + 1) > MAX_INDEX_SIZE:
            raise ValueError("Original YKC index metadata exceeds 16 MiB: " + str(source))
        metadata = bytearray(INDEX_MAGIC + header)
        for index in range(count):
            archive.seek(index_offset + index * YKC_RECORD.size)
            record = archive.read(YKC_RECORD.size)
            if len(record) != YKC_RECORD.size:
                raise ValueError("Truncated original YKC index record: " + str(source))
            name_offset, name_size, data_offset, data_size, _ = YKC_RECORD.unpack(record)
            if (name_size == 0 or name_size > 65536 or name_offset > expected_size
                    or name_size > expected_size - name_offset or data_offset > expected_size
                    or data_size > expected_size - data_offset):
                raise ValueError("Original YKC member name or data is out of bounds: " + str(source))
            if len(metadata) + YKC_RECORD.size + name_size > MAX_INDEX_SIZE:
                raise ValueError("Original YKC index metadata exceeds 16 MiB: " + str(source))
            archive.seek(name_offset)
            name = archive.read(name_size)
            if len(name) != name_size or name[-1:] != b"\0" or b"\0" in name[:-1]:
                raise ValueError("Original YKC member name is not a single NUL-terminated string: " + str(source))
            metadata.extend(record)
            metadata.extend(name)
        return bytes(metadata)


def prepare_index_metadata(source, output, expected_size, expected_sha256, *, source_verified=False):
    before = source.stat()
    if before.st_size != expected_size or (not source_verified and sha256_file(source) != expected_sha256):
        raise ValueError("Original archive checksum changed before index preparation: " + str(source))
    data = index_metadata_bytes(source, expected_size)
    after = source.stat()
    if after.st_size != before.st_size or after.st_mtime_ns != before.st_mtime_ns:
        raise ValueError("Original archive changed during index preparation: " + str(source))
    asset = "bundled/" + source.name + ".yki"
    destination = output / asset
    checksum = hashlib.sha256(data).hexdigest()
    if (not destination.is_file() or destination.stat().st_size != len(data)
            or sha256_file(destination) != checksum):
        temporary = destination.with_suffix(destination.suffix + ".part")
        try:
            with temporary.open("wb") as target:
                target.write(data)
                target.flush()
                os.fsync(target.fileno())
            temporary.replace(destination)
        finally:
            temporary.unlink(missing_ok=True)
    return {"metadataAsset": asset, "metadataSize": len(data), "metadataSha256": checksum}


def prepare_archive(source, output, previous):
    original_size = source.stat().st_size
    original_hash = sha256_file(source)
    asset = "bundled/" + source.name + ".xz"
    destination = output / asset
    if (
        previous
        and previous.get("size") == original_size
        and previous.get("sha256") == original_hash
        and previous.get("asset") == asset
        and previous.get("encoding") == "xz"
        and destination.is_file()
        and destination.stat().st_size == previous.get("encodedSize")
        and sha256_file(destination) == previous.get("encodedSha256")
    ):
        print("Verified cached " + source.name, flush=True)
        return previous

    temporary = destination.with_suffix(destination.suffix + ".part")
    encoder = lzma.LZMACompressor(
        format=lzma.FORMAT_XZ, check=lzma.CHECK_CRC64, preset=PRESET
    )
    encoded_hash = hashlib.sha256()
    read_hash = hashlib.sha256()
    try:
        with source.open("rb") as archive, temporary.open("wb") as target:
            for chunk in iter(lambda: archive.read(CHUNK_SIZE), b""):
                read_hash.update(chunk)
                encoded = encoder.compress(chunk)
                encoded_hash.update(encoded)
                target.write(encoded)
            encoded = encoder.flush()
            encoded_hash.update(encoded)
            target.write(encoded)
            target.flush()
            os.fsync(target.fileno())
        if read_hash.hexdigest() != original_hash:
            raise ValueError("Original archive changed while packaging " + source.name)
        restored_hash = hashlib.sha256()
        restored_size = 0
        with lzma.open(temporary, "rb") as restored:
            for chunk in iter(lambda: restored.read(CHUNK_SIZE), b""):
                restored_hash.update(chunk)
                restored_size += len(chunk)
        if restored_size != original_size or restored_hash.hexdigest() != original_hash:
            raise ValueError("XZ verification failed for " + source.name)
        temporary.replace(destination)
    finally:
        temporary.unlink(missing_ok=True)
    print("Prepared " + source.name, flush=True)
    return {
        "name": source.name,
        "size": original_size,
        "sha256": original_hash,
        "encoding": "xz",
        "asset": asset,
        "encodedSize": destination.stat().st_size,
        "encodedSha256": encoded_hash.hexdigest(),
    }


def verify_block_archive(path, expected_size, expected_sha256):
    """Bounded full round-trip check; no second uncompressed game copy is created."""
    encoded_hash = hashlib.sha256()
    raw_hash = hashlib.sha256()
    encoded_size = path.stat().st_size
    with path.open("rb") as archive:
        header = archive.read(BLOCK_HEADER.size)
        if len(header) != BLOCK_HEADER.size:
            raise ValueError("Truncated block archive header: " + str(path))
        magic, version, block_size, raw_size, count, record_size, table_offset, data_offset, reserved = BLOCK_HEADER.unpack(header)
        expected_count = (expected_size + BLOCK_SIZE - 1) // BLOCK_SIZE
        if (magic != BLOCK_MAGIC or version != 1 or block_size != BLOCK_SIZE
                or raw_size != expected_size or raw_size <= 0 or count != expected_count
                or record_size != BLOCK_RECORD.size or table_offset != BLOCK_HEADER.size
                or data_offset != BLOCK_HEADER.size + count * BLOCK_RECORD.size
                or data_offset > encoded_size or reserved != bytes(16)):
            raise ValueError("Invalid block archive header: " + str(path))
        table = archive.read(count * BLOCK_RECORD.size)
        if len(table) != count * BLOCK_RECORD.size:
            raise ValueError("Truncated block archive table: " + str(path))
        encoded_hash.update(header)
        encoded_hash.update(table)
        position = data_offset
        restored_size = 0
        raw_blocks = 0
        for index in range(count):
            record = BLOCK_RECORD.unpack_from(table, index * BLOCK_RECORD.size)
            offset, length, raw_length, codec, flags, digest, padding = record
            expected_length = min(BLOCK_SIZE, expected_size - restored_size)
            if (offset != position or raw_length != expected_length or length <= 0
                    or length > raw_length or codec not in (0, 1, 2) or flags != 0
                    or padding != bytes(8) or length > encoded_size - position
                    or (codec == 0 and length != raw_length)
                    or (codec != 0 and length >= raw_length)):
                raise ValueError("Invalid block archive record " + str(index))
            payload = archive.read(length)
            if len(payload) != length:
                raise ValueError("Truncated block archive payload " + str(index))
            encoded_hash.update(payload)
            if codec == 0:
                restored = payload
                raw_blocks += 1
            elif codec == 1:
                decoder = zlib.decompressobj()
                restored = decoder.decompress(payload, raw_length + 1)
                if not decoder.eof or decoder.unconsumed_tail or decoder.unused_data:
                    raise ValueError("Invalid compressed block " + str(index))
            else:
                decoder = lzma.LZMADecompressor(format=lzma.FORMAT_XZ, memlimit=16 * 1024 * 1024)
                restored = decoder.decompress(payload, max_length=raw_length + 1)
                if not decoder.eof or decoder.unused_data:
                    raise ValueError("Invalid XZ block " + str(index))
            if len(restored) != raw_length or hashlib.sha256(restored).digest() != digest:
                raise ValueError("Block archive checksum mismatch " + str(index))
            raw_hash.update(restored)
            restored_size += raw_length
            position += length
        if position != encoded_size or restored_size != expected_size or raw_hash.hexdigest() != expected_sha256:
            raise ValueError("Block archive source checksum or extent mismatch: " + str(path))
    return {"encodedSize": encoded_size, "encodedSha256": encoded_hash.hexdigest(),
            "blockCount": count, "rawBlocks": raw_blocks}


def prepare_block_archive(source, output, previous):
    """Create independently compressed blocks for direct seekable reads inside an APK."""
    original_size = source.stat().st_size
    if original_size <= 0:
        raise ValueError("Game archive is empty: " + str(source))
    original_hash = sha256_file(source)
    asset = "bundled/" + source.name + ".ykb"
    destination = output / asset
    metadata = prepare_index_metadata(source, output, original_size, original_hash, source_verified=True)
    if (previous and previous.get("size") == original_size
            and previous.get("sha256") == original_hash and previous.get("asset") == asset
            and previous.get("encoding") == "apk-blocks" and destination.is_file()
            and destination.stat().st_size == previous.get("encodedSize")):
        try:
            verified = verify_block_archive(destination, original_size, original_hash)
            if verified["encodedSha256"] == previous.get("encodedSha256"):
                print("Verified cached " + source.name + " (APK blocks)", flush=True)
                return {**previous, **metadata}
        except (OSError, ValueError, zlib.error, lzma.LZMAError):
            pass  # Rebuild a damaged cache atomically, keeping its old file until verification passes.
    count = (original_size + BLOCK_SIZE - 1) // BLOCK_SIZE
    if count > 0xffffffff:
        raise ValueError("Game archive needs too many blocks: " + str(source))
    data_offset = BLOCK_HEADER.size + count * BLOCK_RECORD.size
    temporary = destination.with_suffix(destination.suffix + ".part")
    read_hash = hashlib.sha256()
    records = []
    try:
        with source.open("rb") as archive, temporary.open("w+b") as target:
            target.seek(data_offset)
            for _ in range(count):
                raw = archive.read(BLOCK_SIZE)
                if not raw:
                    raise ValueError("Original archive was truncated while packaging " + source.name)
                read_hash.update(raw)
                packed = lzma.compress(raw, format=lzma.FORMAT_XZ, check=lzma.CHECK_CRC64, preset=BLOCK_LEVEL)
                payload, codec = (packed, 2) if len(packed) < len(raw) else (raw, 0)
                records.append(BLOCK_RECORD.pack(target.tell(), len(payload), len(raw), codec, 0,
                                                 hashlib.sha256(raw).digest(), bytes(8)))
                target.write(payload)
            if archive.read(1) or read_hash.hexdigest() != original_hash:
                raise ValueError("Original archive changed while packaging " + source.name)
            target.seek(0)
            target.write(BLOCK_HEADER.pack(BLOCK_MAGIC, 1, BLOCK_SIZE, original_size, count,
                                           BLOCK_RECORD.size, BLOCK_HEADER.size, data_offset, bytes(16)))
            for record in records:
                target.write(record)
            target.flush()
            os.fsync(target.fileno())
        verified = verify_block_archive(temporary, original_size, original_hash)
        temporary.replace(destination)
    finally:
        temporary.unlink(missing_ok=True)
    print("Prepared " + source.name + " (APK blocks)", flush=True)
    return {"name": source.name, "size": original_size, "sha256": original_hash,
            "encoding": "apk-blocks", "asset": asset,
            "encodedSize": verified["encodedSize"], "encodedSha256": verified["encodedSha256"], **metadata}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path, help="Original directory containing YKC resource archives")
    parser.add_argument("output", type=Path, help="Build-only assets directory outside the original game")
    parser.add_argument("--profile", choices=PROFILES, default="loverable")
    parser.add_argument("--storage", choices=("xz", "apk-blocks"), default="xz",
                        help="xz extracts on first launch; apk-blocks reads resources directly from the APK")
    arguments = parser.parse_args()
    bundle_id, bundle_name = PROFILES[arguments.profile]
    game = arguments.game.resolve(strict=True)
    output = arguments.output.resolve()
    if output == game or game in output.parents:
        parser.error("Build output must be outside the original game directory")
    substitutions = display_text(game) if arguments.profile == "lovedere" else None
    archives = archive_names(game, arguments.profile)
    if not archives:
        expected = "DAT*.dat" if arguments.profile == "lovedere" else "data*.ykc"
        parser.error("Original game directory contains no " + expected + " archives")
    if len({path.name.lower() for path in archives}) != len(archives):
        parser.error("Archive names differ only in letter case")
    (output / "bundled").mkdir(parents=True, exist_ok=True)
    manifest_path = output / "bundled-game.json"
    previous = {}
    if manifest_path.is_file():
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        storage = manifest.get("storage", "xz")
        compatible = (manifest.get("preset") == PRESET if storage == "xz"
                      else manifest.get("blockSize") == BLOCK_SIZE and manifest.get("compressionLevel") == BLOCK_LEVEL
                      and manifest.get("compression") == "xz")
        if manifest.get("id") == bundle_id and storage == arguments.storage and compatible:
            previous = {item["name"]: item for item in manifest.get("files", [])}
    files = []
    with ThreadPoolExecutor(max_workers=min(4, len(archives))) as executor:
        prepare = prepare_archive if arguments.storage == "xz" else prepare_block_archive
        jobs = [executor.submit(prepare, path, output, previous.get(path.name)) for path in archives]
        for job in as_completed(jobs):
            files.append(job.result())
    files.sort(key=lambda item: item["name"])
    if sum(item["encodedSize"] + item.get("metadataSize", 0) for item in files) > (1 << 32) - 32 * 1024 * 1024:
        raise ValueError("Compressed archives exceed the ZIP32 APK size budget")
    if arguments.storage == "xz":
        manifest = {"name": bundle_name, "id": bundle_id, "preset": PRESET, "files": files}
    else:
        manifest = {"name": bundle_name, "id": bundle_id, "storage": "apk-blocks",
                    "blockSize": BLOCK_SIZE, "compression": "xz", "compressionLevel": BLOCK_LEVEL, "files": files}
    if substitutions is not None:
        manifest["displayText"] = substitutions
    temporary = manifest_path.with_suffix(".json.part")
    with temporary.open("w", encoding="utf-8", newline="\n") as target:
        json.dump(manifest, target, ensure_ascii=False, indent=2)
        target.write("\n")
        target.flush()
        os.fsync(target.fileno())
    temporary.replace(manifest_path)
    print("Bundle ready at " + str(manifest_path), flush=True)


if __name__ == "__main__":
    main()
