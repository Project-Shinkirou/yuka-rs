//! Bounded, seekable block-compressed archives inside an installed APK.
use flate2::read::ZlibDecoder;
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

const HEADER: u64 = 64;
const RECORD: u64 = 64;
const CACHE_BLOCKS: usize = 8;
const CACHE_BYTES: usize = 16 * 1024 * 1024;
const MAX_BLOCKS: u64 = 65536;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn u64_at(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

#[derive(Debug)]
struct Block {
    offset: u64,
    encoded: u32,
    decoded: u32,
    codec: u32,
    sha256: [u8; 32],
}

#[derive(Debug)]
pub(crate) struct BlockReader {
    file: File,
    start: u64,
    size: u64,
    block_size: u64,
    position: u64,
    blocks: Vec<Block>,
    cache: VecDeque<(usize, Vec<u8>)>,
}

impl BlockReader {
    pub(crate) fn open(path: &Path, start: u64, length: u64, expected: u64) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let file_size = file.metadata()?.len();
        if length < HEADER || start > file_size || length > file_size - start {
            return Err(invalid("APK archive region is out of bounds"));
        }
        file.seek(SeekFrom::Start(start))?;
        let mut header = [0u8; HEADER as usize];
        file.read_exact(&mut header)?;
        if &header[..8] != b"YUKABLK1" || u32_at(&header, 8) != 1 {
            return Err(invalid("Unsupported APK block archive version"));
        }
        let block_size = u64::from(u32_at(&header, 12));
        let size = u64_at(&header, 16);
        let count = u64::from(u32_at(&header, 24));
        if !(65536..=4194304).contains(&block_size)
            || !block_size.is_power_of_two()
            || size == 0
            || size != expected
            || count == 0
            || count > MAX_BLOCKS
            || count != size.div_ceil(block_size)
            || u32_at(&header, 28) != RECORD as u32
            || u64_at(&header, 32) != HEADER
            || header[48..].iter().any(|&byte| byte != 0)
        {
            return Err(invalid("Invalid APK archive dimensions or block index"));
        }
        let mut cursor = HEADER + count * RECORD;
        if u64_at(&header, 40) != cursor || cursor > length {
            return Err(invalid("APK block table extends beyond its region"));
        }
        let mut blocks = Vec::with_capacity(count as usize);
        for index in 0..count {
            let mut record = [0u8; RECORD as usize];
            file.read_exact(&mut record)?;
            let offset = u64_at(&record, 0);
            let encoded = u32_at(&record, 8);
            let decoded = u32_at(&record, 12);
            let codec = u32_at(&record, 16);
            let wanted = (size - index * block_size).min(block_size);
            if offset != cursor
                || encoded == 0
                || u64::from(decoded) != wanted
                || offset > length
                || u64::from(encoded) > length - offset
                || (codec == 0 && encoded != decoded)
                || (codec != 0 && encoded >= decoded)
                || codec > 2
                || u32_at(&record, 20) != 0
                || record[56..].iter().any(|&byte| byte != 0)
            {
                return Err(invalid("Invalid APK block offset, codec, or length"));
            }
            cursor += u64::from(encoded);
            blocks.push(Block {
                offset,
                encoded,
                decoded,
                codec,
                sha256: record[24..56].try_into().unwrap(),
            });
        }
        if cursor != length {
            return Err(invalid("APK archive region contains trailing bytes"));
        }
        Ok(Self {
            file,
            start,
            size,
            block_size,
            position: 0,
            blocks,
            cache: VecDeque::new(),
        })
    }

    pub(crate) fn len(&self) -> u64 {
        self.size
    }

    fn load(&mut self, index: usize) -> io::Result<&[u8]> {
        if let Some(position) = self.cache.iter().position(|(cached, _)| *cached == index) {
            let cached = self.cache.remove(position).unwrap();
            self.cache.push_front(cached);
        } else {
            let block = &self.blocks[index];
            self.file.seek(SeekFrom::Start(self.start + block.offset))?;
            let mut encoded = vec![0u8; block.encoded as usize];
            self.file.read_exact(&mut encoded)?;
            let decoded = if block.codec == 0 {
                encoded
            } else if block.codec == 1 {
                let mut decoder = ZlibDecoder::new(encoded.as_slice());
                let mut decoded = Vec::with_capacity(block.decoded as usize);
                // A corrupt stream must never expand beyond one bounded block.
                (&mut decoder)
                    .take(u64::from(block.decoded) + 1)
                    .read_to_end(&mut decoded)?;
                if decoder.total_in() != u64::from(block.encoded) {
                    return Err(invalid("APK block has unused compressed bytes"));
                }
                decoded
            } else {
                decode_xz(&encoded, block.decoded as usize)?
            };
            if decoded.len() != block.decoded as usize
                || Sha256::digest(&decoded).as_slice() != block.sha256
            {
                return Err(invalid("APK block checksum or decoded length mismatch"));
            }
            while self.cache.len() >= CACHE_BLOCKS
                || self
                    .cache
                    .iter()
                    .map(|(_, bytes)| bytes.len())
                    .sum::<usize>()
                    + decoded.len()
                    > CACHE_BYTES
            {
                self.cache.pop_back();
            }
            self.cache.push_front((index, decoded));
        }
        Ok(&self.cache.front().unwrap().1)
    }
}

fn decode_xz(encoded: &[u8], expected: usize) -> io::Result<Vec<u8>> {
    use lzma_rust2::{Action, Status, XzStream};
    // Both dictionary and output are capped independently, including on corrupt inputs.
    let mut stream = XzStream::new_mem_limit(false, 16 * 1024);
    let mut decoded = vec![0u8; expected + 1];
    let mut consumed = 0;
    let mut produced = 0;
    loop {
        let progress = stream.process(
            &encoded[consumed..],
            &mut decoded[produced..],
            Action::Finish,
        )?;
        consumed += progress.bytes_consumed;
        produced += progress.bytes_produced;
        if progress.status == Status::StreamEnd {
            if consumed != encoded.len() || produced != expected {
                return Err(invalid(
                    "XZ APK block has trailing bytes or the wrong decoded length",
                ));
            }
            decoded.truncate(produced);
            return Ok(decoded);
        }
        if produced > expected || (progress.bytes_consumed == 0 && progress.bytes_produced == 0) {
            return Err(invalid(
                "XZ APK block exceeds its output limit or is truncated",
            ));
        }
    }
}

impl Read for BlockReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() || self.position >= self.size {
            return Ok(0);
        }
        let index = (self.position / self.block_size) as usize;
        let within = (self.position % self.block_size) as usize;
        let decoded = self.load(index)?;
        let count = output.len().min(decoded.len() - within);
        output[..count].copy_from_slice(&decoded[within..within + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for BlockReader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let position = match from {
            SeekFrom::Start(position) => i128::from(position),
            SeekFrom::Current(delta) => i128::from(self.position) + i128::from(delta),
            SeekFrom::End(delta) => i128::from(self.size) + i128::from(delta),
        };
        self.position = u64::try_from(position)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid APK archive seek"))?;
        Ok(self.position)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    pub(crate) fn pack(bytes: &[u8], block_size: usize) -> Vec<u8> {
        let count = bytes.len().div_ceil(block_size);
        let mut output = vec![0u8; 64 + count * 64];
        output[..8].copy_from_slice(b"YUKABLK1");
        output[8..12].copy_from_slice(&1u32.to_le_bytes());
        output[12..16].copy_from_slice(&(block_size as u32).to_le_bytes());
        output[16..24].copy_from_slice(&(bytes.len() as u64).to_le_bytes());
        output[24..28].copy_from_slice(&(count as u32).to_le_bytes());
        output[28..32].copy_from_slice(&64u32.to_le_bytes());
        output[32..40].copy_from_slice(&64u64.to_le_bytes());
        output[40..48].copy_from_slice(&((64 + count * 64) as u64).to_le_bytes());
        for (index, raw) in bytes.chunks(block_size).enumerate() {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(6));
            encoder.write_all(raw).unwrap();
            let compressed = encoder.finish().unwrap();
            let (codec, encoded) = if compressed.len() < raw.len() {
                (1u32, compressed.as_slice())
            } else {
                (0u32, raw)
            };
            let at = 64 + index * 64;
            let offset = output.len() as u64;
            output[at..at + 8].copy_from_slice(&offset.to_le_bytes());
            output[at + 8..at + 12].copy_from_slice(&(encoded.len() as u32).to_le_bytes());
            output[at + 12..at + 16].copy_from_slice(&(raw.len() as u32).to_le_bytes());
            output[at + 16..at + 20].copy_from_slice(&codec.to_le_bytes());
            output[at + 24..at + 56].copy_from_slice(&Sha256::digest(raw));
            output.extend_from_slice(encoded);
        }
        output
    }

    fn path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "yuka-blocks-{}-{}.apk",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn random_reads_cross_blocks_preserve_boundaries_and_bounded_cache() {
        let raw: Vec<u8> = (0..(65536 * 13 + 17)).map(|i| (i % 251) as u8).collect();
        let packed = pack(&raw, 65536);
        let path = path();
        let mut host = vec![0xa5; 391];
        host.extend_from_slice(&packed);
        host.extend_from_slice(b"must not read next APK entry");
        std::fs::write(&path, host).unwrap();
        let mut reader =
            BlockReader::open(&path, 391, packed.len() as u64, raw.len() as u64).unwrap();
        for offset in [65530, 3, 65536 * 12, 65536 * 4, 65536 * 9, 17] {
            reader.seek(SeekFrom::Start(offset)).unwrap();
            let mut found = vec![0; 27];
            reader.read_exact(&mut found).unwrap();
            assert_eq!(found, raw[offset as usize..offset as usize + 27]);
        }
        reader.seek(SeekFrom::Start(0)).unwrap();
        let mut all = Vec::new();
        reader.read_to_end(&mut all).unwrap();
        assert_eq!(all, raw);
        assert!(reader.cache.len() <= CACHE_BLOCKS);
        assert_eq!(reader.read(&mut [0]).unwrap(), 0);
        reader.seek(SeekFrom::End(-1)).unwrap();
        assert_eq!(reader.read(&mut [0; 99]).unwrap(), 1);
        assert!(reader.seek(SeekFrom::Current(i64::MIN)).is_err());
        reader.seek(SeekFrom::Start(u64::MAX)).unwrap();
        assert!(reader.seek(SeekFrom::Current(1)).is_err());
        assert_eq!(reader.read(&mut [0]).unwrap(), 0);
        drop(reader);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn corrupt_tables_and_block_data_are_rejected_without_unbounded_decode() {
        let raw = vec![42; 65536];
        let packed = pack(&raw, 65536);
        let path = path();
        for (at, data) in [
            (12, u32::MAX.to_le_bytes().to_vec()),
            (24, u32::MAX.to_le_bytes().to_vec()),
            (64, u64::MAX.to_le_bytes().to_vec()),
            (72, u32::MAX.to_le_bytes().to_vec()),
            (80, 3u32.to_le_bytes().to_vec()),
        ] {
            let mut bad = packed.clone();
            bad[at..at + data.len()].copy_from_slice(&data);
            std::fs::write(&path, bad).unwrap();
            assert!(BlockReader::open(&path, 0, packed.len() as u64, raw.len() as u64).is_err());
        }
        let mut bad = packed.clone();
        bad[88] ^= 1; // Mismatched uncompressed hash.
        std::fs::write(&path, bad).unwrap();
        let mut reader =
            BlockReader::open(&path, 0, packed.len() as u64, raw.len() as u64).unwrap();
        assert!(reader.read(&mut [0]).is_err());
        drop(reader);
        std::fs::write(&path, &packed).unwrap();
        assert!(BlockReader::open(&path, u64::MAX, packed.len() as u64, raw.len() as u64).is_err());
        assert!(BlockReader::open(&path, 0, packed.len() as u64 - 1, raw.len() as u64).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn xz_blocks_validate_footer_trailing_bytes_and_bounded_output() {
        use lzma_rust2::{XzOptions, XzWriter};
        let raw = vec![73; 4 * 1024 * 1024];
        let mut writer = XzWriter::new(Vec::new(), XzOptions::with_preset(3)).unwrap();
        writer.write_all(&raw).unwrap();
        let encoded = writer.finish().unwrap();
        assert_eq!(decode_xz(&encoded, raw.len()).unwrap(), raw);
        assert!(decode_xz(&encoded, 65536).is_err());
        assert!(decode_xz(&encoded[..encoded.len() - 1], raw.len()).is_err());
        let mut trailing = encoded.clone();
        trailing.push(1);
        assert!(decode_xz(&trailing, raw.len()).is_err());
        let mut packed = pack(&raw, raw.len());
        packed.truncate(128);
        packed[72..76].copy_from_slice(&(encoded.len() as u32).to_le_bytes());
        packed[80..84].copy_from_slice(&2u32.to_le_bytes());
        packed.extend_from_slice(&encoded);
        let path = path();
        std::fs::write(&path, &packed).unwrap();
        let mut reader =
            BlockReader::open(&path, 0, packed.len() as u64, raw.len() as u64).unwrap();
        reader.seek(SeekFrom::End(-31)).unwrap();
        let mut tail = [0; 31];
        reader.read_exact(&mut tail).unwrap();
        assert_eq!(tail, [73; 31]);
        assert!(
            reader
                .cache
                .iter()
                .map(|(_, bytes)| bytes.len())
                .sum::<usize>()
                <= CACHE_BYTES
        );
        drop(reader);
        std::fs::remove_file(path).unwrap();
    }
}
