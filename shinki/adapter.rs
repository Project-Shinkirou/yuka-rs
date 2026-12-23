use crate::{
    Result,
    desktop::Renderer,
    resources::Resources,
    runtime::{DEFAULT_SCRIPT, DOUSEI_ROUTES, LOVEDERE_SCRIPT, PLAY_SCRIPT, Runtime},
    script::TextEncoding,
    sound::{self, AudioEvent},
};
use std::path::{Path, PathBuf};
const _: () = assert!(shinki_emu_abi::CORE_LAYOUT == 0x53484b4900040002);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub entry: &'static str,
    pub encoding: TextEncoding,
}

pub fn probe(root: &Path) -> Result<Profile> {
    if root.join(".apk-resources.json").try_exists()? {
        return Err("APK manifest mounts require a trusted installer".into());
    }
    let resources = Resources::open(root, TextEncoding::Gbk)?;
    let (entry, encoding) = if !resources.contains(PLAY_SCRIPT)
        && DOUSEI_ROUTES.iter().all(|name| resources.contains(name))
    {
        (DOUSEI_ROUTES[0], TextEncoding::Gbk)
    } else if resources.contains(LOVEDERE_SCRIPT)
        && resources.contains(r"yks\story\common\PROLOGUE_A.yks")
    {
        (LOVEDERE_SCRIPT, TextEncoding::ShiftJis)
    } else if resources.contains(PLAY_SCRIPT) {
        (PLAY_SCRIPT, TextEncoding::Gbk)
    } else if resources.contains(DEFAULT_SCRIPT) {
        (DEFAULT_SCRIPT, TextEncoding::Gbk)
    } else {
        return Err("no supported Yuka startup script".into());
    };
    drop(resources);
    Resources::open(root, encoding)?.script(entry)?;
    Ok(Profile { entry, encoding })
}

/// Keep each instance on its own worker. Upstream audio uses thread-local state.
pub struct Player {
    pub(crate) root: PathBuf,
    pub runtime: Runtime,
    renderer: Renderer,
    pub(crate) menu: crate::desktop::Frontend,
    pub(crate) saves: PathBuf,
}
impl Player {
    pub fn open(root: &Path, storage: &Path, font: Vec<u8>) -> Result<Self> {
        let profile = probe(root)?;
        let renderer = Renderer::new(font)?;
        let mut runtime =
            Runtime::new_unstarted(root, profile.entry, profile.encoding, false, false, 0)?;
        let id = runtime.game_id()?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid game id".into());
        }
        let saves = storage.join(id);
        std::fs::create_dir_all(&saves)?;
        sound::configure_cache(saves.join("audio-cache"))?;
        runtime.configure_save_directory(saves.clone());
        runtime.load_native_globals()?;
        let menu = crate::desktop::Frontend::new(&mut runtime, profile.entry)?;
        Ok(Self {
            root: root.to_owned(),
            runtime,
            renderer,
            menu,
            saves,
        })
    }
    pub fn frame(&mut self) -> Result<&[u32]> {
        self.menu
            .draw(&mut self.runtime, &mut self.renderer, &self.saves)
    }
    pub fn save(&self, slot: u16) -> Result<()> {
        if !self.runtime.can_save() {
            return Err("save unavailable".into());
        }
        self.runtime
            .save_native(&self.saves.join(format!("savedata.{slot:03}")))
    }
    pub fn load(&mut self, slot: u16) -> Result<()> {
        self.runtime
            .load_native(&self.saves.join(format!("savedata.{slot:03}")))?;
        self.menu.replaced = true;
        Ok(())
    }
    pub fn audio(&mut self) -> Vec<AudioEvent> {
        self.runtime.drain_audio_events()
    }
    pub fn completed(&mut self, slot: i32, generation: u64, error: Option<String>) {
        self.runtime.audio_completed(slot, generation, error)
    }
    pub fn shutdown(&mut self) -> Result<Vec<AudioEvent>> {
        self.runtime.stop_audio();
        self.runtime.flush_native_globals()?;
        Ok(self.audio())
    }
}
impl Player {
    pub fn has_save(&self, slot: u16) -> bool {
        self.saves.join(format!("savedata.{slot:03}")).is_file()
    }
}
