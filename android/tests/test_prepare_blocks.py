"""Protocol and failure-path tests for APK-resident game resources."""
import hashlib
import importlib.util
import json
import lzma
from pathlib import Path
import random
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zlib


SCRIPT = Path(__file__).resolve().parents[1] / "prepare-game.py"
SPEC = importlib.util.spec_from_file_location("prepare_game", SCRIPT)
GAME = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GAME)
HEADER = struct.Struct("<8sIIQIIQQ16s")
RECORD = struct.Struct("<QIIII32s8s")
BLOCK = 4 * 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


def archive_bytes(payload, name=b"payload.bin\0", version=2):
    raw = bytearray(24)
    raw[:8] = b"YKC001\0\0" if version == 1 else b"YKC002\0\0"
    struct.pack_into("<II", raw, 8, 24, 0x12345678)
    raw.extend(payload)
    name_offset = len(raw)
    raw.extend(name)
    index_offset = len(raw)
    raw.extend(struct.pack("<IIIII", name_offset, len(name), 24, len(payload), 0x87654321))
    struct.pack_into("<II", raw, 16, index_offset, 20)
    return bytes(raw)


def fixture_bytes():
    return archive_bytes(b"A" * (BLOCK - 24) + random.Random(507).randbytes(BLOCK) + b"final-block" * 17)


def independent_read(container, offset, count):
    """Read logical ranges using only the published wire format, including crossings."""
    _, _, block_size, size, _, _, table, _, _ = HEADER.unpack_from(container)
    result = bytearray()
    while count and offset < size:
        block = offset // block_size
        encoded, length, raw_length, codec, _, checksum, _ = RECORD.unpack_from(container, table + block * 64)
        stored = container[encoded:encoded + length]
        raw = stored if codec == 0 else zlib.decompress(stored) if codec == 1 else lzma.decompress(stored)
        if len(raw) != raw_length or hashlib.sha256(raw).digest() != checksum:
            raise ValueError("Invalid independent fixture read")
        first = offset % block_size
        part = raw[first:first + count]
        result.extend(part)
        offset += len(part)
        count -= len(part)
    return bytes(result)


class ApkBlockPreparationTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="yuka-apk-blocks-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.source = self.root / "game" / "data01.ykc"
        self.source.parent.mkdir()
        self.raw = fixture_bytes()
        self.source.write_bytes(self.raw)
        self.output = self.root / "assets"
        (self.output / "bundled").mkdir(parents=True)

    def prepare(self, previous=None):
        return GAME.prepare_block_archive(self.source, self.output, previous)

    def verify(self, path):
        return GAME.verify_block_archive(path, len(self.raw), digest(self.raw))

    def test_wire_format_random_reads_and_raw_fallback(self):
        item = self.prepare()
        self.assertEqual(item["name"], "data01.ykc")
        self.assertEqual(item["encoding"], "apk-blocks")
        self.assertEqual(item["asset"], "bundled/data01.ykc.ykb")
        self.assertEqual(item["size"], len(self.raw))
        self.assertEqual(item["sha256"], digest(self.raw))
        path = self.output / item["asset"]
        encoded = path.read_bytes()
        self.assertEqual(HEADER.unpack_from(encoded),
                         (b"YUKABLK1", 1, BLOCK, len(self.raw), 3, 64, 64, 256, bytes(16)))
        records = [RECORD.unpack_from(encoded, 64 + index * 64) for index in range(3)]
        self.assertEqual([record[3] for record in records], [2, 0, 2])
        self.assertEqual(records[2][2], len(self.raw) - 2 * BLOCK)
        self.assertEqual(records[-1][0] + records[-1][1], len(encoded))
        self.assertEqual(item["encodedSize"], len(encoded))
        self.assertEqual(item["encodedSha256"], digest(encoded))
        generator = random.Random(901)
        ranges = [(0, 24), (BLOCK - 37, 96), (2 * BLOCK - 10, 300), (len(self.raw) + 1, 4)]
        ranges.extend((generator.randrange(len(self.raw)), generator.randrange(BLOCK + 1)) for _ in range(32))
        for start, length in ranges:
            self.assertEqual(independent_read(encoded, start, length), self.raw[start:start + length])
        self.assertEqual(self.verify(path)["rawBlocks"], 1)
        self.assertEqual(self.source.read_bytes(), self.raw)
        index_offset = struct.unpack_from("<I", self.raw, 16)[0]
        original_record = self.raw[index_offset:index_offset + 20]
        name_offset, name_size = struct.unpack_from("<II", original_record)
        original_name = self.raw[name_offset:name_offset + name_size]
        expected_index = b"YUKAIDX1" + self.raw[:24] + original_record + original_name
        self.assertEqual((self.output / item["metadataAsset"]).read_bytes(), expected_index)
        self.assertEqual(item["metadataSize"], len(expected_index))
        self.assertEqual(item["metadataSha256"], digest(expected_index))

    def test_cached_resources_are_verified_and_damaged_cache_is_rebuilt(self):
        first = self.prepare()
        target = self.output / first["asset"]
        before = target.read_bytes()
        with mock.patch.object(GAME.lzma, "compress", side_effect=AssertionError("valid cache must not recompress")):
            self.assertEqual(self.prepare(first), first)
        damaged = bytearray(before)
        damaged[63] = 1
        target.write_bytes(damaged)
        self.assertEqual(self.prepare(first), first)
        self.assertEqual(target.read_bytes(), before)
        self.assertFalse(target.with_suffix(".ykb.part").exists())

    def test_cached_payload_gains_and_repairs_metadata_without_recompression(self):
        first = self.prepare()
        metadata = self.output / first["metadataAsset"]
        expected = metadata.read_bytes()
        previous = {key: value for key, value in first.items() if not key.startswith("metadata")}
        for damage in (None, b"broken index"):
            if damage is None:
                metadata.unlink()
            else:
                metadata.write_bytes(damage)
            with mock.patch.object(GAME.lzma, "compress", side_effect=AssertionError("payload must remain cached")):
                self.assertEqual(self.prepare(previous), first)
            self.assertEqual(metadata.read_bytes(), expected)
            self.assertFalse(metadata.with_suffix(".yki.part").exists())

    def test_metadata_copies_both_original_name_encodings_and_checks_source_hash(self):
        for version, name in ((1, b"\x82\xa0.ykg\0"), (2, "背景.ykg\0".encode("utf-8"))):
            with self.subTest(version=version):
                raw = archive_bytes(b"game image bytes", name, version)
                self.source.write_bytes(raw)
                item = GAME.prepare_index_metadata(self.source, self.output, len(raw), digest(raw))
                offset = struct.unpack_from("<I", raw, 16)[0]
                expected = b"YUKAIDX1" + raw[:24] + raw[offset:offset + 20] + name
                self.assertEqual((self.output / item["metadataAsset"]).read_bytes(), expected)
                with self.assertRaisesRegex(ValueError, "checksum changed"):
                    GAME.prepare_index_metadata(self.source, self.output, len(raw), "0" * 64)

    def test_metadata_rejects_bad_source_ranges_names_and_excess_size(self):
        raw = archive_bytes(b"body", b"item.bin\0")
        index_offset = struct.unpack_from("<I", raw, 16)[0]
        name_offset = struct.unpack_from("<I", raw, index_offset)[0]
        changes = [
            (0, b"NOTAYKC!"), (16, struct.pack("<I", 23)), (20, struct.pack("<I", 19)),
            (16, struct.pack("<I", len(raw))),
            (index_offset, struct.pack("<I", len(raw))),
            (index_offset + 4, struct.pack("<I", 0)),
            (index_offset + 4, struct.pack("<I", 65537)),
            (index_offset + 8, struct.pack("<I", len(raw) + 1)),
            (index_offset + 12, struct.pack("<I", len(raw))),
            (name_offset, b"\0"), (name_offset + len(b"item.bin"), b"X"),
        ]
        for offset, data in changes:
            with self.subTest(offset=offset, replacement=data):
                bad = bytearray(raw)
                bad[offset:offset + len(data)] = data
                self.source.write_bytes(bad)
                with self.assertRaises(ValueError):
                    GAME.index_metadata_bytes(self.source, len(bad))
        self.source.write_bytes(raw)
        with mock.patch.object(GAME, "MAX_INDEX_SIZE", 32 + 20 + len(b"item.bin")):
            with self.assertRaisesRegex(ValueError, "exceeds 16 MiB"):
                GAME.index_metadata_bytes(self.source, len(raw))

    def test_metadata_preserves_index_order_with_distributed_names(self):
        raw = bytearray(300)
        raw[:8] = b"YKC002\0\0"
        struct.pack_into("<IIII", raw, 8, 24, 0x4321, 260, 40)
        first_name, second_name = b"alpha.bin\0", b"zeta.bin\0"
        raw[204:204 + len(first_name)] = first_name
        raw[32:32 + len(second_name)] = second_name
        first = struct.pack("<IIIII", 204, len(first_name), 128, 7, 91)
        second = struct.pack("<IIIII", 32, len(second_name), 64, 5, 92)
        raw[260:300] = first + second
        self.source.write_bytes(raw)
        expected = b"YUKAIDX1" + raw[:24] + first + first_name + second + second_name
        self.assertEqual(GAME.index_metadata_bytes(self.source, len(raw)), expected)
        with self.assertRaisesRegex(ValueError, "checksum changed"):
            GAME.prepare_index_metadata(self.source, self.output, len(raw) + 1, digest(raw))

    def test_rejects_malformed_headers_tables_and_corrupted_payloads(self):
        item = self.prepare()
        original = (self.output / item["asset"]).read_bytes()
        bad = self.root / "bad.ykb"
        changes = [
            (0, b"BADMAGIC"), (8, struct.pack("<I", 2)), (12, struct.pack("<I", 4096)),
            (16, struct.pack("<Q", len(self.raw) + 1)), (24, struct.pack("<I", 2)),
            (28, struct.pack("<I", 63)), (32, struct.pack("<Q", 65)),
            (40, struct.pack("<Q", 257)), (63, b"\1"),
            (64, struct.pack("<Q", 255)), (72, struct.pack("<I", 0)),
            (76, struct.pack("<I", BLOCK - 1)), (80, struct.pack("<I", 99)),
            (84, struct.pack("<I", 1)), (88, bytes(32)), (127, b"\1"),
        ]
        second = RECORD.unpack_from(original, 128)
        changes.append((second[0] + 9, b"\0" if original[second[0] + 9] else b"\1"))
        for position, replacement in changes:
            with self.subTest(position=position):
                damaged = bytearray(original)
                damaged[position:position + len(replacement)] = replacement
                bad.write_bytes(damaged)
                with self.assertRaises((ValueError, zlib.error, lzma.LZMAError)):
                    self.verify(bad)
        for length in (0, 63, 150, len(original) - 1):
            with self.subTest(truncated=length):
                bad.write_bytes(original[:length])
                with self.assertRaises(ValueError):
                    self.verify(bad)
        bad.write_bytes(original + b"unexpected trailing data")
        with self.assertRaises(ValueError):
            self.verify(bad)

    def test_rejects_extra_xz_stream_data_and_wrong_source_digest(self):
        item = self.prepare()
        damaged = bytearray((self.output / item["asset"]).read_bytes())
        last = list(RECORD.unpack_from(damaged, 192))
        last[1] += 4
        damaged[192:256] = RECORD.pack(*last)
        damaged.extend(b"junk")
        bad = self.root / "extra.ykb"
        bad.write_bytes(damaged)
        with self.assertRaises(ValueError):
            self.verify(bad)
        with self.assertRaises(ValueError):
            GAME.verify_block_archive(self.output / item["asset"], len(self.raw), "0" * 64)

    def test_legacy_zlib_block_is_still_decodable(self):
        raw = b"legacy zlib block" * 100
        packed = zlib.compress(raw, 6)
        data = HEADER.pack(b"YUKABLK1", 1, BLOCK, len(raw), 1, 64, 64, 128, bytes(16))
        data += RECORD.pack(128, len(packed), len(raw), 1, 0, hashlib.sha256(raw).digest(), bytes(8)) + packed
        path = self.root / "legacy.ykb"
        path.write_bytes(data)
        verified = GAME.verify_block_archive(path, len(raw), digest(raw))
        self.assertEqual(verified["encodedSha256"], digest(data))
        self.assertEqual(independent_read(data, 7, 100), raw[7:107])

    def test_failure_keeps_previous_file_and_removes_partial(self):
        target = self.output / "bundled/data01.ykc.ykb"
        target.write_bytes(b"previous prepared resource")
        with mock.patch.object(GAME, "sha256_file", return_value="0" * 64):
            with self.assertRaisesRegex(ValueError, "changed while packaging"):
                self.prepare()
        self.assertEqual(target.read_bytes(), b"previous prepared resource")
        self.assertFalse(target.with_suffix(".ykb.part").exists())

    def test_empty_input_is_rejected(self):
        self.source.write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "empty"):
            self.prepare()

    def test_cli_profiles_and_default_xz_compatibility(self):
        self.source.write_bytes(archive_bytes(b"small original archive" * 100))
        expected = self.source.read_bytes()
        for profile, game_id in (("loverable", "loverable-cn"), ("dousei", "dousei-cn")):
            output = self.root / profile
            subprocess.run([sys.executable, str(SCRIPT), str(self.source.parent), str(output),
                            "--profile", profile, "--storage", "apk-blocks"], check=True, capture_output=True)
            document = json.loads((output / "bundled-game.json").read_text(encoding="utf-8"))
            self.assertEqual(document["id"], game_id)
            self.assertEqual(document["storage"], "apk-blocks")
            self.assertEqual(document["blockSize"], BLOCK)
            self.assertEqual(document["compression"], "xz")
            self.assertEqual(document["compressionLevel"], 3)
            self.assertEqual(document["files"][0]["sha256"], digest(expected))
            # Switching the same output directory back to legacy mode must not reuse block metadata.
            subprocess.run([sys.executable, str(SCRIPT), str(self.source.parent), str(output),
                            "--profile", profile], check=True, capture_output=True)
            legacy = json.loads((output / "bundled-game.json").read_text(encoding="utf-8"))
            self.assertEqual(set(legacy), {"name", "id", "preset", "files"})
            self.assertEqual(legacy["preset"], 3)
            self.assertEqual(legacy["files"][0]["encoding"], "xz")
            self.assertEqual(lzma.decompress((output / legacy["files"][0]["asset"]).read_bytes()), expected)
        self.assertEqual(self.source.read_bytes(), expected)

    def test_cli_refuses_build_output_inside_original_game(self):
        result = subprocess.run([sys.executable, str(SCRIPT), str(self.source.parent),
                                 str(self.source.parent / "unsafe"), "--storage", "apk-blocks"],
                                capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("outside the original game", result.stderr)
        self.assertFalse((self.source.parent / "unsafe").exists())

    def test_lovedere_cli_preserves_dat_names_and_original_shift_jis_index(self):
        game = self.root / "lovedere-original"
        game.mkdir()
        raw = archive_bytes(b"older Yuka body" * 100, "背景.ykg\0".encode("shift_jis"), version=1)
        source = game / "DAT01.dat"
        source.write_bytes(raw)
        (game / "data01.ykc").write_bytes(b"other game format must not be bundled")
        (game / "LoveDere.exe").write_bytes(b"original executable must not be bundled")
        (game / "save").mkdir()
        (game / "save" / "savedata.001").write_bytes(b"personal save must not be bundled")
        (game / "uif_config.json").write_text(json.dumps({
            "injector": {"enable": True},
            "character_substitution": {"enable": True, "source_characters": "凜愛", "target_characters": "你爱"},
        }), encoding="utf-8")
        output = self.root / "lovedere-assets"
        subprocess.run([sys.executable, str(SCRIPT), str(game), str(output),
                        "--profile", "lovedere", "--storage", "apk-blocks"], check=True, capture_output=True)
        document = json.loads((output / "bundled-game.json").read_text(encoding="utf-8"))
        self.assertEqual(document["id"], "lovedere-jp")
        self.assertEqual(document["name"], "らぶでれーしょん！")
        self.assertEqual(document["displayText"], {"source": "凜愛", "target": "你爱"})
        self.assertEqual(len(document["files"]), 1)
        item = document["files"][0]
        self.assertEqual(item["name"], "DAT01.dat")
        self.assertEqual(item["asset"], "bundled/DAT01.dat.ykb")
        self.assertEqual(item["metadataAsset"], "bundled/DAT01.dat.yki")
        self.assertEqual(item["sha256"], digest(raw))
        self.assertEqual(independent_read((output / item["asset"]).read_bytes(), 0, len(raw)), raw)
        self.assertEqual((output / item["metadataAsset"]).read_bytes(), GAME.index_metadata_bytes(source, len(raw)))
        self.assertEqual(sorted(str(path.relative_to(output)).replace("\\", "/") for path in output.rglob("*") if path.is_file()),
                         ["bundled-game.json", "bundled/DAT01.dat.ykb", "bundled/DAT01.dat.yki"])
        self.assertEqual(source.read_bytes(), raw)

    def test_lovedere_profile_requires_its_own_original_archives(self):
        output = self.root / "wrong-profile"
        result = subprocess.run([sys.executable, str(SCRIPT), str(self.source.parent), str(output),
                                 "--profile", "lovedere", "--storage", "apk-blocks"], capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no DAT*.dat archives", result.stderr)
        self.assertFalse(output.exists())

    def test_display_table_rejects_ambiguous_source_and_bad_dimensions(self):
        configuration = self.source.parent / "uif_config.json"
        cases = [({}, None), ({"enable": False}, None)]
        for data, expected in cases:
            configuration.write_text(json.dumps({"character_substitution": data}), encoding="utf-8")
            self.assertEqual(GAME.display_text(self.source.parent), expected)
        for source, target in (("aa", "bc"), ("a", "bc"), ("", ""), (None, "a"), ("a", [])):
            with self.subTest(source=source, target=target):
                configuration.write_text(json.dumps({"character_substitution": {
                    "enable": True, "source_characters": source, "target_characters": target,
                }}), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "equally sized"):
                    GAME.display_text(self.source.parent)


if __name__ == "__main__":
    unittest.main()
