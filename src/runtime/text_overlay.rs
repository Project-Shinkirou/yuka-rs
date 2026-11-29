//! The original LoveDere acquired-word notification is a separate text drawable.
use super::*;

pub(super) const DEFAULT_KEYWAIT_FUNCTIONS: i32 = 0x7ff;

#[derive(Clone, Debug, Serialize)]
pub struct TextOverlay {
    pub slot: i32,
    pub text: String,
    /// Absolute left, top, right, bottom. GraphicTextRect stores a RECT, not a size.
    pub rect: [i32; 4],
    pub color: [u8; 3],
    pub border_color: [u8; 3],
    pub font_size: u32,
}

impl TextOverlay {
    fn new(slot: i32) -> Self {
        Self {
            slot,
            text: String::new(),
            rect: [0, 0, 800, 600],
            color: [255; 3],
            border_color: [0; 3],
            font_size: 28,
        }
    }
}

fn rgb(value: i32) -> [u8; 3] {
    let value = value as u32;
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

impl Runtime {
    /// Host-rendered text from the original scripted notification layer only.
    pub fn text_overlays(&self) -> Vec<TextOverlay> {
        self.text_overlays
            .values()
            .filter_map(|overlay| {
                let layer = self.scene.layers.get(&overlay.slot)?;
                if !layer.visible || overlay.text.is_empty() {
                    return None;
                }
                let mut overlay = overlay.clone();
                overlay.rect[0] += layer.x;
                overlay.rect[2] += layer.x;
                overlay.rect[1] += layer.y;
                overlay.rect[3] += layer.y;
                Some(overlay)
            })
            .collect()
    }

    pub(super) fn popup_active(&self) -> bool {
        self.text_overlays.values().any(|overlay| {
            !overlay.text.is_empty()
                && self
                    .scene
                    .layers
                    .get(&overlay.slot)
                    .is_some_and(|layer| layer.visible)
        })
    }

    /// Only the verified separate notification text layer is handled here; unknown
    /// drawable IDs still reach the normal unsupported-operation error.
    pub(super) fn popup_text_command(&mut self, function: &str, args: &[Value]) -> Result<bool> {
        if !matches!(
            function,
            "GraphicTextRect" | "TextColor" | "TextBorderColor" | "FontSet" | "StrOutNWC"
        ) || !self.is_lovedere()
            || args.is_empty()
            || int(args, 0)? != 1021
        {
            return Ok(false);
        }
        match function {
            "GraphicTextRect" => {
                if args.len() != 5 {
                    return Err("GraphicTextRect requires layer,left,top,right,bottom".into());
                }
                let rect = [int(args, 1)?, int(args, 2)?, int(args, 3)?, int(args, 4)?];
                if rect.iter().any(|value| !(-8192..=8192).contains(value))
                    || rect[2] <= rect[0]
                    || rect[3] <= rect[1]
                {
                    return Err("notification text rectangle is invalid".into());
                }
                self.text_overlays
                    .entry(1021)
                    .or_insert_with(|| TextOverlay::new(1021))
                    .rect = rect;
            }
            "TextColor" | "TextBorderColor" => {
                let value = rgb(int(args, 1)?);
                let overlay = self
                    .text_overlays
                    .entry(1021)
                    .or_insert_with(|| TextOverlay::new(1021));
                if function == "TextColor" {
                    overlay.color = value;
                } else {
                    overlay.border_color = value;
                }
            }
            "FontSet" => {
                if int(args, 1)? != 0 {
                    return Err("unverified notification font id".into());
                }
                self.text_overlays
                    .entry(1021)
                    .or_insert_with(|| TextOverlay::new(1021))
                    .font_size = 28;
            }
            "StrOutNWC" => {
                if !self.scene.layers.contains_key(&1021) {
                    return Err("notification text layer has not been created".into());
                }
                let text = string(args, 1)?;
                let overlay = self
                    .text_overlays
                    .entry(1021)
                    .or_insert_with(|| TextOverlay::new(1021));
                if overlay.text.len().saturating_add(text.len()) > 65536 {
                    return Err("notification text exceeds its bound".into());
                }
                overlay.text.push_str(text);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    #[ignore = "requires supplied LoveDere through YUKA_TEST_LOVEDERE"]
    fn lovedere_acquired_word_popup_runs_and_restores_key_functions() -> Result<()> {
        let game = PathBuf::from(std::env::var("YUKA_TEST_LOVEDERE")?);
        for (character, suffix) in [(0, 1), (1, 4), (2, 2), (3, 3)] {
            let mut runtime = Runtime::new_unstarted(
                &game,
                "yks\\system\\sys_massage.yks",
                TextEncoding::ShiftJis,
                true,
                true,
                0,
            )?;
            runtime.stack.last_mut().unwrap().vm.set_variable(
                Slot::IntegerVariable {
                    bank: "Flag".into(),
                    id: 100,
                },
                Value::Integer(character),
            )?;
            runtime.stack.last_mut().unwrap().vm.set_variable(
                Slot::StringVariable {
                    bank: "String".into(),
                    id: 1,
                },
                text_value_encoded("言葉を手に入れました。", TextEncoding::ShiftJis),
            )?;
            // A synthetic native fixture starts before the first instruction. Loading it
            // executes the actual original helper; it does not make popup saves available.
            if character == 0
                && let Ok(path) = std::env::var("YUKA_TEST_POPUP_FIXTURE")
            {
                let mut fixture = crate::native_save::NativeSave::default();
                crate::native_save::write_u32(
                    &mut fixture.state_header,
                    0x154,
                    DEFAULT_KEYWAIT_FUNCTIONS as u32,
                )?;
                fixture.frames = runtime
                    .stack
                    .last()
                    .unwrap()
                    .vm
                    .export_native_frames(|_| Ok("yks\\system\\sys_massage.yks".into()))?;
                fixture.flags[100] = character;
                fixture.strings.insert(
                    1,
                    encoding_rs::SHIFT_JIS
                        .encode("言葉を手に入れました。")
                        .0
                        .into_owned(),
                );
                fs::write(&path, fixture.to_bytes()?)?;
                let mut loaded = Runtime::new_unstarted(
                    &game,
                    LOVEDERE_SCRIPT,
                    TextEncoding::ShiftJis,
                    true,
                    true,
                    0,
                )?;
                loaded.load_native(Path::new(&path))?;
                assert_eq!(loaded.text_overlays().len(), 1);
                assert!(!loaded.can_save());
            }
            runtime.drive()?;
            assert!(runtime.waiting_key());
            assert!(!runtime.can_save());
            assert!(!runtime.submenu_enabled());
            assert_eq!(runtime.keywait_functions, 0);
            assert!(runtime.history().is_empty());
            assert_eq!(
                runtime.layer_sources[&1020],
                format!("ykg\\system\\window\\option_cwwindow{suffix}.ykg")
            );
            let text = runtime.text_overlays();
            assert_eq!(text.len(), 1);
            assert_eq!(text[0].rect, [120, 220, 680, 280]);
            assert_eq!(text[0].color, [255; 3]);
            assert_eq!(text[0].border_color, [79, 41, 0]);
            assert_eq!(text[0].text, "言葉を手に入れました。");
            assert_eq!(text[0].font_size, 28);
            let forbidden = std::env::temp_dir().join(format!(
                "yuka-forbidden-popup-{}-{character}.savedata.002",
                std::process::id()
            ));
            assert!(runtime.save_native(&forbidden).is_err());
            assert!(!forbidden.exists());
            runtime.advance()?;
            assert!(runtime.scene.finished);
            assert_eq!(runtime.keywait_functions, DEFAULT_KEYWAIT_FUNCTIONS);
            assert!(runtime.submenu_enabled());
            assert!(runtime.scene.dialogue_visible);
            assert!(runtime.text_overlays().is_empty());
            assert!(!runtime.scene.layers.contains_key(&1020));
            assert!(!runtime.scene.layers.contains_key(&1021));
        }
        let _ = fs::metadata(&game)?;
        Ok(())
    }
}
