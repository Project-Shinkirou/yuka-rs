// SPDX-License-Identifier: GPL-3.0-only
// Included in desktop.rs to retain upstream private PlayUi, Renderer and hit testing.
use crate::runtime::{DEFAULT_SCRIPT, DOUSEI_ROUTES, LOVEDERE_SCRIPT, Runtime};

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Normal,
    Routes,
    Variants(usize),
    Settings,
    Music,
    Gallery,
}
const HEROES: [&str; 5] = ["kaho", "tugumi", "tinatu", "satuki", "nanako"];
pub(crate) struct Frontend {
    ui: PlayUi,
    panel: Panel,
    fd: bool,
    ld: bool,
    art: Scene,
    track: usize,
    tracks: usize,
    gallery: Gallery,
    settings_page: usize,
    pub(crate) name_input: bool,
    pub(crate) replaced: bool,
}
fn sprite(
    rt: &mut Runtime,
    scene: &mut Scene,
    name: &str,
    sequence: i32,
    x: i32,
    y: i32,
) -> Result<()> {
    let image = rt.ui_image(&format!(r"ykg\title\{name}.ykg"), sequence)?;
    place(scene, image, x, y);
    Ok(())
}
fn place(scene: &mut Scene, image: Arc<RgbaImage>, x: i32, y: i32) {
    scene.layers.insert(
        scene.layers.len() as i32,
        Layer {
            image,
            x,
            y,
            opacity: 255,
            visible: true,
            additive_color: [0; 3],
            source_rect: None,
            sepia_filter: false,
            grayscale_filter: false,
            invert_filter: false,
            children: BTreeMap::new(),
        },
    );
}
fn hit_strip(
    x: f32,
    y: f32,
    origin: (i32, i32),
    step: (i32, i32),
    size: (i32, i32),
    count: usize,
) -> Option<usize> {
    (0..count).find(|&i| {
        let a = (origin.0 + step.0 * i as i32) as f32;
        let b = (origin.1 + step.1 * i as i32) as f32;
        (a..a + size.0 as f32).contains(&x) && (b..b + size.1 as f32).contains(&y)
    })
}
impl Frontend {
    pub(crate) fn new(rt: &mut Runtime, entry: &str) -> Result<Self> {
        let mut menu = Self {
            ui: PlayUi {
                screen: Screen::Title,
                parent: Screen::Title,
                selected: 0,
                choice_selected: 0,
                hide_dialogue: false,
                notice: None,
                failure: None,
            },
            panel: Panel::Normal,
            fd: DOUSEI_ROUTES.contains(&entry),
            ld: entry == LOVEDERE_SCRIPT,
            art: Scene::default(),
            track: 1,
            tracks: 0,
            gallery: Gallery::default(),
            settings_page: 0,
            name_input: false,
            replaced: false,
        };
        if entry == DEFAULT_SCRIPT {
            rt.restart()?;
            menu.ui.enter(Screen::Playing);
        } else {
            menu.title(rt)?;
        }
        Ok(menu)
    }
    fn original(&self) -> bool {
        (self.fd || self.ld) && self.ui.screen == Screen::Title
    }
    pub(crate) fn ld_name(&self, p: Option<(f32, f32)>, index: Option<usize>, delta: i32) -> bool {
        self.name_input
            && self.ld
            && self.original()
            && self.panel == Panel::Normal
            && delta == 0
            && p.map_or_else(
                || index.unwrap_or(self.ui.selected) == 0,
                |(x, y)| hit_strip(x, y, (288, 280), (0, 54), (224, 48), 1).is_some(),
            )
    }
    // LovedereSettingsMenu page order. Fullscreen (-1) belongs to the host.
    fn ld_options(&self) -> &'static [i32] {
        const PAGES: [&[i32]; 8] = [
            &[10, 11, 15],
            &[4, 3, 13, 5, 12],
            &[2, 14],
            &[20, 21],
            &[32, 30, 31],
            &[22, 24, 25, 23],
            &[26, 27],
            &[28, 29],
        ];
        PAGES[self.settings_page]
    }
    pub(crate) fn name_hit(&self, p: Option<(f32, f32)>) -> bool {
        self.name_input
            && matches!(self.panel, Panel::Variants(_))
            && p.is_some_and(|(x, y)| hit_strip(x, y, (567, 51), (0, 0), (176, 32), 1).is_some())
    }
    pub(crate) fn playing(&self) -> bool {
        self.ui.screen == Screen::Playing
    }
    pub(crate) fn pause_host(&self, rt: &mut Runtime, paused: bool) {
        rt.set_paused(paused || !self.playing());
        if !paused && self.ui.screen == Screen::Title {
            rt.resume_menu_audio();
        }
    }
    pub(crate) fn title(&mut self, rt: &mut Runtime) -> Result<()> {
        rt.set_playback_mode("manual")?;
        rt.flush_native_globals()?;
        rt.stop_audio();
        rt.set_paused(true);
        self.ui.enter(Screen::Title);
        self.panel = Panel::Normal;
        if self.original() {
            rt.play_title_audio(true)?;
        }
        self.art = if self.original() {
            Scene::default()
        } else {
            rt.title_scene()?
        };
        Ok(())
    }
    fn paint(&mut self, rt: &mut Runtime) -> Result<()> {
        // FdOriginalFrontend.drawTitle/drawRoutes/drawVariants and LovedereFrontend.drawTitle.
        let mut scene = Scene::default();
        let selected = self.ui.selected;
        match self.panel {
            Panel::Routes => {
                sprite(rt, &mut scene, r"select\select_base", -1, 0, 0)?;
                for i in 0..5 {
                    sprite(
                        rt,
                        &mut scene,
                        r"select\select_btn01",
                        i + if i as usize == selected { 5 } else { 0 },
                        24 + 152 * i,
                        94,
                    )?;
                }
            }
            Panel::Variants(route) => {
                sprite(rt, &mut scene, r"select\select_base02", -1, 0, 0)?;
                if self.name_input {
                    sprite(rt, &mut scene, r"select\name_go", 2, 567, 51)?;
                }
                for i in 0..3 {
                    sprite(
                        rt,
                        &mut scene,
                        &format!(r"select\type_{}", HEROES[route]),
                        i + if i as usize == selected { 3 } else { 0 },
                        32 + 248 * i,
                        128,
                    )?;
                }
            }
            _ => {
                let (button, x, top, step) = if self.ld {
                    sprite(rt, &mut scene, "ld_newtitle2", -1, 0, 0)?;
                    sprite(rt, &mut scene, "ld_newtitle", -1, 0, 0)?;
                    ("ld_newtitlebt", 288, 280, 54)
                } else {
                    sprite(rt, &mut scene, "base", -1, 0, 0)?;
                    sprite(rt, &mut scene, "logo_02", -1, 190, 46)?;
                    ("t_btn", 315, 272, 55)
                };
                for i in 0..5 {
                    if i == 3 && rt.global_flag(200) == 0 {
                        continue;
                    }
                    let active = i as usize == selected && self.panel == Panel::Normal;
                    sprite(
                        rt,
                        &mut scene,
                        button,
                        i + if active { 5 } else { 0 },
                        x,
                        top + step * i,
                    )?;
                    if active && self.fd {
                        sprite(rt, &mut scene, "t_btn_msg", i, 470, top + step * i)?;
                    }
                }
            }
        }
        self.art = scene;
        Ok(())
    }
    fn items(&self, rt: &Runtime, dir: &Path) -> Vec<MenuItem> {
        let labels = match self.panel {
            Panel::Settings if self.ld => {
                let mut rows: Vec<String> = self
                    .ld_options()
                    .iter()
                    .map(|&flag| {
                        let label = match flag {
                            4 => "Text delay",
                            5 => "Auto delay",
                            20 => "BGM",
                            21 => "SE",
                            32 => "Voices",
                            30 => "Voice group 1",
                            31 => "Voice group 2",
                            22..=29 => "Voice",
                            _ => "Option",
                        };
                        format!("{label} [{flag}]   {}", rt.global_flag(flag))
                    })
                    .collect();
                rows.push(format!("Next page ({}/8)", self.settings_page + 1));
                rows.push("Back".into());
                rows
            }
            Panel::Settings => vec![
                format!("文字速度   {} ms", rt.global_flag(4)),
                format!("自动等待   {} ms", rt.global_flag(5)),
                "返回".into(),
            ],
            Panel::Music => vec![
                format!("上一首    {}/{}", self.track, self.tracks),
                "播放".into(),
                "下一首".into(),
                "停止".into(),
                "返回".into(),
            ],
            _ => return self.ui.items(rt, dir),
        };
        labels
            .into_iter()
            .map(|label| MenuItem {
                label,
                enabled: true,
                action: MenuAction::Back,
            })
            .collect()
    }
    pub(crate) fn draw<'a>(
        &mut self,
        rt: &mut Runtime,
        renderer: &'a mut Renderer,
        dir: &Path,
    ) -> Result<&'a [u32]> {
        if self.playing() {
            return Ok(renderer.render_selected(&rt.scene, false, self.ui.choice_selected));
        }
        if self.panel == Panel::Gallery {
            self.art = self.gallery.draw(rt)?;
        } else if self.original() {
            self.paint(rt)?;
        }
        renderer.render(
            if self.ui.screen == Screen::Title
                || self.ui.parent == Screen::Title && self.ui.screen == Screen::LoadSlots
            {
                &self.art
            } else {
                &rt.scene
            },
            true,
        );
        if !self.original() || matches!(self.panel, Panel::Music | Panel::Settings) {
            let caption = match self.panel {
                Panel::Settings => "设置",
                Panel::Music => "音乐",
                _ => match self.ui.screen {
                    Screen::LoadSlots => "读取存档",
                    Screen::SaveSlots => "保存游戏",
                    Screen::Paused => "暂停",
                    _ => "Yuka RS",
                },
            };
            renderer.menu(caption, &self.items(rt, dir), self.ui.selected);
        }
        Ok(renderer.pixels())
    }
    pub(crate) fn back(&mut self, rt: &mut Runtime) -> Result<()> {
        match self.panel {
            Panel::Variants(_) => {
                self.panel = Panel::Routes;
                self.ui.selected = 0;
            }
            Panel::Gallery if self.gallery.picture.take().is_some() => {}
            Panel::Gallery | Panel::Routes | Panel::Music | Panel::Settings => self.title(rt)?,
            Panel::Normal => match self.ui.screen {
                Screen::Playing => {
                    rt.set_paused(true);
                    self.ui.enter(Screen::Paused);
                }
                Screen::Paused => {
                    rt.set_paused(false);
                    self.ui.enter(Screen::Playing);
                }
                Screen::Title => {}
                _ => {
                    self.ui.enter(self.ui.parent);
                    if self.ui.screen == Screen::Title {
                        rt.resume_menu_audio();
                    }
                }
            },
        }
        Ok(())
    }
    pub(crate) fn activate(
        &mut self,
        rt: &mut Runtime,
        dir: &Path,
        point: Option<(f32, f32)>,
        index: Option<usize>,
        delta: i32,
    ) -> Result<bool> {
        if self.panel == Panel::Gallery {
            if let Some((x, y)) = point {
                if self.gallery.click(rt, x, y)? {
                    self.title(rt)?;
                }
                if rt.in_recollection() {
                    self.replaced = true;
                    self.panel = Panel::Normal;
                    self.ui.enter(Screen::Playing);
                    rt.set_paused(false);
                }
            }
            return Ok(false);
        }
        let original = self.original() && !matches!(self.panel, Panel::Music | Panel::Settings);
        let items = self.items(rt, dir);
        let count = if original {
            if matches!(self.panel, Panel::Variants(_)) {
                3
            } else {
                5
            }
        } else {
            items.len()
        };
        if count == 0 {
            return Ok(false);
        }
        if delta != 0 {
            loop {
                self.ui.selected =
                    (self.ui.selected as i32 + delta).rem_euclid(count as i32) as usize;
                if !(original
                    && self.panel == Panel::Normal
                    && self.ui.selected == 3
                    && rt.global_flag(200) == 0)
                {
                    break;
                }
            }
            return Ok(false);
        }
        let i = if let Some((x, y)) = point {
            let hit = if !original {
                menu_hit(Some((x, y)), count)
            } else {
                match self.panel {
                    Panel::Routes => hit_strip(x, y, (24, 94), (152, 0), (144, 450), 5),
                    Panel::Variants(_) => hit_strip(x, y, (32, 128), (248, 0), (240, 420), 3),
                    _ if self.ld => hit_strip(x, y, (288, 280), (0, 54), (224, 48), 5),
                    _ => hit_strip(x, y, (315, 272), (0, 55), (155, 54), 5),
                }
            };
            let Some(hit) = hit else { return Ok(false) };
            hit
        } else {
            index.unwrap_or(self.ui.selected)
        };
        if i >= count {
            return Ok(false);
        }
        self.ui.selected = i;
        match self.panel {
            Panel::Routes => {
                self.panel = Panel::Variants(i);
                self.ui.selected = 0;
            }
            Panel::Variants(route) => {
                rt.restart_dousei(route, i)?;
                self.replaced = true;
                rt.set_paused(false);
                self.panel = Panel::Normal;
                self.ui.enter(Screen::Playing);
            }
            Panel::Settings if self.ld => {
                let options = self.ld_options();
                if i == options.len() {
                    self.settings_page = (self.settings_page + 1) % 8;
                    self.ui.selected = 0;
                } else if let Some(&flag) = options.get(i) {
                    let choices: &[i32] = match flag {
                        4 => &[54, 48, 42, 36, 30, 24, 18, 12, 6, 0],
                        5 => &[7200, 6400, 5600, 4800, 4000, 3200, 2400, 1600, 800, 0],
                        20..=32 => &[0, 200, 300, 400, 500, 600, 700, 800, 900, 1000],
                        10 | 14 | 15 => &[0, 1, 2],
                        _ => &[0, 1],
                    };
                    let next = choices
                        .iter()
                        .position(|v| *v == rt.global_flag(flag))
                        .map_or(0, |i| (i + 1) % choices.len());
                    rt.update_settings(BTreeMap::from([(flag, choices[next])]))?;
                } else {
                    self.back(rt)?;
                }
            }
            Panel::Settings => {
                if i == 2 {
                    self.back(rt)?;
                } else {
                    let (id, step, max) = if i == 0 {
                        (4, 1, 66)
                    } else {
                        (5, 100, if self.ld { 7200 } else { 6600 })
                    };
                    let value = rt.global_flag(id) + step;
                    rt.update_settings(BTreeMap::from([(
                        id,
                        if value > max { 0 } else { value },
                    )]))?;
                }
            }
            Panel::Music => match i {
                0 => {
                    self.track = if self.track == 1 {
                        self.tracks
                    } else {
                        self.track - 1
                    }
                }
                1 => rt.extras_music(self.track as i32)?,
                2 => self.track = self.track % self.tracks + 1,
                3 => rt.extras_music(0)?,
                _ => self.back(rt)?,
            },
            Panel::Gallery => {}
            Panel::Normal if original => match i {
                0 if self.fd => {
                    rt.play_route_audio()?;
                    self.panel = Panel::Routes;
                    self.ui.selected = 0;
                }
                0 => {
                    self.ui.execute(MenuAction::NewGame, rt, dir)?;
                    self.replaced = true;
                }
                1 => {
                    self.ui.execute(MenuAction::LoadMenu, rt, dir)?;
                }
                2 => {
                    self.panel = Panel::Settings;
                    self.ui.selected = 0;
                }
                3 if rt.global_flag(200) != 0 => {
                    let info = rt.extras_info()?;
                    if info.enabled && info.music_tracks > 0 {
                        self.tracks = info.music_tracks;
                        self.track = info.default_track.clamp(1, self.tracks);
                        if self.fd {
                            self.gallery = Gallery::default();
                            rt.extras_music(self.track as i32)?;
                            self.panel = Panel::Gallery;
                        } else {
                            if info.pages.len() == 5 && info.music_tracks == 20 {
                                self.gallery = Gallery {
                                    ld: true,
                                    track: self.track,
                                    playing: true,
                                    ..Default::default()
                                };
                                rt.extras_music(self.track as i32)?;
                                self.panel = Panel::Gallery;
                            } else {
                                self.panel = Panel::Music;
                            }
                        }
                        self.ui.selected = 0;
                    }
                }
                4 => return Ok(true),
                _ => {}
            },
            Panel::Normal => {
                let item = &items[i];
                if item.enabled {
                    if matches!(item.action, MenuAction::Title) {
                        self.title(rt)?;
                    } else if self.ui.execute(item.action, rt, dir)? {
                        return Ok(true);
                    } else if matches!(
                        item.action,
                        MenuAction::NewGame
                            | MenuAction::Continue
                            | MenuAction::LoadSlot(_)
                            | MenuAction::QuickLoad
                            | MenuAction::AutoLoad
                    ) {
                        self.replaced = true;
                    }
                }
            }
        }
        Ok(false)
    }
}

pub(crate) fn quick_name(directory: &Path) -> Option<&'static str> {
    ["savedata.999", "savedata.099"]
        .into_iter()
        .find(|filename| directory.join(filename).is_file())
}

// DouseiExtrasMenu uses catalogue IDs and progress gates from the original scripts.
#[derive(Default)]
struct Gallery {
    ld: bool,
    hair: usize,
    costume: usize,
    selected: bool,
    page: usize,
    style: usize,
    track: usize,
    playing: bool,
    picture: Option<(usize, usize, usize)>,
}
impl Gallery {
    fn draw(&self, rt: &mut Runtime) -> Result<Scene> {
        let mut scene = Scene::default();
        if let Some((id, frame, _)) = self.picture {
            let image = rt.extras_image(self.page, id, (self.style * 10000 + frame) as i32)?;
            place(
                &mut scene,
                Arc::new(image::imageops::resize(
                    &*image,
                    800,
                    600,
                    image::imageops::FilterType::Triangle,
                )),
                0,
                0,
            );
            return Ok(scene);
        }
        let info = rt.extras_info()?;
        let page = info.pages.get(self.page).ok_or("missing gallery page")?;
        fn image(
            rt: &mut Runtime,
            scene: &mut Scene,
            name: &str,
            index: i32,
            x: i32,
            y: i32,
        ) -> Result<()> {
            place(
                scene,
                rt.ui_image(&format!(r"ykg\extra\{name}.ykg"), index)?,
                x,
                y,
            );
            Ok(())
        }
        if self.ld {
            let c = self.page as i32;
            image(rt, &mut scene, &format!("cgmode_bace0{}", c + 1), -1, 0, 0)?;
            image(rt, &mut scene, "cgbgm_mdr", -1, 25, 451)?;
            for p in 0..5 {
                if p != c {
                    image(
                        rt,
                        &mut scene,
                        "cgmode_bt01",
                        c * 8 + (p - i32::from(p > c)) * 2 + 1,
                        11 + p * 121,
                        13,
                    )?;
                }
            }
            image(rt, &mut scene, "cgmode_bt02", c * 2, 657, 550)?;
            if c != 4 {
                for i in 0..3 {
                    image(
                        rt,
                        &mut scene,
                        "cgmode_bt03",
                        i * 2 + i32::from(self.hair == i as usize),
                        633,
                        16 + i * 24,
                    )?;
                }
                if c != 0 {
                    image(
                        rt,
                        &mut scene,
                        "cgmode_bt03",
                        8 + i32::from(self.costume == 0),
                        633,
                        88,
                    )?;
                    image(
                        rt,
                        &mut scene,
                        "cgmode_bt03",
                        6 + i32::from(self.costume == 1),
                        633,
                        112,
                    )?;
                }
            }
        } else {
            image(
                rt,
                &mut scene,
                &format!("cg_base0{}", self.page + 1),
                -1,
                0,
                0,
            )?;
            for i in 0..info.pages.len() as i32 {
                image(rt, &mut scene, "page_btn", i, 48 + 115 * i, 21)?;
            }
            image(rt, &mut scene, "to_title", self.page as i32, 0, 524)?;
            for i in 0..3 {
                image(
                    rt,
                    &mut scene,
                    "Type",
                    i + if self.style == i as usize { 3 } else { 0 },
                    421 + 104 * i,
                    299,
                )?;
            }
            for i in 0..15 {
                image(
                    rt,
                    &mut scene,
                    "NoData",
                    0,
                    65 + i % 6 * 114,
                    84 + i / 6 * 89,
                )?;
            }
            for i in 0..4 {
                image(rt, &mut scene, "NoData", 0, 293 + 114 * i, 351)?;
            }
        }
        for (entries, offset) in [(&page.images, 0), (&page.scenes, 19)] {
            for entry in entries {
                place(
                    &mut scene,
                    rt.extras_image(self.page, entry.id + offset, -1)?,
                    entry.x,
                    entry.y,
                );
            }
        }
        if self.ld {
            if self.selected {
                image(
                    rt,
                    &mut scene,
                    "cgbgm_title",
                    self.track as i32 - 1,
                    40,
                    460,
                )?;
            }
            for i in 0..20 {
                image(
                    rt,
                    &mut scene,
                    "cgbgm_bt01",
                    i + 20 * i32::from(self.selected && i + 1 == self.track as i32),
                    29 + i * 29,
                    502,
                )?;
            }
            for i in 0..4 {
                image(rt, &mut scene, "cgbgm_bt02", i, 385 + i * 57, 452)?;
            }
            return Ok(scene);
        }
        image(rt, &mut scene, "bgm_win", 0, 301, 556)?;
        if self.track > 0 {
            image(rt, &mut scene, "bgm_name", self.track as i32 - 1, 301, 556)?;
        }
        for i in 0..info.music_tracks as i32 {
            image(
                rt,
                &mut scene,
                "bgm_no",
                i + if self.track == i as usize + 1 { 32 } else { 0 },
                151 + 30 * (i % 20),
                if i < 20 { 492 } else { 522 },
            )?;
        }
        for i in 0..4 {
            image(
                rt,
                &mut scene,
                "bgm_ctrl",
                i + if i == i32::from(!self.playing) { 4 } else { 0 },
                511 + 60 * i,
                522,
            )?;
        }
        Ok(scene)
    }
    fn click(&mut self, rt: &mut Runtime, x: f32, y: f32) -> Result<bool> {
        if let Some((id, frame, count)) = self.picture.take() {
            if frame + 1 < count {
                self.picture = Some((id, frame + 1, count))
            }
            return Ok(false);
        }
        let info = rt.extras_info()?;
        let hit = |a, b, w, h| hit_strip(x, y, (a, b), (0, 0), (w, h), 1).is_some();
        if self.ld {
            if hit(657, 550, 143, 50) {
                return Ok(true);
            }
            if let Some(p) = hit_strip(x, y, (11, 13), (121, 0), (121, 51), 5) {
                self.page = p;
            } else if self.page != 4
                && (633.0..789.0).contains(&x)
                && y >= 16.0
                && y < if self.page == 0 { 84.0 } else { 132.0 }
            {
                let i = ((y - 16.0) / 24.0) as usize;
                if i < 3 {
                    self.hair = i;
                } else {
                    self.costume = i - 3;
                }
                self.style = self.hair + if self.page == 0 { 0 } else { 3 * self.costume };
                return Ok(false);
            } else {
                self.style = match self.page {
                    0 => self.hair,
                    4 => 0,
                    _ => self.hair + 3 * self.costume,
                };
            }
        } else {
            if let Some(i) = hit_strip(x, y, (48, 21), (115, 0), (110, 32), info.pages.len()) {
                self.page = i;
                return Ok(false);
            }
            if hit(0, 524, 120, 60) {
                return Ok(true);
            }
            if let Some(i) = hit_strip(x, y, (421, 299), (104, 0), (100, 24), 3) {
                self.style = i;
                return Ok(false);
            }
        }
        let page = info.pages.get(self.page).ok_or("missing gallery page")?;
        for entry in &page.scenes {
            if entry.unlocked && hit(entry.x, entry.y, 100, 75) {
                rt.extras_replay(self.page, entry.id, self.style as i32)?;
                return Ok(false);
            }
        }
        for entry in &page.images {
            if entry.unlocked && hit(entry.x, entry.y, 100, 75) {
                if let Some(&count) = entry.variants.get(self.style)
                    && count > 0
                {
                    self.picture = Some((entry.id, 0, count));
                }
                return Ok(false);
            }
        }
        let mut selected = None;
        for i in 0..info.music_tracks as i32 {
            if if self.ld {
                hit(29 + i * 29, 502, 28, 37)
            } else {
                hit(151 + 30 * (i % 20), if i < 20 { 492 } else { 522 }, 28, 28)
            } {
                selected = Some(i as usize + 1);
            }
        }
        if let Some(control) = if self.ld {
            hit_strip(x, y, (385, 452), (57, 0), (52, 40), 4)
        } else {
            hit_strip(x, y, (511, 522), (60, 0), (58, 28), 4)
        } {
            selected = Some(match control {
                0 => self.track.max(1),
                1 => 0,
                2 => {
                    if self.track <= 1 {
                        info.music_tracks
                    } else {
                        self.track - 1
                    }
                }
                _ => self.track % info.music_tracks + 1,
            });
        }
        if let Some(track) = selected {
            rt.extras_music(track as i32)?;
            self.playing = track != 0;
            if self.playing {
                self.selected = true;
                self.track = track;
            }
        }
        Ok(false)
    }
}
#[cfg(test)]
mod frontend_contract {
    use super::*;
    #[test]
    fn route_and_variant_gaps_are_inert() {
        for (x, y, step, w, h, count) in [(24, 94, 152, 144, 450, 5), (32, 128, 248, 240, 420, 3)] {
            for i in 0..count {
                let left = (x + i * step) as f32;
                let hit = |a, b| hit_strip(a, b, (x, y), (step, 0), (w, h), count as usize);
                assert_eq!(hit(left, y as f32), Some(i as usize));
                assert_eq!(hit(left + w as f32, y as f32), None);
                assert_eq!(hit(left, (y + h) as f32), None);
            }
        }
    }
    #[test]
    fn quick_load_never_confuses_manual_slot_one() {
        let dir = std::env::temp_dir().join(format!("yuka-slot-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for (name, expected) in [
            ("savedata.001", None),
            ("savedata.099", Some("savedata.099")),
            ("savedata.999", Some("savedata.999")),
        ] {
            std::fs::File::create_new(dir.join(name)).unwrap();
            assert_eq!(quick_name(&dir), expected);
        }
        for name in ["savedata.001", "savedata.099", "savedata.999"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
