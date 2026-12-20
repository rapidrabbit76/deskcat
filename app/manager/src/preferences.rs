use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub version: u8,
    pub language: String,
    pub step: u8,
    pub theme: u8,
    pub resident: bool,
    pub hidden: bool,
    pub connect: bool,
    pub retry: bool,
    pub last: Option<String>,
    pub presets: BTreeMap<String, [u8; 10]>,
    pub integrations: [u32; 7],
    pub rhythm: bool,
    pub music_first: bool,
    pub events: [[bool; 6]; 3],
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            language: "system".into(),
            step: 0,
            theme: 0,
            resident: true,
            hidden: false,
            connect: false,
            retry: true,
            last: None,
            presets: BTreeMap::new(),
            integrations: [0, 0, 60, 80, 1, 1, 1],
            rhythm: false,
            music_first: true,
            events: [[true; 6]; 3],
        }
    }
}
impl Preferences {
    pub fn load(dir: &Path, existing: bool) -> io::Result<Self> {
        let bad = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "settings.json / integrations.txt",
            )
        };
        let mut p = match fs::read(dir.join("settings.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| bad())?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut p = Self::default();
                match fs::read_to_string(dir.join("integrations.txt")) {
                    Ok(text) => {
                        let values = text
                            .split_whitespace()
                            .map(str::parse::<u32>)
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(|_| bad())?;
                        p.integrations = values.try_into().map_err(|_| bad())?;
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
                if existing {
                    p.step = 6;
                }
                p
            }
            Err(e) => return Err(e),
        };
        if p.version != 1
            || p.step > 6
            || p.theme > 2
            || !matches!(
                p.language.as_str(),
                "system" | "ko" | "ja" | "en" | "zh-Hans" | "zh-Hant"
            )
            || !matches!(
                p.integrations,
                [0..=1, 0..=1, 10..=100, 10..=100, 0..=1, 0..=1, 0..=1]
            )
            || p.presets
                .values()
                .any(|b| deskcat_core::Settings::decode(b).is_none())
        {
            return Err(bad());
        }
        p.hidden &= p.resident;
        Ok(p)
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("settings-{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, dir.join("settings.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_once_and_leave_bad_data_intact() {
        let dir = std::env::temp_dir().join(format!("deskcat-prefs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("integrations.txt"), "1 0 30 60 1 0 1").unwrap();
        let mut p = Preferences::load(&dir, true).unwrap();
        assert_eq!(p.step, 6);
        assert_eq!(p.integrations, [1, 0, 30, 60, 1, 0, 1]);
        p.language = "ja".into();
        p.step = 3;
        p.presets
            .insert("a".into(), deskcat_core::Settings::default().bytes());
        p.save(&dir).unwrap();
        let loaded = Preferences::load(&dir, true).unwrap();
        assert_eq!(loaded.language, "ja");
        assert_eq!(loaded.step, 3);
        assert!(!loaded.presets.contains_key("b"));
        fs::write(dir.join("settings.json"), "broken").unwrap();
        assert!(Preferences::load(&dir, true).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("settings.json")).unwrap(),
            "broken"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
