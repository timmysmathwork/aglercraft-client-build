//! Named configurations. Any number of named profiles live in one file,
//! configs.json, next to modules.json. The live module state keeps being
//! mirrored into modules.json as before, and every flush also refreshes the
//! snapshot stored under the active profile's name, so a profile is never
//! stale. Switching profiles saves the outgoing one, resets the store to
//! defaults and replays the incoming document, so settings the incoming
//! profile does not mention fall back to their defaults.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json, json};

use super::Store;
use crate::platform::storage;

const VERSION: u64 = 1;

/// The name given to the profile every installation starts with.
pub const DEFAULT_NAME: &str = "default";

/// Longest name the Create box accepts.
pub const MAX_NAME: usize = 24;

struct State {
    active: String,
    profiles: BTreeMap<String, Json>,
    on_disk: String,
}

impl State {
    fn empty() -> State {
        State {
            active: String::new(),
            profiles: BTreeMap::new(),
            on_disk: String::new(),
        }
    }

    fn parse(text: Option<String>) -> State {
        let mut st = State {
            on_disk: text.clone().unwrap_or_default(),
            ..State::empty()
        };
        let Some(text) = text else {
            return st;
        };
        let Ok(Json::Object(map)) = serde_json::from_str::<Json>(&text) else {
            return st;
        };
        if let Some(active) = map.get("active").and_then(Json::as_str) {
            st.active = active.to_string();
        }
        if let Some(Json::Object(profiles)) = map.get("profiles") {
            for (name, doc) in profiles {
                st.profiles.insert(name.clone(), doc.clone());
            }
        }
        st
    }

    fn serialize(active: &str, profiles: &BTreeMap<String, Json>) -> String {
        let mut out = Map::new();
        out.insert("version".into(), json!(VERSION));
        out.insert("active".into(), json!(active));
        let mut p = Map::new();
        for (name, doc) in profiles {
            p.insert(name.clone(), doc.clone());
        }
        out.insert("profiles".into(), Json::Object(p));
        Json::Object(out).to_string()
    }

    fn store_if_changed(&mut self) {
        let text = Self::serialize(&self.active, &self.profiles);
        if text == self.on_disk {
            return;
        }
        self.on_disk = text.clone();
        storage::CONFIGS.store(&text);
    }
}

static STATE: std::sync::Mutex<Option<State>> = std::sync::Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.get_or_insert_with(State::empty);
    f(st)
}

fn bad_name(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        Some("the name is empty")
    } else if trimmed.len() > MAX_NAME {
        Some("the name is too long")
    } else if trimmed
        .chars()
        .any(|c| matches!(c, '"' | '/' | '\\' | '{' | '}' | '<' | '>' | ':' | '*' | '?' | '|'))
    {
        Some("the name has characters a file name cannot hold")
    } else {
        None
    }
}

/// Profile names in map order (sorted). Always at least one once the file has
/// been seeded.
pub fn names() -> Vec<String> {
    with(|st| st.profiles.keys().cloned().collect())
}

/// The profile changes land in while it is active. Empty while the active
/// profile was deleted and nothing new has been picked.
pub fn active() -> String {
    with(|st| st.active.clone())
}

pub fn count() -> usize {
    with(|st| st.profiles.len())
}

/// Called by the loader before it falls back to modules.json. Applies the
/// active profile if the file has any, and reports whether it did.
pub(super) fn load_active(s: &Store) -> bool {
    let st = State::parse(storage::CONFIGS.load());
    if st.profiles.is_empty() {
        return false;
    }
    let mut st = st;
    if !st.profiles.contains_key(&st.active) {
        // The saved active name is gone or was never valid; the first profile
        // in map order stands in rather than failing the load.
        st.active = st.profiles.keys().next().cloned().unwrap_or_default();
    }
    if let Some(doc) = st.profiles.get(&st.active) {
        super::persist::apply(s, &doc.to_string());
    }
    let _ = STATE.lock().unwrap_or_else(|e| e.into_inner()).insert(st);
    true
}

/// Called by the loader on the legacy path: whatever modules.json (or the
/// defaults) produced becomes the "default" profile.
pub(super) fn seed_default(doc: &str) {
    with(|st| {
        if st.profiles.is_empty() {
            st.profiles
                .insert(DEFAULT_NAME.to_string(), serde_json::from_str::<Json>(doc).unwrap_or(Json::Null));
            st.active = DEFAULT_NAME.to_string();
            st.store_if_changed();
        }
    });
}

/// Called by the persister on every flush of the live document: the active
/// profile's snapshot is refreshed so profiles never go stale.
pub(super) fn on_flush(doc: &str) {
    with(|st| {
        if st.active.is_empty() || !st.profiles.contains_key(&st.active) {
            return;
        }
        let parsed = serde_json::from_str::<Json>(doc).unwrap_or(Json::Null);
        if st.profiles.insert(st.active.clone(), parsed).is_some() {
            st.store_if_changed();
        }
    });
}

/// Makes a new profile out of the current live state and switches to it.
pub fn create(raw: &str) -> Result<String, String> {
    let name = raw.trim().to_string();
    if let Some(err) = bad_name(&name) {
        return Err(err.to_string());
    }
    let doc = super::persist::document(super::store());
    let live = serde_json::from_str::<Json>(&doc).unwrap_or(Json::Null);
    with(|st| {
        if st.profiles.contains_key(&name) {
            return Err(format!("a profile named {name} already exists"));
        }
        st.profiles.insert(name.clone(), live);
        st.active = name.clone();
        st.store_if_changed();
        Ok(name)
    })
}

/// Switches to a named profile: saves the outgoing live state under the
/// outgoing name, resets the store to defaults, then replays the target.
pub fn switch(to: &str) -> Result<String, String> {
    let name = to.trim().to_string();
    let s = super::store();
    let outgoing = super::persist::document(s);
    let target = with(|st| {
        let Some(doc) = st.profiles.get(&name) else {
            return Err(format!("no profile named {name}"));
        };
        let doc = doc.clone();
        if !st.active.is_empty() && st.profiles.contains_key(&st.active) {
            let outgoing = serde_json::from_str::<Json>(&outgoing).unwrap_or(Json::Null);
            st.profiles.insert(st.active.clone(), outgoing);
        }
        st.active = name.clone();
        st.store_if_changed();
        Ok(doc)
    })?;
    s.reset_defaults();
    super::persist::apply(s, &target.to_string());
    // Write the live file straight away so both files agree from here on.
    super::save();
    Ok(name)
}

/// Deletes a profile. Deleting the active one leaves the live state as is,
/// unnamed, until another profile is picked or created.
pub fn remove(name: &str) -> Result<String, String> {
    let name = name.trim().to_string();
    with(|st| {
        if st.profiles.remove(&name).is_none() {
            return Err(format!("no profile named {name}"));
        }
        if st.active == name {
            st.active.clear();
        }
        st.store_if_changed();
        Ok(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_before_use() {
        assert!(bad_name("").is_some());
        assert!(bad_name("   ").is_some());
        assert!(bad_name("a b/c").is_some());
        assert!(bad_name("quote\"d").is_some());
        assert!(bad_name("pvp").is_none());
        assert!(bad_name("an extremely long profile name that goes on").is_some());
    }

    #[test]
    fn a_fresh_state_has_no_profiles() {
        let st = State::parse(None);
        assert!(st.profiles.is_empty());
        assert!(st.active.is_empty());
    }
}
