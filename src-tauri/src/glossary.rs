//! Persistent project glossary with conflict detection.
//!
//! A chapter may introduce a name, an organisation, a technique or an idiom.
//! The glossary is stored as JSON next to the project and is consulted for every
//! translation request, so the same source never silently changes its Russian
//! form between chapters.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlossaryKind {
    Name,
    Organisation,
    Place,
    Term,
    Address,
    Idiom,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GlossaryEntry {
    pub source: String,
    pub target: String,
    #[serde(default = "default_kind")]
    pub kind: GlossaryKind,
    #[serde(default)]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter: Option<u32>,
}

fn default_kind() -> GlossaryKind {
    GlossaryKind::Term
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Glossary {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<GlossaryEntry>,
}

fn default_version() -> u32 {
    1
}

impl Glossary {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("glossary: чтение {}: {error}", path.display()))?;
        let glossary: Self = serde_json::from_str(&text)
            .map_err(|error| format!("glossary: JSON {}: {error}", path.display()))?;
        Ok(glossary)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("glossary: каталог {}: {error}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| format!("glossary: сериализация: {error}"))?;
        std::fs::write(path, text)
            .map_err(|error| format!("glossary: запись {}: {error}", path.display()))
    }

    /// Adds or replaces an entry by source. A locked entry cannot be replaced
    /// silently; the caller gets an error and must unlock it first.
    pub fn upsert(&mut self, entry: GlossaryEntry) -> Result<(), String> {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|item| item.source == entry.source)
        {
            if existing.locked && existing.target != entry.target {
                return Err(format!(
                    "glossary: «{}» закреплён как «{}», нельзя заменить на «{}»",
                    entry.source, existing.target, entry.target
                ));
            }
            *existing = entry;
        } else {
            self.entries.push(entry);
        }
        Ok(())
    }

    /// Entries whose source occurs in the text, up to `limit`, longest first.
    pub fn relevant<'a>(&'a self, text: &str, limit: usize) -> Vec<&'a GlossaryEntry> {
        let mut matches: Vec<&GlossaryEntry> = self
            .entries
            .iter()
            .filter(|entry| !entry.source.is_empty() && text.contains(&entry.source))
            .collect();
        matches.sort_by_key(|entry| std::cmp::Reverse(entry.source.chars().count()));
        matches.truncate(limit);
        matches
    }

    pub fn prompt_pairs(&self, text: &str, limit: usize) -> Vec<(String, String)> {
        self.relevant(text, limit)
            .into_iter()
            .map(|entry| (entry.source.clone(), entry.target.clone()))
            .collect()
    }

    /// Every source that has more than one target in the glossary.
    pub fn conflicts(&self) -> BTreeMap<String, Vec<String>> {
        let mut by_source: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in &self.entries {
            by_source
                .entry(entry.source.clone())
                .or_default()
                .push(entry.target.clone());
        }
        by_source.retain(|_, targets| {
            targets.sort();
            targets.dedup();
            targets.len() > 1
        });
        by_source
    }

    /// Resolves a translation that still contains source CJK by replacing
    /// locked glossary sources with their target.
    pub fn apply_locked(&self, text: &str) -> String {
        let mut result = text.to_string();
        for entry in self.entries.iter().filter(|entry| entry.locked) {
            if !entry.source.is_empty() {
                result = result.replace(&entry.source, &entry.target);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(source: &str, target: &str) -> GlossaryEntry {
        GlossaryEntry {
            source: source.into(),
            target: target.into(),
            kind: GlossaryKind::Name,
            locked: true,
            chapter: None,
        }
    }

    #[test]
    fn relevant_entries_are_longest_first_and_limited() {
        let glossary = Glossary {
            version: 1,
            entries: vec![
                entry("杨娜", "Ян На"),
                entry("杨", "Ян"),
                entry("穆儿", "Му Эр"),
            ],
        };
        let pairs = glossary.prompt_pairs("杨娜看着穆儿。", 2);
        assert_eq!(pairs[0].0, "杨娜");
        assert_eq!(pairs[1].0, "穆儿");
    }

    #[test]
    fn locked_entry_cannot_be_silently_replaced() {
        let mut glossary = Glossary::default();
        glossary.upsert(entry("杨娜", "Ян На")).unwrap();
        assert!(glossary.upsert(entry("杨娜", "Янна")).is_err());
    }

    #[test]
    fn conflicts_are_reported() {
        let glossary = Glossary {
            version: 1,
            entries: vec![entry("阿城", "А Чэн"), entry("阿城", "Ачэн")],
        };
        let conflicts = glossary.conflicts();
        assert_eq!(conflicts.get("阿城").map(Vec::len), Some(2));
    }

    #[test]
    fn locked_names_replace_cjk_remnants() {
        let glossary = Glossary {
            version: 1,
            entries: vec![entry("杨娜", "Ян На")],
        };
        assert_eq!(glossary.apply_locked("Привет, 杨娜!"), "Привет, Ян На!");
    }
}
