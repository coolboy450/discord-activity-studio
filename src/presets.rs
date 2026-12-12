//! Starter presets created on first launch. They are ordinary profiles:
//! the user can edit, rename or delete every one of them.

use crate::model::{ActivityType, Profile};

struct Preset {
    name: &'static str,
    activity_type: ActivityType,
    details: &'static str,
    state: &'static str,
}

const PRESETS: [Preset; 6] = [
    Preset {
        name: "นอน",
        activity_type: ActivityType::Playing,
        details: "กำลังนอนหลับ",
        state: "ไม่สะดวกตอบข้อความ",
    },
    Preset {
        name: "ทำงาน",
        activity_type: ActivityType::Playing,
        details: "กำลังทำงาน",
        state: "โฟกัสอยู่",
    },
    Preset {
        name: "เล่นเกม",
        activity_type: ActivityType::Playing,
        details: "กำลังเล่นเกม",
        state: "ทักได้หลังจบตา",
    },
    Preset {
        name: "เขียนโค้ด",
        activity_type: ActivityType::Playing,
        details: "กำลังเขียนโค้ด",
        state: "อยู่ในโหมดโฟกัส",
    },
    Preset {
        name: "Claude กำลังวางแผน",
        activity_type: ActivityType::Watching,
        details: "Claude กำลังวางแผน",
        state: "วางแผนงานถัดไป",
    },
    Preset {
        name: "Codex กำลังลงมือทำ",
        activity_type: ActivityType::Watching,
        details: "Codex กำลังลงมือทำ",
        state: "กำลังลงมือทำงาน",
    },
];

/// Names of the starter presets, in order.
pub fn preset_names() -> Vec<&'static str> {
    PRESETS.iter().map(|p| p.name).collect()
}

pub fn starter_presets() -> Vec<Profile> {
    PRESETS
        .iter()
        .map(|p| Profile {
            activity_type: p.activity_type,
            details: p.details.to_string(),
            state: p.state.to_string(),
            show_elapsed: true,
            ..Profile::new(p.name)
        })
        .collect()
}
