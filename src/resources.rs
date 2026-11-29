use crate::{
    Result,
    archive::Archive,
    graphics::Ykg,
    script::{Script, TextEncoding},
};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, sync::Arc};

fn key(name: &str) -> String {
    name.replace('\\', "/").to_ascii_lowercase()
}

#[cfg(test)]
mod mounted_tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::{Seek, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn archive_bytes(payload: &[u8]) -> Vec<u8> {
        let mut raw = vec![0u8; 24];
        raw[..8].copy_from_slice(b"YKC002\0\0");
        raw[8..12].copy_from_slice(&24u32.to_le_bytes());
        raw.extend_from_slice(payload);
        let name_offset = raw.len() as u32;
        raw.extend_from_slice(b"asset.bin\0");
        let index_offset = raw.len() as u32;
        for value in [name_offset, 10, 24, payload.len() as u32, 0] {
            raw.extend_from_slice(&value.to_le_bytes());
        }
        raw[16..20].copy_from_slice(&index_offset.to_le_bytes());
        raw[20..24].copy_from_slice(&20u32.to_le_bytes());
        raw
    }

    #[test]
    fn mounted_archives_keep_identity_override_raw_and_support_large_apk_offsets() -> Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "yuka-mounted-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory)?;
        let payload: Vec<u8> = (0..140000).map(|i| (i % 179) as u8).collect();
        let raw = archive_bytes(&payload);
        std::fs::write(directory.join("data01.ykc"), &raw)?;
        let ordinary = Resources::open(&directory, TextEncoding::Gbk)?;
        let identity = ordinary.game_id()?;
        let manifest = ordinary.manifest();
        drop(ordinary);
        let packed = crate::apk_blocks::tests::pack(&raw, 65536);
        let apk = directory.join("installed.apk");
        let offset = 0x8000_1234u64;
        let mut file = std::fs::File::create(&apk)?;
        file.seek(std::io::SeekFrom::Start(offset))?;
        file.write_all(&packed)?;
        let mut metadata = b"YUKAIDX1".to_vec();
        metadata.extend_from_slice(&raw[..24]);
        let index = u32::from_le_bytes(raw[16..20].try_into()?) as usize;
        let name = u32::from_le_bytes(raw[index..index + 4].try_into()?) as usize;
        let name_size = u32::from_le_bytes(raw[index + 4..index + 8].try_into()?) as usize;
        metadata.extend_from_slice(&raw[index..index + 20]);
        metadata.extend_from_slice(&raw[name..name + name_size]);
        file.write_all(&metadata)?;
        drop(file);
        let mapping = serde_json::json!({
            "version":1, "apk":apk,
            "files":[{"name":"data01.ykc", "offset":offset,"length":packed.len(),
            "size":raw.len(),"sha256":Sha256::digest(&raw).iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            "metadataOffset":offset+packed.len() as u64,"metadataLength":metadata.len(),
            "metadataSha256":Sha256::digest(&metadata).iter().map(|byte| format!("{byte:02x}")).collect::<String>()}]
        });
        let map_path = directory.join(".apk-resources.json");
        std::fs::write(&map_path, serde_json::to_vec(&mapping)?)?;
        // A valid raw file must never mask a broken/new APK mount during migration.
        let mut mounted = Resources::open(&directory, TextEncoding::Gbk)?;
        assert_eq!(mounted.manifest(), manifest);
        assert_eq!(mounted.game_id()?, identity);
        assert_eq!(mounted.read("ASSET.BIN")?, payload);
        drop(mounted);
        // Opening an archive only uses its small index, even if a payload block is damaged.
        // This prevents a regression to decoding multi-gigabyte archives to locate member names.
        let mut file = std::fs::OpenOptions::new().write(true).open(&apk)?;
        let data_offset = u64::from_le_bytes(packed[40..48].try_into()?);
        file.seek(std::io::SeekFrom::Start(offset + data_offset))?;
        file.write_all(&[0xff])?;
        drop(file);
        let mut damaged = Resources::open(&directory, TextEncoding::Gbk)?;
        assert_eq!(damaged.game_id()?, identity);
        assert!(damaged.read("asset.bin").is_err());
        drop(damaged);
        let mut bad = mapping;
        bad["files"][0]["offset"] = serde_json::json!(u64::MAX);
        std::fs::write(&map_path, serde_json::to_vec(&bad)?)?;
        assert!(Resources::open(&directory, TextEncoding::Gbk).is_err());
        std::fs::remove_dir_all(directory)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveIdentity {
    pub name: String,
    pub bytes: u64,
    pub index_fingerprint: String,
}

fn fingerprint(bytes: impl IntoIterator<Item = u8>) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub struct Resources {
    game_identity: std::sync::OnceLock<String>,
    archives: Vec<Archive>,
    members: BTreeMap<String, (usize, usize)>,
    images: BTreeMap<String, Arc<RgbaImage>>,
    scripts: BTreeMap<String, Arc<Script>>,
    encoding: TextEncoding,
    pub loaded_images: usize,
    pub loaded_scripts: usize,
}

impl Resources {
    pub fn manifest(&self) -> Vec<ArchiveIdentity> {
        self.archives
            .iter()
            .map(|archive| {
                let mut bytes = Vec::new();
                for entry in &archive.entries {
                    bytes.extend_from_slice(&entry.name_bytes);
                    bytes.push(0);
                    bytes.extend_from_slice(&entry.offset.to_le_bytes());
                    bytes.extend_from_slice(&entry.size.to_le_bytes());
                }
                ArchiveIdentity {
                    name: archive
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    bytes: archive.file_size,
                    index_fingerprint: fingerprint(bytes),
                }
            })
            .collect()
    }

    pub fn game_id(&self) -> Result<String> {
        if let Some(identity) = self.game_identity.get() {
            return Ok(identity.clone());
        }
        let identity = fingerprint(serde_json::to_vec(&self.manifest())?);
        let _ = self.game_identity.set(identity.clone());
        Ok(identity)
    }

    pub fn open(directory: &Path, encoding: TextEncoding) -> Result<Self> {
        let mapping = directory.join(".apk-resources.json");
        let archives = if mapping.exists() {
            Self::mounted_archives(directory, &mapping)?
        } else {
            Self::raw_archives(directory)?
        };
        Self::from_archives(archives, encoding)
    }

    fn raw_archives(directory: &Path) -> Result<Vec<Archive>> {
        let mut paths = Vec::new();
        for item in std::fs::read_dir(directory)? {
            let item = item?;
            let name = item.file_name().to_string_lossy().to_ascii_lowercase();
            if item.file_type()?.is_file() && crate::archive::is_archive_name(&name) {
                paths.push(item.path());
            }
        }
        paths.sort();
        if paths.is_empty() {
            return Err("no numbered data*.ykc or DAT*.dat Yuka archives found".into());
        }
        paths.into_iter().map(Archive::open).collect()
    }

    fn mounted_archives(directory: &Path, mapping: &Path) -> Result<Vec<Archive>> {
        #[derive(Deserialize)]
        struct Mount {
            version: u32,
            apk: std::path::PathBuf,
            files: Vec<MountedArchive>,
        }
        #[derive(Deserialize)]
        struct MountedArchive {
            name: String,
            offset: u64,
            length: u64,
            size: u64,
            sha256: String,
            #[serde(rename = "metadataOffset")]
            metadata_offset: u64,
            #[serde(rename = "metadataLength")]
            metadata_length: u64,
            #[serde(rename = "metadataSha256")]
            metadata_sha256: String,
        }
        if std::fs::metadata(mapping)?.len() > 128 * 1024 {
            return Err("APK resource map exceeds metadata limit".into());
        }
        let mount: Mount = serde_json::from_slice(&std::fs::read(mapping)?)?;
        if mount.version != 1
            || !mount.apk.is_absolute()
            || mount.files.is_empty()
            || mount.files.len() > 100
        {
            return Err("Invalid APK resource map version, path, or file count".into());
        }
        let mut files = mount.files;
        files.sort_by(|left, right| left.name.cmp(&right.name));
        let mut names = std::collections::BTreeSet::new();
        let mut regions = Vec::new();
        let mut archives = Vec::new();
        for file in files {
            let lower = file.name.to_ascii_lowercase();
            let valid_name = crate::archive::is_archive_name(&file.name);
            if !valid_name
                || !names.insert(lower)
                || file.sha256.len() != 64
                || !file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err("Invalid or duplicate APK archive identity".into());
            }
            let end = file
                .offset
                .checked_add(file.length)
                .ok_or("APK archive region overflow")?;
            if regions
                .iter()
                .any(|&(start, finish)| file.offset < finish && start < end)
            {
                return Err("APK archive regions overlap".into());
            }
            regions.push((file.offset, end));
            let metadata_end = file
                .metadata_offset
                .checked_add(file.metadata_length)
                .ok_or("APK directory region overflow")?;
            if !(32..=16 * 1024 * 1024).contains(&file.metadata_length)
                || file.metadata_sha256.len() != 64
                || !file
                    .metadata_sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
                || regions
                    .iter()
                    .any(|&(start, finish)| file.metadata_offset < finish && start < metadata_end)
            {
                return Err("Invalid or overlapping APK directory region".into());
            }
            regions.push((file.metadata_offset, metadata_end));
            let metadata = {
                use sha2::{Digest, Sha256};
                use std::io::{Read, Seek, SeekFrom};
                let mut apk = std::fs::File::open(&mount.apk)?;
                if metadata_end > apk.metadata()?.len() {
                    return Err("APK directory extends beyond installed file".into());
                }
                apk.seek(SeekFrom::Start(file.metadata_offset))?;
                let mut bytes = vec![0; file.metadata_length as usize];
                apk.read_exact(&mut bytes)?;
                let hash: String = Sha256::digest(&bytes)
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                if !hash.eq_ignore_ascii_case(&file.metadata_sha256) {
                    return Err("APK directory checksum mismatch".into());
                }
                bytes
            };
            // Keep the logical original name and length for existing save identities.
            archives.push(Archive::open_apk_blocks(
                &directory.join(file.name),
                &mount.apk,
                file.offset,
                file.length,
                file.size,
                &metadata,
            )?);
        }
        Ok(archives)
    }

    fn from_archives(input: Vec<Archive>, encoding: TextEncoding) -> Result<Self> {
        let mut archives = Vec::new();
        let mut members = BTreeMap::new();
        for mut archive in input {
            let mut local_names = BTreeMap::new();
            for index in 0..archive.entries.len() {
                let entry = &archive.entries[index];
                if entry.name_had_errors {
                    return Err(
                        format!("undecodable resource name in {}", archive.path.display()).into(),
                    );
                }
                let name = key(&entry.name);
                if let Some(&previous) = local_names.get(&name) {
                    // Some shipped archives contain the same image under two
                    // case variants. Collapse only byte-identical members.
                    if !archive.same_payload(previous, index)? {
                        return Err(format!(
                            "ambiguous resource name {}",
                            archive.entries[index].name
                        )
                        .into());
                    }
                    continue;
                }
                local_names.insert(name.clone(), index);
                // Higher-numbered data archives override earlier archives.
                members.insert(name, (archives.len(), index));
            }
            archives.push(archive);
        }
        Ok(Self {
            game_identity: std::sync::OnceLock::new(),
            archives,
            members,
            images: BTreeMap::new(),
            scripts: BTreeMap::new(),
            encoding,
            loaded_images: 0,
            loaded_scripts: 0,
        })
    }

    pub fn contains(&self, name: &str) -> bool {
        self.members.contains_key(&key(name))
    }

    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let &(archive, index) = self
            .members
            .get(&key(name))
            .ok_or_else(|| format!("resource not found: {name}"))?;
        self.archives[archive].read_entry(index, 256 * 1024 * 1024)
    }

    pub fn script(&mut self, name: &str) -> Result<Arc<Script>> {
        let name_key = key(name);
        if let Some(script) = self.scripts.get(&name_key) {
            return Ok(script.clone());
        }
        let script = Arc::new(Script::parse_with_encoding(
            &self.read(name)?,
            self.encoding,
        )?);
        script.disassemble()?;
        self.loaded_scripts += 1;
        self.scripts.insert(name_key, script.clone());
        Ok(script)
    }

    pub fn script_name(&self, script: &Arc<Script>) -> Option<&str> {
        self.scripts
            .iter()
            .find_map(|(name, loaded)| Arc::ptr_eq(script, loaded).then_some(name.as_str()))
    }

    pub fn image(&mut self, name: &str) -> Result<Arc<RgbaImage>> {
        let name_key = key(name);
        if let Some(image) = self.images.get(&name_key) {
            return Ok(image.clone());
        }
        let bytes = self.read(name)?;
        let ykg = Ykg::parse(&bytes)?;
        let color = ykg.color.as_ref().ok_or("YKG has no color image")?;
        let mut image = image::load_from_memory(&color.normalized_bytes())?.into_rgba8();
        if let Some(alpha) = &ykg.alpha {
            let mask = image::load_from_memory(&alpha.normalized_bytes())?.into_luma8();
            if image.dimensions() != mask.dimensions() {
                return Err("YKG alpha dimensions differ from color".into());
            }
            // LoveDere stores transparency (0 = opaque), unlike the later profiles.
            let inverse = self.contains("yks\\common\\common.yks")
                && self.contains("yks\\story\\common\\PROLOGUE_A.yks");
            for (pixel, mask) in image.pixels_mut().zip(mask.pixels()) {
                pixel[3] = if inverse { 255 - mask[0] } else { mask[0] };
            }
        }
        let image = Arc::new(image);
        // Keep a small working set. Scene layers retain their own Arc references.
        if self.images.len() >= 24 {
            self.images.clear();
        }
        self.loaded_images += 1;
        self.images.insert(name_key, image.clone());
        Ok(image)
    }

    /// Full-screen gallery variants must not accumulate in the story image cache.
    pub fn temporary_image(&mut self, name: &str) -> Result<Arc<RgbaImage>> {
        let image = self.image(name)?;
        self.images.remove(&key(name));
        Ok(image)
    }
}
