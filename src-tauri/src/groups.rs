//! Grupowanie instancji w liście: grupy użytkownika, przypisania, ulubione i notatki.
//! Zapis atomowy w `<root>/instance-groups.json`.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

const MAX_GROUPS: usize = 64;
const MAX_NOTE: usize = 4000;
const MAX_ENTRIES: usize = 2000;

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Groups {
    #[serde(default)]
    pub groups: Vec<Group>,
    /// instancja → id grupy (brak wpisu = „Bez grupy”).
    #[serde(default)]
    pub assign: BTreeMap<String, String>,
    #[serde(default)]
    pub starred: Vec<String>,
    #[serde(default)]
    pub notes: BTreeMap<String, String>,
    /// Zwinięcie wbudowanych sekcji („favorites”, „ungrouped”).
    #[serde(default)]
    pub collapsed_builtin: Vec<String>,
}

fn path() -> std::path::PathBuf {
    crate::paths::root().join("instance-groups.json")
}

fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn get() -> Groups {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Sprawdza i normalizuje dane z interfejsu.
pub fn sanitize(mut g: Groups) -> Result<Groups> {
    if g.groups.len() > MAX_GROUPS || g.assign.len() > MAX_ENTRIES || g.starred.len() > MAX_ENTRIES || g.notes.len() > MAX_ENTRIES {
        bail!("Zbyt wiele wpisów grup");
    }
    for gr in &mut g.groups {
        if !id_ok(&gr.id) {
            bail!("Niepoprawny identyfikator grupy");
        }
        gr.name = gr.name.trim().chars().take(40).collect();
        if gr.name.is_empty() {
            bail!("Nazwa grupy jest pusta");
        }
    }
    let ids: Vec<String> = g.groups.iter().map(|x| x.id.clone()).collect();
    g.assign.retain(|k, v| id_ok(k) && ids.contains(v));
    g.starred.retain(|k| id_ok(k));
    g.starred.dedup();
    g.notes.retain(|k, v| {
        *v = v.chars().take(MAX_NOTE).collect();
        id_ok(k) && !v.trim().is_empty()
    });
    g.collapsed_builtin.retain(|k| k == "favorites" || k == "ungrouped");
    Ok(g)
}

pub fn set(g: Groups) -> Result<Groups> {
    let g = sanitize(g)?;
    crate::fsutil::write_atomic(&path(), serde_json::to_vec_pretty(&g)?)?;
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_groups() {
        let mut g = Groups::default();
        g.groups.push(Group { id: "g1".into(), name: "  Moje  ".into(), collapsed: false });
        g.assign.insert("inst1".into(), "g1".into());
        g.assign.insert("inst2".into(), "missing".into());
        g.assign.insert("../x".into(), "g1".into());
        g.notes.insert("inst1".into(), "  ".into());
        g.collapsed_builtin = vec!["favorites".into(), "evil".into()];
        let s = sanitize(g).unwrap();
        assert_eq!(s.groups[0].name, "Moje");
        assert_eq!(s.assign.len(), 1);
        assert!(s.notes.is_empty());
        assert_eq!(s.collapsed_builtin, vec!["favorites".to_string()]);
        let mut bad = Groups::default();
        bad.groups.push(Group { id: "../a".into(), name: "x".into(), collapsed: false });
        assert!(sanitize(bad).is_err());
    }
}
