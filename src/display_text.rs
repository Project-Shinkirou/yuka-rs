//! Reversible display-only glyph substitution used by some supplied PC patches.
//! Script bytes, VM values, resource paths and native saves remain untouched.
use crate::Result;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Default, Deserialize)]
pub(crate) struct DisplayText {
    source: String,
    target: String,
}

impl DisplayText {
    pub(crate) fn validate(&self) -> Result<()> {
        let source: Vec<_> = self.source.chars().collect();
        let target: Vec<_> = self.target.chars().collect();
        if source.len() != target.len()
            || source.len() > 4096
            || source
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != source.len()
            || target
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != target.len()
        {
            return Err("Invalid or ambiguous display text substitution".into());
        }
        Ok(())
    }

    fn translate(&self, text: &str, reverse: bool) -> String {
        let (from, to) = if reverse {
            (&self.target, &self.source)
        } else {
            (&self.source, &self.target)
        };
        let table: BTreeMap<_, _> = from.chars().zip(to.chars()).collect();
        text.chars()
            .map(|ch| table.get(&ch).copied().unwrap_or(ch))
            .collect()
    }

    pub(crate) fn restore(&self, text: &str) -> String {
        self.translate(text, true)
    }

    /// Translate user-visible values, never voice paths, commands or resource identities.
    pub(crate) fn json(&self, value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Array(entries) => {
                for entry in entries {
                    self.json(entry);
                }
            }
            serde_json::Value::Object(entries) => {
                for (key, value) in entries {
                    if matches!(
                        key.as_str(),
                        "text"
                            | "speaker"
                            | "dialogue"
                            | "caption"
                            | "chapter"
                            | "window"
                            | "family"
                            | "given"
                            | "name"
                    ) {
                        if let Some(text) = value.as_str() {
                            *value = self.translate(text, false).into();
                        }
                    } else if key == "choices" {
                        if let Some(choices) = value.as_array_mut() {
                            for choice in choices {
                                if let Some(text) = choice.as_str() {
                                    *choice = self.translate(text, false).into();
                                }
                            }
                        }
                    } else {
                        self.json(value);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitution_is_simultaneous_reversible_and_display_only() -> Result<()> {
        let map = DisplayText {
            source: "遙樣样".into(),
            target: "呢样麗".into(),
        };
        map.validate()?;
        let mut value = serde_json::json!({"dialogue":"這樣遙 A", "voices":["樣.ogg"], "choices":["樣", "遙"], "player_name":{"family":"樣"}});
        map.json(&mut value);
        assert_eq!(value["dialogue"], "這样呢 A");
        assert_eq!(value["voices"][0], "樣.ogg");
        assert_eq!(value["choices"][0], "样");
        assert_eq!(value["player_name"]["family"], "样");
        assert_eq!(map.restore("這样呢 A"), "這樣遙 A");
        assert!(
            DisplayText {
                source: "甲甲".into(),
                target: "乙丙".into()
            }
            .validate()
            .is_err()
        );
        assert!(
            DisplayText {
                source: "甲乙".into(),
                target: "丙丙".into()
            }
            .validate()
            .is_err()
        );
        Ok(())
    }
}
