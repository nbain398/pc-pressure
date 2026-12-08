//! User preferences, saved between runs.
//!
//! The desktop app keeps them in a small text file next to the exe, so it never writes
//! anywhere else on the PC. The web version keeps them in the browser's local storage.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub skip_intro: bool,
}

impl Settings {
    pub fn load() -> Self {
        storage::read().map_or_else(Self::default, |text| Self::parse(&text))
    }

    pub fn save(self) {
        if let Err(e) = storage::write(&self.to_text()) {
            log::warn!("Could not save settings: {e}");
        }
    }

    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=')
                && key.trim() == "skip_intro"
            {
                settings.skip_intro = value.trim() == "true";
            }
        }
        settings
    }

    fn to_text(self) -> String {
        format!("skip_intro = {}\n", self.skip_intro)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    use std::path::PathBuf;

    const FILE_NAME: &str = "pc-pressure-settings.txt";

    fn path() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join(FILE_NAME))
    }

    pub fn read() -> Option<String> {
        std::fs::read_to_string(path()?).ok()
    }

    pub fn write(text: &str) -> Result<(), String> {
        let path = path().ok_or("could not find the app's folder")?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
mod storage {
    const KEY: &str = "pc-pressure-settings";

    fn local_storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read() -> Option<String> {
        local_storage()?.get_item(KEY).ok()?
    }

    pub fn write(text: &str) -> Result<(), String> {
        local_storage()
            .ok_or("browser storage is unavailable")?
            .set_item(KEY, text)
            .map_err(|_| "browser refused to save".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_text() {
        let settings = Settings { skip_intro: true };
        assert_eq!(Settings::parse(&settings.to_text()), settings);
    }

    #[test]
    fn ignores_unknown_and_broken_lines() {
        let parsed = Settings::parse("volume = 3\nnonsense\nskip_intro=true\n");
        assert!(parsed.skip_intro);
        assert_eq!(Settings::parse(""), Settings::default());
    }
}
