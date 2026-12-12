//! Profile list operations: create, duplicate, delete, rename, select.

use crate::model::{Config, Profile, new_profile_id};
use crate::validation::{self, Issue};

impl Config {
    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    pub fn profile_index(&self, id: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.id == id)
    }

    pub fn selected_profile(&self) -> Option<&Profile> {
        self.selected_profile_id
            .as_deref()
            .and_then(|id| self.profile(id))
    }

    pub fn selected_profile_mut(&mut self) -> Option<&mut Profile> {
        let id = self.selected_profile_id.clone()?;
        self.profile_mut(&id)
    }

    /// Create a blank profile at the end of the list, select it and return its id.
    pub fn add_profile(&mut self, name: &str) -> String {
        let name = unique_name(self, name.trim());
        let profile = Profile::new(name);
        let id = profile.id.clone();
        self.profiles.push(profile);
        self.selected_profile_id = Some(id.clone());
        id
    }

    /// Copy a profile (new id, unique name) right after the original and select the copy.
    pub fn duplicate_profile(&mut self, id: &str, copy_suffix: &str) -> Option<String> {
        let index = self.profile_index(id)?;
        let mut copy = self.profiles[index].clone();
        copy.id = new_profile_id();
        copy.name = unique_name(self, &format!("{} {}", copy.name, copy_suffix));
        let new_id = copy.id.clone();
        self.profiles.insert(index + 1, copy);
        self.selected_profile_id = Some(new_id.clone());
        Some(new_id)
    }

    /// Delete a profile. When it was selected, the selection moves to the
    /// neighbouring profile (or to nothing when the list becomes empty).
    pub fn delete_profile(&mut self, id: &str) -> bool {
        let Some(index) = self.profile_index(id) else {
            return false;
        };
        self.profiles.remove(index);
        self.auto_rules.retain(|r| r.profile_id != id);
        for a in &mut self.settings.accounts {
            if a.profile_id.as_deref() == Some(id) {
                a.profile_id = None;
                a.mode = crate::model::AccountMode::Follow;
            }
        }
        if self.selected_profile_id.as_deref() == Some(id) {
            self.selected_profile_id = self
                .profiles
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|i| self.profiles.get(i)))
                .map(|p| p.id.clone());
        }
        true
    }

    /// Rename a profile. The name is trimmed and must be 1–64 characters.
    pub fn rename_profile(&mut self, id: &str, new_name: &str) -> Result<(), Issue> {
        let trimmed = new_name.trim();
        validation::validate_profile_name(trimmed)?;
        let profile = self.profile_mut(id).ok_or(Issue::ProfileNotFound)?;
        profile.name = trimmed.to_string();
        Ok(())
    }

    /// Select a profile by id. Returns `false` if it does not exist.
    pub fn select_profile(&mut self, id: &str) -> bool {
        if self.profile(id).is_some() {
            self.selected_profile_id = Some(id.to_string());
            true
        } else {
            false
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_profile_id = None;
    }

    /// Move a profile up (`-1`) or down (`+1`) in the list.
    pub fn move_profile(&mut self, id: &str, delta: isize) -> bool {
        let Some(index) = self.profile_index(id) else {
            return false;
        };
        let Some(target) = index.checked_add_signed(delta) else {
            return false;
        };
        if target >= self.profiles.len() {
            return false;
        }
        self.profiles.swap(index, target);
        true
    }
}

/// Return `base` (or "Profile" when empty), adding " 2", " 3"… until no other profile uses it.
fn unique_name(config: &Config, base: &str) -> String {
    let base = if base.is_empty() { "Profile" } else { base };
    let base: String = base.chars().take(validation::PROFILE_NAME_MAX).collect();
    let taken = |n: &str| config.profiles.iter().any(|p| p.name == n);
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken(n))
        .expect("an unused name always exists")
}
