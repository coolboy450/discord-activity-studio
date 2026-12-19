//! Automatic profile switching: match running process names against rules,
//! plus the built-in developer profile pack.
//!
//! Process names are only compared locally; they are never sent anywhere.

use crate::model::{ActivityType, AutoRule, Config, Profile};

/// Case-insensitive match with `*` wildcards. A pattern without `.exe`
/// also matches the name with `.exe` appended.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.trim().to_lowercase().chars().collect();
    let n: Vec<char> = name.trim().to_lowercase().chars().collect();
    if p.is_empty() {
        return false;
    }
    fn go(p: &[char], n: &[char]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some(('*', rest)) => (0..=n.len()).any(|i| go(rest, &n[i..])),
            Some((c, rest)) => n.first() == Some(c) && go(rest, &n[1..]),
        }
    }
    if go(&p, &n) {
        return true;
    }
    // "code" should match "code.exe".
    let with_exe: Vec<char> = p.iter().copied().chain(".exe".chars()).collect();
    !pattern.to_lowercase().ends_with(".exe") && go(&with_exe, &n)
}

/// Split `a.exe|b.exe, c.exe` into trimmed non-empty names.
pub fn split_patterns(pattern: &str) -> Vec<&str> {
    pattern
        .split(['|', ','])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn rule_matches(rule: &AutoRule, running: &[String]) -> bool {
    let pats = split_patterns(&rule.pattern);
    running
        .iter()
        .any(|name| pats.iter().any(|p| glob_match(p, name)))
}

/// First enabled rule (in list order) whose pattern matches a running process
/// and whose profile exists and is enabled.
pub fn pick_rule<'a>(config: &'a Config, running: &[String]) -> Option<&'a AutoRule> {
    config.auto_rules.iter().find(|r| {
        r.enabled
            && config.profile(&r.profile_id).is_some_and(|p| p.enabled)
            && rule_matches(r, running)
    })
}

/// What the app should do after a scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoAction {
    Nothing,
    /// Show this profile.
    Apply {
        rule_id: String,
        profile_id: String,
    },
    /// No rule matches any more: go back to the manual profile (or clear).
    Restore,
}

/// Edge-triggered state: only changes of the winning rule cause an action,
/// so a manual Apply is never fought over.
#[derive(Debug, Default, Clone)]
pub struct AutoState {
    pub winner: Option<String>,
}

impl AutoState {
    pub fn evaluate(&mut self, config: &Config, running: &[String]) -> AutoAction {
        let now = pick_rule(config, running).map(|r| (r.id.clone(), r.profile_id.clone()));
        let new_id = now.as_ref().map(|(id, _)| id.clone());
        if new_id == self.winner {
            return AutoAction::Nothing;
        }
        self.winner = new_id;
        match now {
            Some((rule_id, profile_id)) => AutoAction::Apply {
                rule_id,
                profile_id,
            },
            None => AutoAction::Restore,
        }
    }

    pub fn reset(&mut self) {
        self.winner = None;
    }
}

struct DevPreset {
    name: &'static str,
    details: &'static str,
    state: &'static str,
    image: &'static str,
    tooltip: &'static str,
    /// `|`-separated process names.
    processes: &'static str,
    /// Fills details/state/cover from the song playing now.
    music: bool,
    /// Fills file/workspace from the focused editor window.
    editor: bool,
}

const DEV_PACK: [DevPreset; 12] = [
    DevPreset {
        name: "VS Code",
        details: "In {workspace}",
        state: "Working on {file}",
        image: "{lang}",
        tooltip: "{file}",
        processes: "Code.exe|Code - Insiders.exe|Cursor.exe",
        music: false,
        editor: true,
    },
    DevPreset {
        name: "JetBrains IDE",
        details: "เขียนโค้ดใน JetBrains",
        state: "กำลังรีแฟกเตอร์",
        image: "jetbrains",
        tooltip: "JetBrains",
        processes: "idea64.exe|pycharm64.exe|webstorm64.exe|rustrover64.exe|clion64.exe|rider64.exe|goland64.exe|phpstorm64.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "Visual Studio",
        details: "พัฒนาใน Visual Studio",
        state: "กำลังบิลด์โปรเจกต์",
        image: "visualstudio",
        tooltip: "Visual Studio",
        processes: "devenv.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "Terminal",
        details: "ทำงานใน Terminal",
        state: "รันคำสั่ง",
        image: "terminal",
        tooltip: "Terminal",
        processes: "WindowsTerminal.exe|wezterm-gui.exe|alacritty.exe|pwsh.exe|powershell.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "Git",
        details: "จัดการโค้ดด้วย Git",
        state: "commit / push / review",
        image: "git",
        tooltip: "Git",
        processes: "GitHubDesktop.exe|gitkraken.exe|SourceTree.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "Docker",
        details: "จัดการคอนเทนเนอร์",
        state: "Docker กำลังทำงาน",
        image: "docker",
        tooltip: "Docker",
        processes: "Docker Desktop.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "ฐานข้อมูล",
        details: "ทำงานกับฐานข้อมูล",
        state: "เขียน query",
        image: "database",
        tooltip: "Database",
        processes: "dbeaver.exe|datagrip64.exe|ssms.exe|pgAdmin4.exe|TablePlus.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "ทดสอบ API",
        details: "ทดสอบ API",
        state: "ยิง request",
        image: "api",
        tooltip: "API",
        processes: "Postman.exe|Insomnia.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "พัฒนาเกม",
        details: "ทำเกมด้วย Game Engine",
        state: "กำลังจัดฉาก",
        image: "gamedev",
        tooltip: "Game dev",
        processes: "Unity.exe|Unity Hub.exe|UnrealEditor.exe|Godot*.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "เอกสาร / โน้ต",
        details: "เขียนเอกสารและโน้ต",
        state: "จดไอเดีย",
        image: "docs",
        tooltip: "Docs",
        processes: "Obsidian.exe|Notion.exe|notepad++.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "คุยกับ AI",
        details: "ทำงานร่วมกับ AI",
        state: "คุย / วางแผนงาน",
        image: "ai",
        tooltip: "AI",
        processes: "Claude.exe|ChatGPT.exe",
        music: false,
        editor: false,
    },
    DevPreset {
        name: "ฟังเพลง (Spotify)",
        details: "{title}",
        state: "{artist}",
        image: "{cover}",
        tooltip: "{album}",
        processes: "Spotify.exe",
        music: true,
        editor: false,
    },
];

/// Names of the dev-pack profiles, in order.
pub fn dev_pack_names() -> Vec<&'static str> {
    DEV_PACK.iter().map(|p| p.name).collect()
}

impl Config {
    /// Add the developer profile pack and its auto-switch rules. Existing
    /// profiles with the same name are left alone (so this is idempotent and
    /// never overwrites edits). Returns how many profiles were added.
    pub fn add_dev_pack(&mut self) -> usize {
        let mut added = 0;
        for preset in &DEV_PACK {
            let existing = self.profiles.iter().find(|p| p.name == preset.name);
            let profile_id = match existing {
                Some(p) => p.id.clone(),
                None => {
                    let profile = Profile {
                        activity_type: if preset.music {
                            ActivityType::Listening
                        } else {
                            ActivityType::Playing
                        },
                        use_now_playing: preset.music,
                        use_editor: preset.editor,
                        small_image_key: if preset.editor {
                            "vscode".to_string()
                        } else {
                            String::new()
                        },
                        small_image_text: if preset.editor {
                            "Visual Studio Code".to_string()
                        } else {
                            String::new()
                        },
                        details: preset.details.to_string(),
                        state: preset.state.to_string(),
                        large_image_key: preset.image.to_string(),
                        large_image_text: preset.tooltip.to_string(),
                        show_elapsed: !preset.music,
                        ..Profile::new(preset.name)
                    };
                    let id = profile.id.clone();
                    self.profiles.push(profile);
                    added += 1;
                    id
                }
            };
            if !self.auto_rules.iter().any(|r| r.profile_id == profile_id) {
                self.auto_rules
                    .push(AutoRule::new(preset.processes, profile_id));
            }
        }
        added
    }
}
