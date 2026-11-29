//! A bounded desktop host for Yuka's ordinary opening-story commands.
use crate::{
    Result,
    desktop::{Layer, Scene},
    resources::Resources,
    script::{Text, TextEncoding},
    sound::Sound,
    vm::{Event, Slot, Value, Vm},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const DEFAULT_SCRIPT: &str = "yks\\story\\common\\PROLOGUE1.YKS";
pub const PLAY_SCRIPT: &str = "yks\\root\\root_Common.yks";
pub const LOVEDERE_SCRIPT: &str = "yks\\common\\common.yks";
/// Character order from Dousei's select01/select02 scripts.
pub const DOUSEI_ROUTES: [&str; 5] = [
    "yks\\root\\root_kaho.yks",
    "yks\\root\\root_tugumi.yks",
    "yks\\root\\root_tinatu.yks",
    "yks\\root\\root_satuki.yks",
    "yks\\root\\root_nanako.yks",
];

mod extras;
mod graphics_host;
mod lovedere;
mod movie;
mod native_globals;
mod native_persistence;
mod native_thumbnail;
mod persistence;
mod playback;
mod settings;
mod text_overlay;
mod ui;
use graphics_host::GraphicsEffects;
pub use movie::MovieRequest;
pub use playback::{DialogueEntry, PlaybackMode};
pub use settings::{PlayerName, Settings};
pub use text_overlay::TextOverlay;
pub use ui::SaveInfo;

struct Activation {
    name: String,
    vm: Vm,
}
#[derive(Clone, Copy)]
enum Waiting {
    Ready,
    Key,
    Timer(Instant),
    Sound(i32),
    Voice,
    Choice,
    Movie,
}
struct Scroll {
    slot: i32,
    from: (i32, i32),
    to: (i32, i32),
    start: Instant,
    duration: Duration,
}

impl Scroll {
    fn from_arguments(slot: i32, from: (i32, i32), args: &[Value], start: Instant) -> Result<Self> {
        let interval = int(args, 1)?;
        let (to, duration) = match args.len() {
            4 => ((int(args, 2)?, int(args, 3)?), duration(interval)),
            5 => {
                // LoveDere.exe 0x42f111 normalizes (target-current), then
                // multiplies by abs(arg2)/arg1 pixels per millisecond.
                // Four arguments instead divide the full delta by arg1.
                let to = (int(args, 3)?, int(args, 4)?);
                let distance = (f64::from(to.0) - f64::from(from.0))
                    .hypot(f64::from(to.1) - f64::from(from.1));
                let speed = i64::from(int(args, 2)?).abs();
                let duration = if interval <= 0 || distance == 0.0 {
                    Duration::ZERO
                } else if speed == 0 {
                    return Err("GraphicScroll has zero speed for a nonzero distance".into());
                } else {
                    Duration::from_secs_f64(distance * f64::from(interval) / speed as f64 / 1000.0)
                };
                (to, duration)
            }
            _ => return Err("GraphicScroll requires four or five verified arguments".into()),
        };
        Ok(Self {
            slot,
            from,
            to,
            start,
            duration,
        })
    }

    fn position_at(&self, now: Instant) -> (i32, i32) {
        let fraction = (now.saturating_duration_since(self.start).as_secs_f32()
            / self.duration.as_secs_f32().max(0.001))
        .min(1.0);
        (
            (self.from.0 as f32 + (self.to.0 - self.from.0) as f32 * fraction) as i32,
            (self.from.1 as f32 + (self.to.1 - self.from.1) as f32 * fraction) as i32,
        )
    }
}
struct Fade {
    start: Instant,
    duration: Duration,
}

#[cfg(test)]
mod scroll_tests {
    use super::*;

    #[test]
    fn graphic_scroll_distinguishes_duration_from_distance_based_speed() -> Result<()> {
        let make = |from, args: &[i32]| {
            Scroll::from_arguments(
                0,
                from,
                &args.iter().copied().map(Value::Integer).collect::<Vec<_>>(),
                Instant::now(),
            )
        };
        let ordinary = make((10, 20), &[0, 2000, -160, -60])?;
        assert_eq!(ordinary.to, (-160, -60));
        assert_eq!(ordinary.duration, Duration::from_millis(2000));
        // Original KO_AF_04 @785, from (0,0): speed 100px per 1000ms,
        // not a request to move to (100,-160) in 1000ms.
        let original = make((0, 0), &[0, 1000, 100, -160, -60])?;
        assert_eq!(original.to, (-160, -60));
        assert!((original.duration.as_secs_f64() - 1.708800749).abs() < 1e-9);
        let horizontal = make((30, 10), &[0, 2000, 50, -20, 10])?;
        assert_eq!(horizontal.duration, Duration::from_secs(2));
        let negative_speed = make((30, 10), &[0, 2000, -50, -20, 10])?;
        assert_eq!(negative_speed.duration, horizontal.duration);
        assert_eq!(
            horizontal.position_at(horizontal.start + Duration::from_secs(1)),
            (5, 10)
        );
        assert_eq!(
            horizontal.position_at(horizontal.start + Duration::from_secs(3)),
            (-20, 10)
        );
        assert_eq!(
            make((30, 10), &[0, 1000, 100, 30, 10])?.duration,
            Duration::ZERO
        );
        assert_eq!(
            make((30, 10), &[0, 0, 100, -20, 10])?.duration,
            Duration::ZERO
        );
        assert!(make((0, 0), &[0, 1000, 0, 10, 10]).is_err());
        assert!(make((0, 0), &[0, 1000, 10, 10, 10, 1]).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_real_runtime_uses_five_argument_scroll_target_and_speed() -> Result<()> {
        let directory = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        let mut runtime = Runtime::new_unstarted(
            &directory,
            LOVEDERE_SCRIPT,
            TextEncoding::ShiftJis,
            false,
            true,
            0,
        )?;
        runtime.host(
            "GraphicLoad",
            &[
                Value::Integer(0),
                text_value_encoded("ykg\\system\\black.ykg", TextEncoding::ShiftJis),
                Value::Integer(0),
                Value::Integer(0),
            ],
        )?;
        let args: Vec<_> = [0, 1000, 100, 300, 400]
            .into_iter()
            .map(Value::Integer)
            .collect();
        runtime.host("GraphicScroll", &args)?;
        assert_eq!(runtime.scrolls.len(), 1);
        let scroll = &runtime.scrolls[0];
        assert_eq!(scroll.to, (300, 400));
        assert_eq!(scroll.duration, Duration::from_secs(5));
        assert_eq!(
            scroll.position_at(scroll.start + Duration::from_secs(1)),
            (60, 80)
        );
        runtime.host("GraphicScrollWait", &[Value::Integer(0)])?;
        assert!(
            matches!(runtime.waiting, Waiting::Timer(deadline) if deadline == runtime.scrolls[0].start + Duration::from_secs(5))
        );
        runtime.fast = true;
        runtime.host("GraphicScroll", &args)?;
        assert!(runtime.scrolls.is_empty());
        assert_eq!(
            (runtime.scene.layers[&0].x, runtime.scene.layers[&0].y),
            (300, 400)
        );
        // Preserve the original four-argument duration contract.
        runtime.fast = false;
        let args: Vec<_> = [0, 750, -20, -30].into_iter().map(Value::Integer).collect();
        runtime.host("GraphicScroll", &args)?;
        assert_eq!(runtime.scrolls[0].to, (-20, -30));
        assert_eq!(runtime.scrolls[0].duration, Duration::from_millis(750));
        Ok(())
    }

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_message_effect_positions_survive_native_and_json_reload() -> Result<()> {
        let game = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        let output = std::env::temp_dir().join(format!(
            "yuka-lovedere-msg-position-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&output)?;
        let mut runtime = Runtime::new_native(
            &game,
            LOVEDERE_SCRIPT,
            TextEncoding::ShiftJis,
            true,
            true,
            0,
            output.clone(),
        )?;
        let check = |runtime: &Runtime, window: (i32, i32), speaker: (i32, i32)| {
            assert_eq!(
                runtime.scene.dialogue_offset,
                (window.0 - 66, window.1 - 424)
            );
            assert_eq!(runtime.scene.speaker_offset, (speaker.0, speaker.1 - 442));
            assert_eq!(
                (runtime.scene.layers[&11].x, runtime.scene.layers[&11].y),
                window
            );
            assert_eq!(
                (runtime.scene.layers[&14].x, runtime.scene.layers[&14].y),
                speaker
            );
            // The separate upper-right menu handle does not move with the window.
            assert_eq!(
                (runtime.scene.layers[&10].x, runtime.scene.layers[&10].y),
                (770, 0)
            );
        };
        for (index, (window, speaker)) in [
            ((-30, 408), (-17, 411)),
            ((0, 438), (13, 441)),
            ((30, 378), (43, 381)),
        ]
        .into_iter()
        .enumerate()
        {
            runtime.host(
                "GraphicMove",
                &[
                    Value::Integer(11),
                    Value::Integer(window.0),
                    Value::Integer(window.1),
                ],
            )?;
            runtime.host(
                "GraphicMove",
                &[
                    Value::Integer(14),
                    Value::Integer(speaker.0),
                    Value::Integer(speaker.1),
                ],
            )?;
            check(&runtime, window, speaker);
            let native = output.join(format!("savedata.{:03}", index + 2));
            runtime.save_native(&native)?;
            runtime.host(
                "GraphicMove",
                &[Value::Integer(11), Value::Integer(0), Value::Integer(408)],
            )?;
            runtime.host(
                "GraphicMove",
                &[Value::Integer(14), Value::Integer(13), Value::Integer(411)],
            )?;
            runtime.load_native(&native)?;
            check(&runtime, window, speaker);
            let json = output.join(format!("position-{index}.json"));
            runtime.save(&json)?;
            runtime.host(
                "GraphicMove",
                &[Value::Integer(11), Value::Integer(0), Value::Integer(408)],
            )?;
            runtime.host(
                "GraphicMove",
                &[Value::Integer(14), Value::Integer(13), Value::Integer(411)],
            )?;
            runtime.load(&json)?;
            check(&runtime, window, speaker);
        }
        std::fs::remove_dir_all(output)?;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct DemoReport {
    pub pages: usize,
    pub instructions: usize,
    pub images_decoded: usize,
    pub scripts_loaded: usize,
    pub sounds_decoded: usize,
    pub audio_enabled: bool,
    pub audio_warning: Option<String>,
    pub script: String,
    pub pc: u32,
    pub finished: bool,
    pub end_reason: Option<String>,
    pub host_commands: BTreeMap<String, usize>,
    pub approximations: BTreeSet<String>,
    pub choices: Vec<String>,
}

pub struct Runtime {
    pub scene: Scene,
    resources: Resources,
    sound: Sound,
    stack: Vec<Activation>,
    waiting: Waiting,
    scrolls: Vec<Scroll>,
    fade: Option<Fade>,
    draw_before: Option<BTreeMap<i32, Layer>>,
    fast: bool,
    page_limit: usize,
    pub pages: usize,
    instructions: usize,
    commands: BTreeMap<String, usize>,
    approximations: BTreeSet<String>,
    directory: PathBuf,
    entry: String,
    encoding: TextEncoding,
    muted: bool,
    paused_at: Option<Instant>,
    layer_sources: BTreeMap<i32, String>,
    layer_masks: BTreeMap<i32, String>,
    menu_areas: BTreeMap<String, Vec<Value>>,
    chapter: String,
    window_title: String,
    page_voice_paths: String,
    native_selection: native_persistence::NativeSelection,
    native_selection_visibility: BTreeMap<i32, bool>,
    save_directory: Option<PathBuf>,
    autosave_requested: Option<i32>,
    random_state: u64,
    effects: GraphicsEffects,
    timers: BTreeMap<i32, Instant>,
    end_reason: Option<String>,
    native_globals: native_globals::NativeGlobals,
    native_template: Option<crate::native_save::NativeSave>,
    playback: playback::Playback,
    movie: Option<MovieRequest>,
    movie_volume: i32,
    keywait_icon: bool,
    submenu_enabled: bool,
    keywait_functions: i32,
    text_overlays: BTreeMap<i32, TextOverlay>,
}

fn int(arguments: &[Value], index: usize) -> Result<i32> {
    match arguments.get(index) {
        Some(Value::Integer(value)) => Ok(*value),
        _ => Err(format!("argument {index} must be an integer").into()),
    }
}
fn string(arguments: &[Value], index: usize) -> Result<&str> {
    match arguments.get(index) {
        Some(Value::String(value)) => Ok(&value.text),
        _ => Err(format!("argument {index} must be a string").into()),
    }
}
fn duration(value: i32) -> Duration {
    Duration::from_millis(value.max(0) as u64)
}
fn text_value(text: &str) -> Value {
    text_value_encoded(text, TextEncoding::Gbk)
}
fn text_value_encoded(text: &str, encoding: TextEncoding) -> Value {
    let bytes = match encoding {
        TextEncoding::Gbk => encoding_rs::GBK.encode(text).0.into_owned(),
        TextEncoding::ShiftJis => encoding_rs::SHIFT_JIS.encode(text).0.into_owned(),
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
    };
    Value::String(Text {
        text: text.to_string(),
        bytes,
        had_errors: false,
    })
}

impl Runtime {
    #[cfg(target_os = "android")]
    pub(crate) fn drain_audio_events(&mut self) -> Vec<crate::sound::AudioEvent> {
        self.sound.drain_events()
    }

    #[cfg(target_os = "android")]
    pub(crate) fn audio_completed(&mut self, slot: i32, generation: u64, error: Option<String>) {
        self.sound.completed(slot, generation);
        if let Some(error) = error {
            self.sound.warning = Some(error);
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn stop_audio(&mut self) {
        self.sound.stop_all();
    }

    pub fn new(
        directory: &Path,
        entry: &str,
        encoding: TextEncoding,
        fast: bool,
        muted: bool,
        pages: usize,
    ) -> Result<Self> {
        let mut runtime = Self::new_unstarted(directory, entry, encoding, fast, muted, pages)?;
        runtime.drive()?;
        Ok(runtime)
    }

    pub(crate) fn new_unstarted(
        directory: &Path,
        entry: &str,
        encoding: TextEncoding,
        fast: bool,
        muted: bool,
        pages: usize,
    ) -> Result<Self> {
        let mut resources = Resources::open(directory, encoding)?;
        let mut vm = Vm::new_owned(resources.script(entry)?);
        vm.initialize_default_banks();
        // Entering story directly still needs the original protagonist defaults.
        let lovedere = resources.contains(LOVEDERE_SCRIPT);
        let names = if lovedere {
            [(19, "主人"), (20, "公"), (21, "主人公")]
        } else {
            [(20, "爱泽"), (21, "晴树"), (22, "爱泽晴树")]
        };
        for (id, name) in names {
            vm.set_variable(
                Slot::StringVariable {
                    bank: "String".into(),
                    id,
                },
                text_value_encoded(name, encoding),
            )?;
            vm.set_variable(
                Slot::StringVariable {
                    bank: "GlobalString".into(),
                    id,
                },
                text_value_encoded(name, encoding),
            )?;
        }
        let mut sound = Sound::new(muted);
        if lovedere {
            lovedere::configure_sound(&mut sound)?;
        }
        if !resources.contains(PLAY_SCRIPT)
            && DOUSEI_ROUTES.iter().all(|route| resources.contains(route))
        {
            // Dousei's OptionVoice assigns three supporting-character slots.
            for (group, slot) in [(15, 26), (16, 27), (17, 25)] {
                sound.group_set(group, slot, slot)?;
            }
        }
        let mut runtime = Self {
            scene: Scene::default(),
            resources,
            sound,
            stack: vec![Activation {
                name: entry.into(),
                vm,
            }],
            waiting: Waiting::Ready,
            scrolls: Vec::new(),
            fade: None,
            draw_before: None,
            fast,
            page_limit: pages,
            pages: 0,
            instructions: 0,
            commands: BTreeMap::new(),
            approximations: BTreeSet::new(),
            directory: directory.into(),
            entry: entry.into(),
            encoding,
            muted,
            paused_at: None,
            layer_sources: BTreeMap::new(),
            layer_masks: BTreeMap::new(),
            menu_areas: BTreeMap::new(),
            chapter: String::new(),
            window_title: "Yuka RS".into(),
            page_voice_paths: String::new(),
            native_selection: native_persistence::NativeSelection::default(),
            native_selection_visibility: BTreeMap::new(),
            save_directory: None,
            autosave_requested: None,
            random_state: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64
                | 1,
            effects: GraphicsEffects::default(),
            timers: BTreeMap::new(),
            end_reason: None,
            native_globals: native_globals::NativeGlobals::default(),
            native_template: None,
            playback: playback::Playback::default(),
            movie: None,
            movie_volume: 1000,
            keywait_icon: true,
            submenu_enabled: true,
            keywait_functions: text_overlay::DEFAULT_KEYWAIT_FUNCTIONS,
            text_overlays: BTreeMap::new(),
        };
        runtime.initialize_options()?;
        runtime.initialize_player_name()?;
        if lovedere {
            runtime.initialize_lovedere_metadata()?;
        }
        Ok(runtime)
    }

    pub fn report(&self) -> DemoReport {
        DemoReport {
            pages: self.pages,
            instructions: self.instructions,
            images_decoded: self.resources.loaded_images,
            scripts_loaded: self.resources.loaded_scripts,
            sounds_decoded: self.sound.decoded_sounds,
            audio_enabled: self.sound.enabled(),
            audio_warning: self.sound.warning.clone(),
            script: self.stack.last().map_or(String::new(), |a| a.name.clone()),
            pc: self.stack.last().map_or(0, |a| a.vm.pc),
            finished: self.scene.finished,
            end_reason: self.end_reason.clone(),
            host_commands: self.commands.clone(),
            approximations: self.approximations.clone(),
            choices: self.scene.choices.clone(),
        }
    }

    fn status(&mut self) {
        self.scene.status = if self.scene.finished {
            format!("Demo 已结束 · 共 {} 页", self.pages)
        } else if self.page_limit == 0 {
            format!("第 {} 页", self.pages)
        } else {
            format!("第 {} / {} 页", self.pages, self.page_limit)
        };
        if self.sound.warning.is_some() {
            self.scene.status.push_str(" · 静音（音频设备不可用）");
        }
    }

    pub fn advance(&mut self) -> Result<()> {
        if self.paused_at.is_some() {
            return Ok(());
        }
        if self.scene.finished {
            self.set_playback_mode("manual")?;
            return Ok(());
        }
        if matches!(self.waiting, Waiting::Voice) {
            self.stop_current_voice();
            self.waiting = Waiting::Ready;
            return self.drive();
        }
        if matches!(self.waiting, Waiting::Key) {
            if self.page_limit != 0 && self.pages >= self.page_limit {
                self.scene.finished = true;
                self.end_reason = Some("page_limit".into());
                self.sound.stop_all();
                self.status();
                return Ok(());
            }
            self.waiting = Waiting::Ready;
            self.drive()?;
        }
        Ok(())
    }

    pub fn tick(&mut self) -> Result<bool> {
        // Menu/title audio can run independently while the script VM is paused.
        self.sound.tick();
        if self.paused_at.is_some() {
            return Ok(false);
        }
        if self.scene.finished {
            return Ok(false);
        }
        let now = Instant::now();
        let mut changed = self.effects.tick(&mut self.scene);
        for scroll in &self.scrolls {
            if let Some(layer) = self.scene.layers.get_mut(&scroll.slot) {
                (layer.x, layer.y) = scroll.position_at(now);
                changed = true;
            }
        }
        self.scrolls
            .retain(|scroll| now.duration_since(scroll.start) < scroll.duration);
        if let Some(fade) = &self.fade {
            let t = (now.duration_since(fade.start).as_secs_f32()
                / fade.duration.as_secs_f32().max(0.001))
            .min(1.0);
            self.scene.transition_progress = t;
            changed = true;
            if t >= 1.0 {
                self.fade = None;
                self.scene.transition_from = None;
            }
        }
        let ready = match self.waiting {
            Waiting::Timer(deadline) => now >= deadline,
            Waiting::Sound(slot) => !self.sound.is_playing(slot),
            Waiting::Voice => !self.voice_playing(),
            _ => false,
        };
        if ready {
            self.waiting = Waiting::Ready;
            self.drive()?;
            changed = true;
        }
        if self.autosave_requested.is_some() && self.can_save() {
            // A choice may become stable only after its entry animation/fade.
            // Publish the previous-choice slot before the user selects a branch.
            self.drive()?;
            changed = true;
        }
        changed |= self.tick_playback()?;
        Ok(changed)
    }

    fn finish_script(&mut self, value: Option<Value>) -> Result<()> {
        let completed = self.stack.pop().ok_or("empty script stack")?;
        if let Some(caller) = self.stack.last_mut() {
            caller
                .vm
                .replace_shared_memory(completed.vm.shared_memory())?;
            caller.vm.resume_script_call(value)?;
        } else {
            self.scene.finished = true;
            self.end_reason = Some("script_return".into());
            self.sound.stop_all();
        }
        Ok(())
    }

    fn drive(&mut self) -> Result<()> {
        for _ in 0..20000 {
            if self.scene.finished || !matches!(self.waiting, Waiting::Ready) {
                if self.scene.finished || matches!(self.waiting, Waiting::Choice) {
                    self.set_playback_mode("manual")?;
                }
                self.status();
                if let Some(slot) = self.autosave_requested
                    && self.can_save()
                    && let Some(directory) = &self.save_directory
                {
                    #[cfg(target_os = "android")]
                    let result = self.save_native_with_comment(
                        &directory.join(format!("savedata.{slot:03}")),
                        if slot == 0 {
                            "[PREVIOUS CHOICE]"
                        } else {
                            "[AUTO SAVE]"
                        },
                    );
                    #[cfg(not(target_os = "android"))]
                    let result = self.save(&directory.join(if slot == 0 {
                        "previous-choice.json"
                    } else {
                        "auto.json"
                    }));
                    self.autosave_requested = None;
                    if let Err(error) = result {
                        self.scene.status = format!("自动存档失败 · {error}");
                    }
                }
                return Ok(());
            }
            let current = self.stack.last_mut().ok_or("empty script stack")?;
            if let Some(name) = self.resources.script_name(current.vm.current_script()) {
                current.name = name.to_owned();
            }
            let was_read = self.native_globals.contains(&current.name, current.vm.pc);
            self.native_globals.mark(
                &current.name,
                current.vm.current_script().code.len(),
                current.vm.pc,
            );
            let event = current
                .vm
                .step()
                .map_err(|e| format!("{} @{}: {e}", current.name, current.vm.pc))?;
            self.instructions += 1;
            match event {
                Event::Halted => self.finish_script(None)?,
                Event::Returned {
                    destination: None,
                    value,
                    ..
                } => self.finish_script(value)?,
                Event::HostCall {
                    function,
                    arguments,
                    word_offset,
                    ..
                } => {
                    *self.commands.entry(function.clone()).or_default() += 1;
                    if function == "Select" {
                        self.set_playback_mode("manual")?;
                        self.autosave_requested = Some(0);
                        self.scene.choices = self
                            .stack
                            .last()
                            .unwrap()
                            .vm
                            .selection_options()?
                            .into_iter()
                            .map(|option| option.label)
                            .collect();
                        // The player draws its own selectable rows. Suppress the game's
                        // empty button artwork so only the active hit targets are visible.
                        for (&slot, source) in &self.layer_sources {
                            if source
                                .replace('\\', "/")
                                .to_ascii_lowercase()
                                .starts_with("ykg/system/select/")
                                && let Some(layer) = self.scene.layers.get_mut(&slot)
                            {
                                self.native_selection_visibility.insert(slot, layer.visible);
                                layer.visible = false;
                            }
                        }
                        self.waiting = Waiting::Choice;
                        continue;
                    }
                    if matches!(function.as_str(), "ScriptCall" | "ScriptJump") {
                        let name = string(&arguments, 0)?.to_owned();
                        if arguments.len() != 1 {
                            return Err(
                                "file script calls with arguments are not implemented in this demo"
                                    .into(),
                            );
                        }
                        if function == "ScriptJump"
                            && name
                                .replace('\\', "/")
                                .eq_ignore_ascii_case("yks/title/title_main.yks")
                        {
                            self.scene.finished = true;
                            self.end_reason = Some("return_to_title".into());
                            self.sound.stop_all();
                            continue;
                        }
                        if function == "ScriptJump"
                            && name
                                .replace('\\', "/")
                                .eq_ignore_ascii_case("yks/extra/cg_main.yks")
                        {
                            self.scene.finished = true;
                            self.end_reason = Some("return_to_extras".into());
                            self.sound.stop_all();
                            continue;
                        }
                        let script = self.resources.script(&name)?;
                        if function == "ScriptJump" {
                            let current = self.stack.last_mut().unwrap();
                            current.vm.resume_script_jump(script)?;
                            current.name = name;
                            continue;
                        }
                        if self.stack.len() >= 64 {
                            return Err("script call depth exceeds 64".into());
                        }
                        let memory = self.stack.last().unwrap().vm.shared_memory();
                        let mut vm = Vm::new_owned(script);
                        vm.initialize_default_banks();
                        vm.replace_shared_memory(memory)?;
                        self.stack.push(Activation { name, vm });
                    } else {
                        if function == "KeyWait" {
                            self.playback.current_read = was_read;
                        }
                        let result = self.host(&function, &arguments).map_err(|e| {
                            format!(
                                "{} @{word_offset} {function}: {e}",
                                self.stack.last().unwrap().name
                            )
                        })?;
                        self.stack.last_mut().unwrap().vm.resume_host(result)?;
                        if function == "TimerGet" {
                            // Credit scripts poll the native millisecond clock in a
                            // tight loop. Yield to the media/UI host between polls.
                            self.waiting =
                                Waiting::Timer(Instant::now() + Duration::from_millis(1));
                        }
                    }
                }
                _ => {}
            }
        }
        Err("script exceeded 20000 instructions without an input/timing boundary".into())
    }

    fn wait(&mut self, milliseconds: i32) {
        if !self.fast_execution() && milliseconds > 0 {
            self.waiting = Waiting::Timer(Instant::now() + duration(milliseconds));
        }
    }

    fn transition(&mut self, milliseconds: i32) {
        let milliseconds = match self.global_flag(10) {
            0 => milliseconds.min(100),
            2 => 0,
            _ => milliseconds,
        };
        if !self.fast_execution() && milliseconds > 0 {
            self.scene.transition_from = self.draw_before.take();
            self.scene.transition_progress = 0.0;
            self.fade = Some(Fade {
                start: Instant::now(),
                duration: duration(milliseconds),
            });
            self.wait(milliseconds);
        } else {
            self.draw_before = None;
            self.scene.transition_from = None;
            self.scene.transition_progress = 1.0;
        }
    }

    fn host(&mut self, function: &str, args: &[Value]) -> Result<Option<Value>> {
        if self.popup_text_command(function, args)? {
            return Ok(None);
        }
        let fast = self.fast_execution();
        let graphics_fast = fast || self.global_flag(10) == 2;
        if self.effects.handle(
            function,
            args,
            &mut self.scene,
            &mut self.resources,
            &mut self.layer_sources,
            graphics_fast,
        )? {
            if function == "GraphicFilter" {
                self.layer_masks.remove(&int(args, 0)?);
            }
            return Ok(None);
        }
        match function {
            "KeyWaitFunctionGet" if self.is_lovedere() => {
                if !args.is_empty() {
                    self.keywait_functions = int(args, 0)?;
                }
                return Ok(Some(Value::Integer(self.keywait_functions)));
            }
            "KeyWaitFunctionSet" if self.is_lovedere() => self.keywait_functions = int(args, 0)?,
            "AreaSetWindowErase"
            | "AreaSetAlreadySkip"
            | "AreaSetSkip"
            | "AreaSetAutoMode"
            | "AreaSetHistoryMode"
            | "AreaSetMouseLeftScript"
            | "AreaSetIndicate"
                if self.is_lovedere() =>
            {
                // These are original UI registrations, not story control flow.
                // Platform hosts execute the corresponding original menu actions.
                let id = int(args, 0)?;
                self.menu_areas
                    .insert(format!("{function}:{id}"), args.to_vec());
            }
            "Index" => self.chapter = string(args, 0)?.to_owned(),
            "WindowNameSet" => {
                self.window_title = string(args, 0)?.to_owned();
            }
            "SaveDataSave" => {
                let slot = int(args, 0)?;
                if !(0..=999).contains(&slot) {
                    return Err("invalid native autosave slot".into());
                }
                self.autosave_requested = Some(slot);
            }
            "TextSpeedSet" => self.set_global_flag(4, int(args, 0)?.clamp(0, 66))?,
            "AutoSpeedSet" => self.set_global_flag(
                5,
                int(args, 0)?.clamp(0, if self.is_lovedere() { 7200 } else { 6600 }),
            )?,
            "SoundGroupSet" => self
                .sound
                .group_set(int(args, 0)?, int(args, 1)?, int(args, 2)?)?,
            "SoundGroupVolumeSet" => self.sound.group_volume(int(args, 0)?, int(args, 1)?),
            "SoundGroupVolumeGet" => {
                return Ok(Some(Value::Integer(
                    self.sound.group_volume_get(int(args, 0)?)?,
                )));
            }
            "SoundAutoVolumeSet" => {
                let enabled = int(args, 0)? != 0;
                self.set_global_flag(19, i32::from(enabled))?;
                self.sound.set_auto_duck(enabled);
            }
            "SoundGroupAutomodeSkipSet" | "AutoModeCharactorWaitSet" => {}
            "DefaultKeyinSoundStopSet" => self.set_global_flag(16, int(args, 0)?.clamp(0, 1))?,
            "SystemDataWrite" | "AlreadyDataWrite" => {
                self.flush_native_globals()?;
                return Ok(Some(Value::Integer(1)));
            }
            "RGB" => {
                let color = if args.len() == 1 {
                    let rgb = int(args, 0)? as u32;
                    ((rgb & 255) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 255)
                } else {
                    (int(args, 0)? as u32 & 255)
                        | ((int(args, 1)? as u32 & 255) << 8)
                        | ((int(args, 2)? as u32 & 255) << 16)
                };
                return Ok(Some(Value::Integer(color as i32)));
            }
            "Random" => {
                let limit = int(args, 0)?;
                if limit < 0 {
                    return Err("Random requires a nonnegative bound".into());
                }
                self.random_state ^= self.random_state << 13;
                self.random_state ^= self.random_state >> 7;
                self.random_state ^= self.random_state << 17;
                return Ok(Some(Value::Integer(
                    (self.random_state % (limit as u64 + 1)) as i32,
                )));
            }
            "DrawStart" => {
                self.draw_before = None;
            }
            "SoundStopALL" => self.sound.stop_all(),
            "HistoryReset" => self.reset_history(),
            "ScriptSkipReset" => self.reset_script_playback()?,
            "ScriptSkipMode" => self.script_skip_mode(int(args, 0)?)?,
            "SkipModeSet" => self.set_playback_mode("skip_all")?,
            "AlreadySkipModeSet" => self.set_playback_mode("skip_read")?,
            "AutoModeSet" => self.set_playback_mode("auto")?,
            "SakuraEffect" if args.is_empty() => {}
            "TimerStart" => {
                self.timers.insert(int(args, 0)?, Instant::now());
            }
            "TimerGet" => {
                // LoveDere 0x431960: an invalid/unstarted timer returns zero;
                // valid IDs 0..15 return the wrapping millisecond tick delta.
                let id = int(args, 0)?;
                let elapsed = if (0..16).contains(&id) {
                    self.timers.get(&id).map_or(0, |start| {
                        self.paused_at
                            .unwrap_or_else(Instant::now)
                            .saturating_duration_since(*start)
                            .as_millis() as u32
                    })
                } else {
                    0
                };
                return Ok(Some(Value::Integer(elapsed as i32)));
            }
            "TimerWait" => {
                let id = int(args, 0)?;
                let start = self
                    .timers
                    .get(&id)
                    .ok_or("TimerWait references an unstarted timer")?;
                let deadline = *start + duration(int(args, 1)?);
                if !fast && deadline > Instant::now() {
                    self.waiting = Waiting::Timer(deadline);
                }
            }
            "SelectMode" | "SelectPosition" => {
                self.native_selection.handle(function, args)?;
                self.approximations
                    .insert("Choice layout and text borders use the runtime menu".into());
            }
            "TextBorderColor" => {
                self.approximations
                    .insert("Choice layout and text borders use the runtime menu".into());
            }
            "MovieVolumeSet" => {
                self.movie_volume = int(args, 0)?.clamp(0, 1000);
            }
            "MoviePlay" => {
                let resource = string(args, 0)?;
                #[cfg(target_os = "android")]
                self.request_movie(resource)?;
                #[cfg(not(target_os = "android"))]
                {
                    let _ = resource;
                    self.approximations
                        .insert("Movie playback is skipped".into());
                }
            }
            "KeyWaitIcon" => self.keywait_icon = int(args, 0)? != 0,
            "SubMenuEnableMode" => self.submenu_enabled = int(args, 0)? != 0,
            "LF" => self.scene.dialogue.push('\n'),
            "SkipModeCheck" | "AlreadySkipModeCheck" | "AutoModeCheck" => {
                let expected = match function {
                    "SkipModeCheck" => PlaybackMode::SkipAll,
                    "AlreadySkipModeCheck" => PlaybackMode::SkipRead,
                    _ => PlaybackMode::Auto,
                };
                return Ok(Some(Value::Integer(i32::from(
                    self.playback_mode() == expected,
                ))));
            }
            "DrawStop" => self.draw_before = Some(self.scene.layers.clone()),
            "GraphicLoad" | "GraphicLoadHide" => {
                let slot = int(args, 0)?;
                let (name, coordinates) = match args.len() {
                    2 => (string(args, 1)?, None),
                    4 => (string(args, 1)?, Some((int(args, 2)?, int(args, 3)?))),
                    3 | 5 => {
                        let mask = string(args, 2)?;
                        if !mask.to_ascii_lowercase().ends_with(".ykg") {
                            return Err("external PNG/BMP alpha import is not implemented".into());
                        }
                        // This executable's YKG mask branch calls the ordinary YKG loader,
                        // replacing the color image. See docs/playback-semantics.md.
                        let coordinates = if args.len() == 5 {
                            Some((int(args, 3)?, int(args, 4)?))
                        } else {
                            None
                        };
                        (
                            if self.is_lovedere() {
                                string(args, 1)?
                            } else {
                                mask
                            },
                            coordinates,
                        )
                    }
                    _ => return Err("unsupported GraphicLoad argument count".into()),
                };
                let image = if self.is_lovedere() && matches!(args.len(), 3 | 5) {
                    let mask = string(args, 2)?;
                    self.layer_masks.insert(slot, mask.into());
                    lovedere::external_mask_image(&mut self.resources, name, mask)?
                } else {
                    self.layer_masks.remove(&slot);
                    self.resources.image(name)?
                };
                self.effects.clear_slot(slot, &mut self.scene);
                self.layer_sources.insert(slot, name.into());
                self.scrolls.retain(|scroll| scroll.slot != slot);
                let (old_x, old_y, opacity) = self
                    .scene
                    .layers
                    .get(&slot)
                    .map_or((0, 0, 255), |layer| (layer.x, layer.y, layer.opacity));
                self.scene.layers.insert(
                    slot,
                    Layer {
                        image,
                        x: coordinates.map_or(old_x, |xy| xy.0),
                        y: coordinates.map_or(old_y, |xy| xy.1),
                        opacity,
                        visible: function == "GraphicLoad",
                        additive_color: [0; 3],
                        source_rect: None,
                        sepia_filter: false,
                        invert_filter: false,
                        grayscale_filter: false,
                        children: BTreeMap::new(),
                    },
                );
            }
            "GraphicDelete" => {
                self.text_overlays.remove(&int(args, 0)?);
                let slot = int(args, 0)?;
                self.effects.clear_slot(slot, &mut self.scene);
                self.scene.layers.remove(&slot);
                self.layer_sources.remove(&slot);
                self.layer_masks.remove(&slot);
                self.scrolls.retain(|scroll| scroll.slot != slot);
            }
            "GraphicMove" => {
                let slot = int(args, 0)?;
                let (x, y) = (int(args, 1)?, int(args, 2)?);
                self.scrolls.retain(|scroll| scroll.slot != slot);
                match slot {
                    11 | 14 if self.is_lovedere() => {
                        if slot == 11 {
                            self.scene.dialogue_offset = (x - 66, y - 424);
                        } else {
                            self.scene.speaker_offset = (x, y - 442);
                        }
                        // Msg_Effect moves the original window/name drawables.
                        // Keep their actual coordinates for native and JSON saves,
                        // as well as the platform host's text offsets.
                        if let Some(layer) = self.scene.layers.get_mut(&slot) {
                            layer.x = x;
                            layer.y = y;
                        }
                    }
                    11 => self.scene.dialogue_offset = (x - 3, y - 473),
                    12 => self.scene.speaker_offset = (x, y - 437),
                    _ => {
                        let Some(layer) = self.scene.layers.get_mut(&slot) else {
                            return Ok(None);
                        };
                        layer.x = x;
                        layer.y = y;
                    }
                }
            }
            "GraphicShow" | "GraphicHide" => {
                let visible = function == "GraphicShow";
                for index in 0..args.len() {
                    let slot = int(args, index)?;
                    if (11..=14).contains(&slot) {
                        self.scene.dialogue_visible = visible;
                    }
                    if let Some(layer) = self.scene.layers.get_mut(&slot) {
                        layer.visible = visible;
                    }
                }
            }
            "Transition" => {
                self.approximations
                    .insert("Transition modes use crossfade".into());
                self.transition(int(args, 1)?);
            }
            "UserTransition" => {
                self.approximations
                    .insert("UserTransition masks use crossfade".into());
                self.transition(int(args, 2)?);
            }
            "Wait" => self.wait(int(args, 0)?),
            "GraphicScroll" => {
                let slot = int(args, 0)?;
                let Some(layer) = self.scene.layers.get_mut(&slot) else {
                    return Ok(None);
                };
                let scroll =
                    Scroll::from_arguments(slot, (layer.x, layer.y), args, Instant::now())?;
                self.scrolls.retain(|scroll| scroll.slot != slot);
                if fast || scroll.duration.is_zero() {
                    layer.x = scroll.to.0;
                    layer.y = scroll.to.1;
                } else {
                    self.scrolls.push(scroll);
                }
            }
            "GraphicScrollWait" => {
                let slot = int(args, 0)?;
                if let Some(scroll) = self.scrolls.iter().find(|s| s.slot == slot) {
                    self.waiting = Waiting::Timer(scroll.start + scroll.duration);
                }
            }
            "SpriteMotionWait" => {
                if !fast
                    && let Some(deadline) =
                        self.effects.sprite_deadline(int(args, 0)?, int(args, 1)?)
                    && deadline > Instant::now()
                {
                    self.waiting = Waiting::Timer(deadline);
                }
            }
            "GraphicTransmittanceScrollWait" => {
                if let Some(deadline) = self.effects.deadline(int(args, 0)?) {
                    self.waiting = Waiting::Timer(deadline);
                }
            }
            "StrOut" | "StrOutNW" => self.scene.dialogue.push_str(string(args, 0)?),
            "StrOutNWC" => match int(args, 0)? {
                14 => self.scene.speaker = string(args, 1)?.to_owned(),
                13 => self.scene.dialogue.push_str(string(args, 1)?),
                layer => return Err(format!("StrOutNWC layer {layer} unsupported").into()),
            },
            "NameOut" => self.scene.speaker = string(args, 0)?.to_owned(),
            "KeyWait" => {
                self.pages += 1;
                self.waiting = Waiting::Key;
                if !self.popup_active() {
                    self.record_dialogue();
                }
            }
            "KeyVoiceWait" => {
                self.sound.mark_voice_boundary();
                if !fast && self.voice_playing() {
                    self.waiting = Waiting::Voice;
                }
            }
            "PF" => {
                if args.is_empty() {
                    for overlay in self.text_overlays.values_mut() {
                        overlay.text.clear();
                    }
                } else {
                    for index in 0..args.len() {
                        if let Some(overlay) = self.text_overlays.get_mut(&int(args, index)?) {
                            overlay.text.clear();
                        }
                    }
                }
                self.page_voice_paths.clear();
                if args.is_empty() {
                    self.scene.dialogue.clear();
                    self.scene.speaker.clear();
                }
                for index in 0..args.len() {
                    match int(args, index)? {
                        13 => self.scene.dialogue.clear(),
                        14 => self.scene.speaker.clear(),
                        _ => {}
                    }
                }
            }
            "SoundLoad" | "SoundLoadStream" => {
                let bytes = self.resources.read(string(args, 1)?)?;
                self.sound.load(int(args, 0)?, string(args, 1)?, bytes)?;
                self.sound
                    .set_streamed(int(args, 0)?, function == "SoundLoadStream");
            }
            "SoundPlay" | "SoundPlayLoop" => {
                let slot = int(args, 0)?;
                if args.len() >= 2 {
                    self.sound.load(
                        slot,
                        string(args, 1)?,
                        self.resources.read(string(args, 1)?)?,
                    )?;
                }
                if function == "SoundPlay" && args.len() >= 2 {
                    self.sound.play_new(slot)?;
                } else {
                    self.sound.play(slot, function == "SoundPlayLoop")?;
                }
                if self.sound.is_voice_slot(slot)
                    && let Some((_, state)) = self
                        .sound
                        .snapshot()
                        .into_iter()
                        .find(|(id, _)| *id == slot)
                {
                    if !self.page_voice_paths.is_empty() {
                        self.page_voice_paths.push('\t');
                    }
                    self.page_voice_paths.push_str(&state.path);
                }
            }
            "SoundStop" => self.sound.stop(int(args, 0)?),
            "SoundDelete" => self.sound.delete(int(args, 0)?),
            "SoundDeleteToFade" => {
                let milliseconds = if args.len() > 1 { int(args, 1)? } else { 1000 };
                self.sound
                    .fade_delete(int(args, 0)?, if fast { 0 } else { milliseconds });
            }
            "SoundVolume" => self.sound.volume(int(args, 0)?, int(args, 1)?),
            "SoundVolumeToFade" => {
                let milliseconds = if args.len() >= 3 { int(args, 2)? } else { 1000 };
                self.sound.fade_volume(
                    int(args, 0)?,
                    int(args, 1)?,
                    if fast { 0 } else { milliseconds },
                );
            }
            "SoundPlayWait" => {
                if !fast && self.sound.is_playing(int(args, 0)?) {
                    self.waiting = Waiting::Sound(int(args, 0)?);
                }
            }
            "FontSet" => {
                self.approximations
                    .insert("FontSet uses the demo's common Chinese font".into());
            }
            "Effect" => {
                let kind = int(args, 0)?;
                let interval = if args.len() > 1 { int(args, 1)? } else { -1 };
                let amplitude = if args.len() > 2 { int(args, 2)? } else { 5 };
                let options = self.global_flag(10);
                let duration = self.effects.screen_shake(
                    &mut self.scene,
                    kind,
                    interval,
                    amplitude,
                    fast || options == 2,
                    options == 0,
                )?;
                if !duration.is_zero() {
                    self.waiting = Waiting::Timer(Instant::now() + duration);
                }
                if options == 0 {
                    self.approximations
                        .insert("Simplified Effect uses accelerated native shake steps".into());
                }
            }
            _ => return Err(format!("unimplemented host command {function}").into()),
        }
        Ok(None)
    }
}
