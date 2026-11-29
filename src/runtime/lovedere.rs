//! LoveDere 1.02 startup values and menus, read from Start/createText/title_main.
use super::*;
use crate::native_save::{NativeDrawable, NativeSave, read_u32, write_u32};
use image::RgbaImage;
use std::sync::Arc;

pub(super) const DEFAULTS: &[(i32, i32)] = &[
    (2, 0),
    (3, 0),
    (4, 24),
    (5, 3200),
    (10, 1),
    (11, 0),
    (12, 0),
    (13, 0),
    (14, 1),
    (15, 1),
    (16, 1),
    (20, 700),
    (21, 700),
    (22, 1000),
    (23, 1000),
    (24, 1000),
    (25, 1000),
    (26, 1000),
    (27, 1000),
    (28, 1000),
    (29, 1000),
    (30, 1000),
    (31, 1000),
    (32, 1000),
];

#[cfg(any(target_os = "android", test))]
pub(super) const SAMPLES: [(&str, i32); 12] = [
    ("ogg\\Voice\\Titose\\TI_AF_05_TI_001.ogg", 22),
    ("ogg\\Voice\\etc_Man\\CO_12_M11_001.ogg", 30),
    ("ogg\\voice\\etc_Lady\\TI_GD_01_W15_066.ogg", 31),
    ("ogg\\Voice\\Titose\\TI_AF_06_TI_006.ogg", 22),
    ("ogg\\Voice\\kokoro\\KO_GD_08_KO_001.ogg", 24),
    ("ogg\\Voice\\hinano\\HI_IN_04_HI_060.ogg", 25),
    ("ogg\\Voice\\mimi\\MI_IN_03_MI_048.ogg", 23),
    ("ogg\\Voice\\aki\\TI_GD_07_AK_014.ogg", 26),
    ("ogg\\Voice\\aoi\\KO_IN_01_AO_001.ogg", 27),
    ("ogg\\Voice\\Mentaro\\CO_11_MN_001.ogg", 28),
    ("ogg\\Voice\\Jyun\\CO_11_JY_014.ogg", 29),
    ("ogg\\sound\\click2.ogg", 21),
];

pub(super) fn configure_sound(sound: &mut Sound) -> Result<()> {
    sound.set_voice_range(10, 19)?;
    // Group 1 is unused here; move its old-player SE range out of the way.
    sound.group_set(1, 10000, 10000)?;
    for (group, first, last) in [(0, 1, 9), (2, 100, 599), (3, 90, 99)] {
        sound.group_set(group, first, last)?;
    }
    for group in 4..=13 {
        sound.group_set(group, group + 6, group + 6)?;
    }
    Ok(())
}

fn layer(image: Arc<RgbaImage>, x: i32, y: i32, visible: bool) -> Layer {
    Layer {
        image,
        x,
        y,
        visible,
        opacity: 255,
        additive_color: [0; 3],
        source_rect: None,
        sepia_filter: false,
        invert_filter: false,
        grayscale_filter: false,
        children: BTreeMap::new(),
    }
}

pub(super) fn external_mask_image(
    resources: &mut Resources,
    color: &str,
    mask: &str,
) -> Result<Arc<RgbaImage>> {
    let color = resources.image(color)?;
    let bytes = resources.read(mask)?;
    let ykg = crate::graphics::Ykg::parse(&bytes)?;
    let plane = ykg
        .alpha
        .as_ref()
        .ok_or("LoveDere external mask has no alpha plane")?;
    let alpha = image::load_from_memory(&plane.normalized_bytes())?.into_luma8();
    if color.dimensions() != alpha.dimensions() {
        return Err("LoveDere external mask dimensions differ".into());
    }
    let mut result = (*color).clone();
    for (pixel, alpha) in result.pixels_mut().zip(alpha.pixels()) {
        // LoveDere's mask stores transparency (0 opaque), unlike the later
        // Loverable archives. Preserve every intermediate antialias value.
        pixel[3] = 255 - alpha[0];
    }
    Ok(Arc::new(result))
}

impl Runtime {
    pub fn is_lovedere(&self) -> bool {
        self.resources.contains(LOVEDERE_SCRIPT)
    }

    pub fn menu_areas(&self) -> &BTreeMap<String, Vec<Value>> {
        &self.menu_areas
    }

    pub fn commu_info(&self) -> serde_json::Value {
        let read = |id| match self.stack.last().and_then(|activation| {
            activation.vm.memory().get(&Slot::IntegerVariable {
                bank: "Flag".into(),
                id,
            })
        }) {
            Some(Value::Integer(value)) => *value,
            _ => 0,
        };
        let flags: BTreeMap<_, _> = [500, 700, 800, 600]
            .into_iter()
            .flat_map(|base| base..base + 5)
            .chain([552])
            .map(|id| (id, read(id)))
            .collect();
        serde_json::json!({ "flags": flags })
    }

    pub(super) fn initialize_lovedere_metadata(&mut self) -> Result<()> {
        for (id, value) in [(500, 250), (510, 500), (86, 2), (88, 1)] {
            if self.global_flag(id) == 0 {
                self.set_global_flag(id, value)?;
            }
        }
        let vm = &mut self.stack.last_mut().unwrap().vm;
        for (bank, id, value) in [
            ("GlobalString", 0, "らぶでれーしょん！ Ver1.02"),
            ("GlobalString", 1, "らぶでれーしょん！ "),
            ("String", 25, "0"),
            ("String", 26, "1"),
        ] {
            vm.set_variable(
                Slot::StringVariable {
                    bank: bank.into(),
                    id,
                },
                text_value_encoded(value, self.encoding),
            )?;
        }
        vm.set_variable(
            Slot::IntegerVariable {
                bank: "Flag".into(),
                id: 290,
            },
            Value::Integer(1),
        )?;
        // createText/CreateMemu install these resources before story entry.
        for (slot, path, x, y) in [
            (10, "window\\ld_optalt0", 770, 0),
            (11, "window\\ld_window", 0, 408),
            (13, "damy", 32, 466),
            (14, "damy", 13, 411),
            (15, "damy", 0, 0),
            (100, "window\\ld_winbt", 0, 0),
            (101, "window\\ld_winalt", 0, 0),
            (102, "window\\ld_optalt", 0, 0),
            (103, "window\\ld_optbt1", 0, 0),
            (120, "damy", 0, 0),
            (121, "icon\\mode_icon", 0, 0),
            (400, "history\\ld_back", 0, 0),
            (401, "history\\ld_bacbtn", 0, 0),
            (499, "history\\ld_bacicon", 0, 0),
        ] {
            let path = format!("ykg\\system\\{path}.ykg");
            let image = self.resources.image(&path)?;
            self.scene.layers.insert(slot, layer(image, x, y, false));
            self.layer_sources.insert(slot, path);
        }
        self.scene.dialogue_offset = (-66, -16);
        self.scene.speaker_offset = (13, -31);
        self.apply_option_effects();
        Ok(())
    }

    pub(super) fn lovedere_title_scene(&mut self) -> Result<Scene> {
        let mut scene = Scene {
            dialogue_visible: false,
            ..Scene::default()
        };
        for (slot, path) in [(0, "ld_newtitle2"), (1, "ld_newtitle")] {
            let image = self.resources.image(&format!("ykg\\title\\{path}.ykg"))?;
            scene.layers.insert(slot, layer(image, 0, 0, true));
        }
        for (id, y) in [(0, 280), (1, 334), (2, 388), (3, 442), (4, 496)] {
            if id == 3 && self.global_flag(200) == 0 {
                continue;
            }
            let image = self.ui_image("ykg\\title\\ld_newtitlebt.ykg", id)?;
            scene.layers.insert(id + 2, layer(image, 288, y, true));
        }
        Ok(scene)
    }

    pub(super) fn initialize_lovedere_options(&mut self) -> Result<()> {
        if self.global_flag(60) == 0 {
            for &(id, value) in DEFAULTS {
                self.set_global_flag(id, value)?;
            }
            self.set_global_flag(60, 1)?;
        }
        self.apply_lovedere_options();
        Ok(())
    }

    pub(super) fn apply_lovedere_options(&mut self) {
        for (group, id) in [(0, 20), (2, 21), (3, 32)]
            .into_iter()
            .chain((4..=13).map(|group| (group, group + 18)))
        {
            self.sound.group_volume(group, self.global_flag(id));
        }
        self.sound.set_auto_duck(false);
        let opacity = self.settings().window_alpha;
        if let Some(layer) = self.scene.layers.get_mut(&11) {
            layer.opacity = opacity;
        }
    }

    pub(super) fn update_lovedere_settings(&mut self, patch: BTreeMap<i32, i32>) -> Result<()> {
        for (&id, &value) in &patch {
            let valid = match id {
                2 | 3 | 11..=13 | 16 => (0..=1).contains(&value),
                10 | 14 | 15 => (0..=2).contains(&value),
                4 => (0..=66).contains(&value),
                5 => (0..=7200).contains(&value),
                20..=32 => (0..=1000).contains(&value),
                _ => false,
            };
            if !valid {
                return Err(format!("unsupported LoveDere GlobalFlag[{id}]={value}").into());
            }
        }
        let mut expanded = patch.clone();
        // opt_vo_setting SET_00/01/02 assign the native child volumes;
        // aggregate controls are not additional gain multipliers.
        for (&id, &value) in &patch {
            let children: &[i32] = match id {
                32 => &[22, 23, 24, 25, 26, 27, 28, 29, 30, 31],
                30 => &[28, 29],
                31 => &[22, 23, 24, 25, 26, 27],
                _ => &[],
            };
            for &child in children {
                expanded.insert(child, value);
            }
        }
        expanded.extend(patch);
        for (id, value) in expanded {
            self.set_global_flag(id, value)?;
        }
        self.apply_lovedere_options();
        self.flush_native_globals()
    }

    pub(super) fn complete_lovedere_native_ui(&self, save: &mut NativeSave) -> Result<()> {
        // Native createMemu stores five button sprites in window layer 11.
        let window = save
            .layers
            .iter_mut()
            .find(|l| read_u32(&l.header, 8).ok() == Some(11))
            .ok_or("LoveDere save has no original window layer")?;
        if window
            .items
            .iter()
            .any(|i| read_u32(&i.header, 8).ok() == Some(1))
        {
            return Ok(());
        }
        for (id, y) in [(1u32, 46u32), (2, 73), (3, 100), (4, 127), (5, 154)] {
            let mut item = NativeDrawable::default();
            for (at, value) in [
                (8, 1),
                (0xc, 1),
                (0x10, 754),
                (0x14, y),
                (0x18, 24),
                (0x1c, 24),
                (0x20, 0),
                (0x24, (id - 1) * 25),
                (0x28, 25),
                (0x2c, id * 25),
                (0x30, i32::MAX as u32),
                (0x34, 100),
                (0x38, 1),
                (0x48, id - 1),
                (0x5c, id),
                (0x60, 1),
            ] {
                write_u32(&mut item.header, at, value)?;
            }
            write_u32(&mut item.header, 0x18, 25)?;
            write_u32(&mut item.header, 0x1c, 25)?;
            item.extra = [0, (id - 1) * 25, 25, 25, 0, 1, 0, 0]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect();
            window.items.push(item);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_save::{AlreadyDat, SystemDat};
    use image::GenericImageView;
    use std::fs;

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_pc_codec_story_settings_and_native_roundtrip() -> Result<()> {
        let game = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        let save_dir = game.join("save");
        let original_slot = fs::read(save_dir.join("savedata.001"))?;
        let slot = NativeSave::parse(&original_slot)?;
        assert_eq!(slot.to_bytes()?, original_slot);
        assert_eq!(
            image::load_from_memory(&slot.thumbnail)?.dimensions(),
            (80, 60)
        );
        let original_system = fs::read(save_dir.join("System.dat"))?;
        let mut system = SystemDat::parse(&original_system)?;
        assert_eq!(system.header.len(), 0x68);
        assert_eq!(system.to_bytes()?, original_system);
        system.flags[22] = 321;
        let changed = system.to_bytes()?;
        let roundtrip = SystemDat::parse(&changed)?;
        assert_eq!(roundtrip.flags[22], 321);
        assert_eq!(roundtrip.header.len(), 0x68);
        assert_eq!(roundtrip.fonts, system.fonts);
        let already = fs::read(save_dir.join("Already.dat"))?;
        assert_eq!(AlreadyDat::parse(&already)?.to_bytes()?, already);
        let output = std::env::temp_dir().join(format!(
            "yuka-lovedere-native-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&output)?;
        let mut runtime = Runtime::new_native(
            &game,
            LOVEDERE_SCRIPT,
            TextEncoding::ShiftJis,
            true,
            true,
            0,
            output.clone(),
        )?;
        assert!(runtime.is_lovedere());
        assert!(runtime.waiting_key());
        assert!(runtime.can_save());
        assert_eq!(runtime.player_name().family, "主人");
        assert_eq!(runtime.player_name().given, "公");
        assert_eq!(runtime.global_flag(20), 700);
        assert_eq!(runtime.settings().text_speed_ms, 24);
        for _ in 0..80 {
            runtime.advance()?;
        }
        while runtime.layer_masks.is_empty() && runtime.pages < 200 {
            runtime.advance()?;
        }
        assert!(runtime.pages >= 80);
        assert!(!runtime.layer_masks.is_empty());
        assert!(!runtime.scene.dialogue.is_empty());
        let fresh = output.join("savedata.002");
        runtime.save_native(&fresh)?;
        let bytes = fs::read(&fresh)?;
        let native = NativeSave::parse(&bytes)?;
        assert!(
            native
                .layers
                .iter()
                .any(|layer| !layer.mask_path.is_empty())
        );
        assert_eq!(
            image::load_from_memory(&native.thumbnail)?.dimensions(),
            (80, 60)
        );
        assert_eq!(native.to_bytes()?, bytes);
        let before = runtime.scene.dialogue.clone();
        let masked_pixels: BTreeMap<_, _> = runtime
            .layer_masks
            .keys()
            .map(|slot| (*slot, runtime.scene.layers[slot].image.clone()))
            .collect();
        runtime.advance()?;
        runtime.load_native(&fresh)?;
        assert_eq!(runtime.scene.dialogue, before);
        assert!(!runtime.layer_masks.is_empty());
        for (slot, image) in masked_pixels {
            assert_eq!(runtime.scene.layers[&slot].image, image);
        }
        runtime.advance()?;
        runtime.update_settings([(20, 275), (22, 310), (31, 125)].into())?;
        assert_eq!(runtime.global_flag(20), 275);
        assert_eq!(runtime.global_flag(22), 310);
        assert_eq!(runtime.global_flag(31), 125);
        runtime.update_settings([(32, 450), (5, 7200)].into())?;
        assert_eq!(runtime.settings().auto_delay_ms, 7200);
        for id in 22..=32 {
            assert_eq!(runtime.global_flag(id), 450);
        }
        for group in 3..=13 {
            assert_eq!(runtime.sound.group_volume_get(group)?, 450);
        }
        runtime.update_settings([(30, 200), (31, 600), (24, 825)].into())?;
        for id in [28, 29, 30] {
            assert_eq!(runtime.global_flag(id), 200);
        }
        for id in [22, 23, 25, 26, 27, 31] {
            assert_eq!(runtime.global_flag(id), 600);
        }
        assert_eq!(runtime.sound.group_volume_get(6)?, 825);
        let stored = SystemDat::parse(&fs::read(output.join("System.dat"))?)?;
        assert_eq!(stored.header.len(), 0x68);
        assert_eq!(stored.flags[5], 7200);
        assert_eq!(stored.flags[24], 825);
        runtime.restart()?;
        assert_eq!(runtime.global_flag(24), 825);
        assert_eq!(runtime.sound.group_volume_get(6)?, 825);
        runtime.reset_settings("voice")?;
        for id in 22..=32 {
            assert_eq!(runtime.global_flag(id), 1000);
        }
        assert_eq!(runtime.global_flag(5), 7200);
        runtime.reset_settings("text")?;
        assert_eq!(runtime.global_flag(5), 3200);
        for &(path, _) in &SAMPLES {
            assert!(runtime.resources.read(path)?.starts_with(b"OggS"));
        }
        runtime.set_player_name(settings::PlayerName {
            family: "山田".into(),
            given: "太郎".into(),
        })?;
        assert_eq!(runtime.player_name().family, "山田");
        assert_eq!(runtime.commu_info()["flags"]["500"], 0);
        runtime.load_native(&save_dir.join("savedata.001"))?;
        assert!(runtime.waiting_key());
        let pc_before = runtime.scene.dialogue.clone();
        runtime.save_native(&output.join("savedata.pc-roundtrip"))?;
        runtime.load_native(&output.join("savedata.pc-roundtrip"))?;
        assert_eq!(runtime.scene.dialogue, pc_before);
        runtime.advance()?;
        assert!(runtime.waiting_key());
        assert_eq!(fs::read(save_dir.join("savedata.001"))?, original_slot);
        assert_eq!(fs::read(save_dir.join("System.dat"))?, original_system);
        assert_eq!(fs::read(save_dir.join("Already.dat"))?, already);
        fs::remove_dir_all(&output)?;
        Ok(())
    }

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_prologues_and_common_story_execute() -> Result<()> {
        let game = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        let mut runtime = Runtime::new(
            &game,
            LOVEDERE_SCRIPT,
            TextEncoding::ShiftJis,
            true,
            true,
            0,
        )?;
        while runtime.pages < 1500 && !runtime.scene.finished {
            if !runtime.scene.choices.is_empty() {
                runtime.choose(0)?;
            } else {
                runtime.advance()?;
            }
        }
        assert!(
            runtime.pages >= 1500,
            "{}",
            serde_json::to_string(&runtime.report())?
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_external_mask_uses_inverse_transparency_for_every_pixel() -> Result<()> {
        let game = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        let mut resources = Resources::open(&game, TextEncoding::ShiftJis)?;
        let color_path = "ykg\\ta\\MN01SC0001.YKG";
        let mask_path = "ykg\\ta\\MN01SC00_M1.YKG";
        let source_color = resources.image(color_path)?;
        let bytes = resources.read(mask_path)?;
        let ykg = crate::graphics::Ykg::parse(&bytes)?;
        let original_mask =
            image::load_from_memory(&ykg.alpha.as_ref().unwrap().normalized_bytes())?.into_rgb8();
        let composed = external_mask_image(&mut resources, color_path, mask_path)?;
        let (mut opaque, mut transparent, mut intermediate) = (0usize, 0usize, 0usize);
        for ((actual, mask), original) in composed
            .pixels()
            .zip(original_mask.pixels())
            .zip(source_color.pixels())
        {
            assert_eq!(mask[0], mask[1]);
            assert_eq!(mask[1], mask[2]);
            assert_eq!(actual[3], 255 - mask[0]);
            assert_eq!(actual.0[..3], original.0[..3]);
            match mask[0] {
                0 => opaque += 1,
                255 => transparent += 1,
                _ => intermediate += 1,
            }
        }
        assert!(opaque > 0 && transparent > 0 && intermediate > 0);
        eprintln!(
            "LoveDere original 800x600 mask: opaque={opaque}, transparent={transparent}, intermediate={intermediate}; all RGBA pixels verified"
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_native_timer_credit_rolls_and_filter_reset() -> Result<()> {
        let game = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        for role in ["HI", "HR", "KO", "MI", "TI"] {
            let script = format!("yks\\roll\\roll_{role}.YKS");
            let mut runtime =
                Runtime::new_unstarted(&game, &script, TextEncoding::ShiftJis, true, true, 0)?;
            assert_eq!(
                runtime.host("TimerGet", &[Value::Integer(1)])?,
                Some(Value::Integer(0))
            );
            assert_eq!(
                runtime.host("TimerGet", &[Value::Integer(16)])?,
                Some(Value::Integer(0))
            );
            let now = Instant::now();
            runtime.timers.insert(1, now - Duration::from_millis(1234));
            runtime.paused_at = Some(now);
            assert_eq!(
                runtime.host("TimerGet", &[Value::Integer(1)])?,
                Some(Value::Integer(1234))
            );
            runtime.paused_at = None;
            runtime.host("GraphicFilter", &[Value::Integer(9), Value::Integer(3)])?;
            assert!(runtime.scene.layers[&9].invert_filter);
            runtime.host("GraphicFilter", &[Value::Integer(9), Value::Integer(0)])?;
            let layer = &runtime.scene.layers[&9];
            assert!(!layer.invert_filter && !layer.sepia_filter && !layer.grayscale_filter);
            // The original script's manual staff-roll mode advances each real
            // credit block on KeyWait while forcing its clock comparison high.
            runtime.stack[0].vm.set_variable(
                Slot::IntegerVariable {
                    bank: "Flag".into(),
                    id: 199,
                },
                Value::Integer(1),
            )?;
            runtime.drive()?;
            for _ in 0..40 {
                if runtime.scene.finished {
                    break;
                }
                if matches!(runtime.waiting, Waiting::Timer(_)) {
                    runtime.waiting = Waiting::Timer(Instant::now());
                    runtime.tick()?;
                }
                assert!(
                    runtime.waiting_key(),
                    "{role} {}",
                    serde_json::to_string(&runtime.report())?
                );
                runtime.advance()?;
            }
            assert!(runtime.scene.finished, "{role}");
            assert!(runtime.pages >= 20, "{role}: {}", runtime.pages);
            assert!(runtime.report().host_commands.contains_key("TimerGet"));
            eprintln!(
                "LoveDere original roll {role}: complete, {} credit waits",
                runtime.pages
            );
        }
        for fast in [false, true] {
            let mut polling = Runtime::new_unstarted(
                &game,
                "yks\\roll\\roll_HI.YKS",
                TextEncoding::ShiftJis,
                fast,
                true,
                0,
            )?;
            polling.set_global_flag(10, 2)?;
            polling.drive()?;
            assert!(matches!(polling.waiting, Waiting::Timer(_)));
            assert!(polling.report().host_commands.contains_key("TimerGet"));
            assert!(!polling.scene.finished);
        }
        Ok(())
    }
}
