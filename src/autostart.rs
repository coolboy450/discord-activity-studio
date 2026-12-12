//! "Start with Windows" via the per-user `Run` registry key
//! (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`). No admin rights needed.

pub const RUN_VALUE_NAME: &str = "DiscordActivityStudio";
/// Command-line flag passed when started by Windows: start hidden in the tray.
pub const MINIMIZED_FLAG: &str = "--minimized";

pub trait Autostart {
    fn is_supported(&self) -> bool;
    fn is_enabled(&self) -> Result<bool, String>;
    fn set_enabled(&self, enabled: bool) -> Result<(), String>;
}

pub fn system() -> Box<dyn Autostart> {
    #[cfg(windows)]
    {
        Box::new(windows_impl::RegistryAutostart)
    }
    #[cfg(not(windows))]
    {
        Box::new(Unsupported)
    }
}

/// Used on platforms without an implementation.
pub struct Unsupported;

impl Autostart for Unsupported {
    fn is_supported(&self) -> bool {
        false
    }
    fn is_enabled(&self) -> Result<bool, String> {
        Ok(false)
    }
    fn set_enabled(&self, _enabled: bool) -> Result<(), String> {
        Err("start with Windows is only available on Windows".into())
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{Autostart, MINIMIZED_FLAG, RUN_VALUE_NAME};
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub struct RegistryAutostart;

    fn command() -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(format!("\"{}\" {MINIMIZED_FLAG}", exe.display()))
    }

    impl Autostart for RegistryAutostart {
        fn is_supported(&self) -> bool {
            true
        }

        fn is_enabled(&self) -> Result<bool, String> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
                Ok(k) => k,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
                Err(e) => return Err(e.to_string()),
            };
            match key.get_value::<String, _>(RUN_VALUE_NAME) {
                // Enabled only if it points at this executable (it may have been moved).
                Ok(v) => Ok(command()
                    .map(|c| c.eq_ignore_ascii_case(&v))
                    .unwrap_or(false)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(e.to_string()),
            }
        }

        fn set_enabled(&self, enabled: bool) -> Result<(), String> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (key, _) = hkcu
                .create_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
                .map_err(|e| e.to_string())?;
            if enabled {
                key.set_value(RUN_VALUE_NAME, &command()?)
                    .map_err(|e| e.to_string())
            } else {
                match key.delete_value(RUN_VALUE_NAME) {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(e.to_string()),
                }
            }
        }
    }
}
