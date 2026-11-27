//! Local Ayu message filters. Matching is pure and can be tested without Iced
//! or a Telegram session.

use crate::bridge::MsgRow;
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use uuid::Uuid;

const MAX_PATTERN_BYTES: usize = 8_192;
const BACKUP_VERSION: i64 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct FilterRule {
    pub id: String,
    #[serde(alias = "text")]
    pub pattern: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    pub reversed: bool,
    pub case_insensitive: bool,
    pub dialog_id: Option<i64>,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct FilterExclusion {
    #[serde(alias = "dialogId")]
    pub dialog_id: i64,
    #[serde(alias = "filterId")]
    pub filter_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FilterStore {
    pub enabled: bool,
    pub rules: Vec<FilterRule>,
    pub exclusions: Vec<FilterExclusion>,
    #[serde(skip)]
    compiled: Vec<Option<Regex>>,
}

impl FilterStore {
    pub fn read_at(path: &Path) -> Self {
        let mut store: FilterStore = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        store.rebuild();
        store
    }

    pub fn write_at(&self, path: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, bytes)
    }

    pub fn add_rule(
        &mut self,
        pattern: String,
        case_insensitive: bool,
        reversed: bool,
        dialog_id: Option<i64>,
    ) -> Result<String, String> {
        if pattern.trim().is_empty() {
            return Err("Enter a regular expression.".to_string());
        }
        if pattern.len() > MAX_PATTERN_BYTES {
            return Err("The regular expression is too long.".to_string());
        }
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(case_insensitive)
            .multi_line(true)
            .build()
            .map_err(|error| error.to_string())?;
        let id = Uuid::new_v4().to_string();
        self.rules.push(FilterRule {
            id: id.clone(),
            pattern,
            enabled: true,
            reversed,
            case_insensitive,
            dialog_id,
        });
        self.compiled.push(Some(regex));
        Ok(id)
    }

    pub fn remove_rule(&mut self, id: &str) -> bool {
        let Some(index) = self.rules.iter().position(|rule| rule.id == id) else {
            return false;
        };
        self.rules.remove(index);
        if index < self.compiled.len() {
            self.compiled.remove(index);
        }
        self.exclusions
            .retain(|exclusion| exclusion.filter_id != id);
        true
    }

    pub fn toggle_rule(&mut self, id: &str) -> bool {
        let Some(rule) = self.rules.iter_mut().find(|rule| rule.id == id) else {
            return false;
        };
        rule.enabled = !rule.enabled;
        true
    }

    pub fn toggle_exclusion(&mut self, dialog_id: i64, filter_id: &str) {
        if let Some(index) = self.exclusions.iter().position(|exclusion| {
            exclusion.dialog_id == dialog_id && exclusion.filter_id == filter_id
        }) {
            self.exclusions.remove(index);
        } else {
            self.exclusions.push(FilterExclusion {
                dialog_id,
                filter_id: filter_id.to_string(),
            });
        }
    }

    pub fn is_excluded(&self, dialog_id: i64, filter_id: &str) -> bool {
        self.exclusions
            .iter()
            .any(|exclusion| exclusion.dialog_id == dialog_id && exclusion.filter_id == filter_id)
    }

    pub fn export_backup_json(&self) -> Result<String, String> {
        let filters = self
            .rules
            .iter()
            .map(|rule| {
                json!({
                    "caseInsensitive": rule.case_insensitive,
                    "dialogId": rule.dialog_id,
                    "enabled": rule.enabled,
                    "id": rule.id,
                    "reversed": rule.reversed,
                    "text": rule.pattern,
                })
            })
            .collect::<Vec<_>>();
        let exclusions = self
            .exclusions
            .iter()
            .map(|exclusion| {
                json!({
                    "dialogId": exclusion.dialog_id,
                    "filterId": exclusion.filter_id,
                })
            })
            .collect::<Vec<_>>();
        serde_json::to_string_pretty(&json!({
            "version": BACKUP_VERSION,
            "filters": filters,
            "exclusions": exclusions,
            "removeFiltersById": Value::Null,
            "removeExclusions": Value::Null,
        }))
        .map_err(|error| error.to_string())
    }

    pub fn import_backup_json(&mut self, raw: &str) -> Result<usize, String> {
        let root: Value = serde_json::from_str(raw).map_err(|error| error.to_string())?;
        let Some(object) = root.as_object() else {
            return Err("Backup JSON must be an object.".to_string());
        };
        if object
            .get("version")
            .and_then(Value::as_i64)
            .is_some_and(|version| version > BACKUP_VERSION)
        {
            return Err("Unsupported filter backup version.".to_string());
        }

        let mut next = self.clone();
        let mut changes = 0usize;

        if let Some(filters) = object.get("filters").and_then(Value::as_array) {
            for item in filters {
                let Some(rule) = parse_backup_rule(item)? else {
                    continue;
                };
                if let Some(existing) = next.rules.iter_mut().find(|entry| entry.id == rule.id) {
                    if *existing != rule {
                        *existing = rule;
                        changes += 1;
                    }
                } else {
                    next.rules.push(rule);
                    changes += 1;
                }
            }
        }

        if let Some(exclusions) = object.get("exclusions").and_then(Value::as_array) {
            for item in exclusions {
                let Some(exclusion) = parse_backup_exclusion(item) else {
                    continue;
                };
                if !next.exclusions.contains(&exclusion) {
                    next.exclusions.push(exclusion);
                    changes += 1;
                }
            }
        }

        if let Some(removed) = object.get("removeFiltersById").and_then(Value::as_array) {
            for id in removed.iter().filter_map(Value::as_str) {
                let Some(id) = normalize_filter_id(id) else {
                    continue;
                };
                if next.remove_rule(&id) {
                    changes += 1;
                }
            }
        }

        if let Some(removed) = object.get("removeExclusions").and_then(Value::as_array) {
            for item in removed {
                let Some(exclusion) = parse_backup_exclusion(item) else {
                    continue;
                };
                let before = next.exclusions.len();
                next.exclusions.retain(|entry| *entry != exclusion);
                if next.exclusions.len() != before {
                    changes += 1;
                }
            }
        }

        next.rebuild();
        *self = next;
        Ok(changes)
    }

    pub fn filters_message(&self, chat_id: i64, row: &MsgRow, show_filtered: bool) -> bool {
        if show_filtered || !self.enabled || self.rules.is_empty() || row.out {
            return false;
        }
        let text = filterable_text(row);
        if text.is_empty() {
            return false;
        }
        self.rules.iter().enumerate().any(|(index, rule)| {
            if !rule.enabled {
                return false;
            }
            if let Some(dialog_id) = rule.dialog_id {
                if dialog_id != chat_id {
                    return false;
                }
            } else if self
                .exclusions
                .iter()
                .any(|exclusion| exclusion.dialog_id == chat_id && exclusion.filter_id == rule.id)
            {
                return false;
            }
            let Some(regex) = self.compiled.get(index).and_then(Option::as_ref) else {
                return false;
            };
            let matched = regex.is_match(&text);
            if rule.reversed {
                !matched
            } else {
                matched
            }
        })
    }

    fn rebuild(&mut self) {
        self.compiled = self
            .rules
            .iter()
            .map(|rule| {
                if rule.pattern.is_empty() || rule.pattern.len() > MAX_PATTERN_BYTES {
                    return None;
                }
                RegexBuilder::new(&rule.pattern)
                    .case_insensitive(rule.case_insensitive)
                    .multi_line(true)
                    .build()
                    .ok()
            })
            .collect();
    }
}

pub fn filterable_text(row: &MsgRow) -> String {
    let mut text = row.text.clone();
    for part in [
        row.forwarded_from.as_deref(),
        row.sender_name.as_deref(),
        row.doc.as_ref().map(|doc| doc.name.as_str()),
        row.sticker.as_ref().map(|sticker| sticker.alt.as_str()),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(part);
    }
    text
}

fn normalize_filter_id(raw: &str) -> Option<String> {
    Uuid::parse_str(raw.trim()).ok().map(|id| id.to_string())
}

fn parse_backup_rule(item: &Value) -> Result<Option<FilterRule>, String> {
    let Some(object) = item.as_object() else {
        return Ok(None);
    };
    let Some(id) = object
        .get("id")
        .and_then(Value::as_str)
        .and_then(normalize_filter_id)
    else {
        return Ok(None);
    };
    let pattern = object
        .get("text")
        .or_else(|| object.get("pattern"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if pattern.trim().is_empty() {
        return Ok(None);
    }
    if pattern.len() > MAX_PATTERN_BYTES {
        return Err("A backup filter pattern is too long.".to_string());
    }
    let case_insensitive = object
        .get("caseInsensitive")
        .or_else(|| object.get("case_insensitive"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    RegexBuilder::new(&pattern)
        .case_insensitive(case_insensitive)
        .multi_line(true)
        .build()
        .map_err(|error| error.to_string())?;
    let dialog_id = object
        .get("dialogId")
        .or_else(|| object.get("dialog_id"))
        .and_then(Value::as_i64);
    Ok(Some(FilterRule {
        id,
        pattern,
        enabled: object
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        reversed: object
            .get("reversed")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        case_insensitive,
        dialog_id,
    }))
}

fn parse_backup_exclusion(item: &Value) -> Option<FilterExclusion> {
    let object = item.as_object()?;
    let dialog_id = object
        .get("dialogId")
        .or_else(|| object.get("dialog_id"))
        .and_then(Value::as_i64)?;
    let filter_id = object
        .get("filterId")
        .or_else(|| object.get("filter_id"))
        .and_then(Value::as_str)
        .and_then(normalize_filter_id)?;
    Some(FilterExclusion {
        dialog_id,
        filter_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_global_and_chat_scoped_filters() {
        let mut filters = FilterStore {
            enabled: true,
            ..Default::default()
        };
        filters
            .add_rule("spam".to_string(), true, false, None)
            .unwrap();
        filters
            .add_rule("local".to_string(), false, false, Some(7))
            .unwrap();

        assert!(filters.filters_message(42, &MsgRow::text(1, "SPAM", 0, false), false));
        assert!(!filters.filters_message(42, &MsgRow::text(2, "local", 0, false), false));
        assert!(filters.filters_message(7, &MsgRow::text(3, "local", 0, false), false));
        assert!(!filters.filters_message(7, &MsgRow::text(4, "spam", 0, true), false));
    }

    #[test]
    fn exclusions_and_reversed_rules_keep_their_scope() {
        let mut filters = FilterStore {
            enabled: true,
            ..Default::default()
        };
        let id = filters
            .add_rule("blocked".to_string(), false, true, None)
            .unwrap();

        assert!(filters.filters_message(42, &MsgRow::text(1, "clean", 0, false), false));
        filters.toggle_exclusion(42, &id);
        assert!(!filters.filters_message(42, &MsgRow::text(2, "clean", 0, false), false));
        assert!(!filters.filters_message(7, &MsgRow::text(3, "blocked", 0, false), false));
        assert!(!filters.filters_message(7, &MsgRow::text(4, "clean", 0, false), true));
    }

    #[test]
    fn rejects_invalid_patterns_without_storing_them() {
        let mut filters = FilterStore::default();
        assert!(filters
            .add_rule("(?<=lookbehind)".to_string(), false, false, None)
            .is_err());
        assert!(filters.rules.is_empty());
    }

    #[test]
    fn store_round_trips_rules_and_rebuilds_compiled_regexes() {
        let mut filters = FilterStore {
            enabled: true,
            ..Default::default()
        };
        filters
            .add_rule("photo|image".to_string(), true, false, Some(42))
            .unwrap();
        let bytes = serde_json::to_vec(&filters).unwrap();
        let mut loaded: FilterStore = serde_json::from_slice(&bytes).unwrap();
        loaded.rebuild();

        assert!(loaded.filters_message(42, &MsgRow::text(1, "PHOTO", 0, false), false));
        assert!(!loaded.filters_message(7, &MsgRow::text(2, "PHOTO", 0, false), false));
    }

    #[test]
    fn backup_json_round_trips_rules_and_exclusions() {
        let mut exported = FilterStore::default();
        let id = exported
            .add_rule("offer".to_string(), true, false, None)
            .unwrap();
        exported.toggle_exclusion(42, &id);
        let backup = exported.export_backup_json().unwrap();

        let mut imported = FilterStore {
            enabled: true,
            ..Default::default()
        };
        assert_eq!(imported.import_backup_json(&backup).unwrap(), 2);
        assert!(imported.is_excluded(42, &id));
        assert!(!imported.filters_message(42, &MsgRow::text(1, "OFFER", 0, false), false));
        assert!(imported.filters_message(7, &MsgRow::text(2, "OFFER", 0, false), false));
    }
}
