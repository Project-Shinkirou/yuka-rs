use crate::{
    adapter::{Player, probe},
    resources::Resources,
};
use shinki_emu_abi as abi;
use std::{
    io,
    path::{Path, PathBuf},
};

pub(super) struct Game {
    root: PathBuf,
    id: String,
    pub storage: PathBuf,
}
impl Game {
    pub fn load(root: &Path) -> io::Result<Option<Self>> {
        let Ok(profile) = probe(root) else {
            return Ok(None);
        };
        let id = Resources::open(root, profile.encoding)
            .and_then(|r| r.game_id())
            .map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Some(Self {
            root: root.to_owned(),
            id,
            storage: PathBuf::new(),
        }))
    }
    pub fn game_id(&self, _: &Path) -> String {
        self.id.clone()
    }
    pub fn surface(&self) -> abi::SurfaceInfo {
        let size = abi::Extent {
            width: 800,
            height: 600,
        };
        abi::SurfaceInfo {
            kind: abi::SURFACE_CPU,
            pixel_format: abi::PIXEL_RGBA8,
            color: abi::COLOR_SRGB,
            alpha: abi::ALPHA_OPAQUE,
            rows: abi::ROWS_TOP_DOWN,
            logical: size,
            raster: size,
            stride: 3200,
        }
    }
    pub fn start(self) -> crate::Result<Player> {
        let font = [
            self.storage.join("yuka.ttf"),
            PathBuf::from("C:/Windows/Fonts/msyh.ttc"),
            PathBuf::from("C:/Windows/Fonts/simhei.ttf"),
            PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
            PathBuf::from("/system/fonts/NotoSansCJK-Regular.ttc"),
            PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
        ]
        .into_iter()
        .find(|p| p.is_absolute() && p.is_file())
        .ok_or("no CJK font")?;
        Player::open(&self.root, &self.storage, std::fs::read(font)?)
    }
}
