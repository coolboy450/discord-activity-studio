//! Thai glyph support. egui's bundled fonts have no Thai, so a Thai-capable
//! font already installed with the OS is added as a fallback. No font file is
//! shipped with the app. eframe's `system_fonts` feature is a second safety net.

use eframe::egui::{self, FontData, FontFamily};
use eframe::epaint::text::{FontInsert, FontPriority, InsertFontFamily};

const CANDIDATES: &[&str] = &[
    // Windows (Leelawadee UI ships with Windows 8+, Tahoma covers Thai too).
    r"C:\Windows\Fonts\LeelawUI.ttf",
    r"C:\Windows\Fonts\leelawad.ttf",
    r"C:\Windows\Fonts\tahoma.ttf",
    // Linux development machines.
    "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansThai-Regular.ttf",
    "/usr/share/fonts/truetype/tlwg/Loma.ttf",
    "/usr/share/fonts/opentype/tlwg/Loma.otf",
];

/// Returns the font path that was loaded, if any.
pub fn install_thai_fallback(ctx: &egui::Context) -> Option<&'static str> {
    let windows_dir = std::env::var("WINDIR").ok();
    for &path in CANDIDATES {
        let resolved = match (&windows_dir, path.strip_prefix(r"C:\Windows")) {
            (Some(win), Some(rest)) => format!("{win}{rest}"),
            _ => path.to_string(),
        };
        if let Ok(bytes) = std::fs::read(&resolved) {
            ctx.add_font(FontInsert::new(
                "thai-fallback",
                FontData::from_owned(bytes),
                vec![
                    InsertFontFamily {
                        family: FontFamily::Proportional,
                        priority: FontPriority::Lowest,
                    },
                    InsertFontFamily {
                        family: FontFamily::Monospace,
                        priority: FontPriority::Lowest,
                    },
                ],
            ));
            return Some(path);
        }
    }
    None
}
