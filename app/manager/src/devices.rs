use deskcat_core::Settings;
use std::{collections::BTreeMap, path::Path};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: Uuid,
    pub name: String,
}

#[derive(Default)]
pub struct Devices {
    pub saved: BTreeMap<Uuid, String>,
    pub nearby: BTreeMap<Uuid, String>,
    pub selected: Option<Uuid>,
    pub connection: Option<(Uuid, Settings)>,
}

impl Devices {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let mut devices = Self::default();
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(devices),
            Err(e) => return Err(e.into()),
        };
        for line in text.lines() {
            let (id, name) = line
                .split_once('\t')
                .ok_or_else(|| anyhow::anyhow!("기기 목록 형식 오류"))?;
            devices.saved.insert(id.parse()?, name.into());
        }
        Ok(devices)
    }
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text: String = self
            .saved
            .iter()
            .map(|(id, name)| format!("{id}\t{}\n", name.replace(['\t', '\n', '\r'], " ")))
            .collect();
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
    pub fn select(&mut self, id: Uuid) {
        self.selected = Some(id);
        self.connection = None;
    }
    pub fn connected(&mut self, device: Device, settings: Settings) {
        if self.selected != Some(device.id) {
            return;
        }
        self.saved.insert(device.id, device.name);
        self.connection = Some((device.id, settings));
    }
    pub fn forget(&mut self, id: Uuid) {
        self.saved.remove(&id);
        if self.selected == Some(id) {
            self.connection = None;
            self.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_name_devices_survive_restart_and_forget_independently() {
        let mut d = Devices::default();
        for id in [Uuid::from_u128(1), Uuid::from_u128(2)] {
            d.select(id);
            d.connected(
                Device {
                    id,
                    name: "DeskCat".into(),
                },
                Settings::default(),
            );
        }
        let path = std::env::temp_dir().join(format!("deskcat-test-{}", std::process::id()));
        d.save(&path).unwrap();
        let mut loaded = Devices::load(&path).unwrap();
        assert_eq!(loaded.saved.len(), 2);
        assert!(loaded.connection.is_none());
        loaded.forget(Uuid::from_u128(1));
        loaded.save(&path).unwrap();
        assert_eq!(
            Devices::load(&path)
                .unwrap()
                .saved
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            [Uuid::from_u128(2)]
        );
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn selecting_a_different_device_prevents_stale_control_and_false_pairing() {
        let mut d = Devices::default();
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        d.select(a);
        d.connected(
            Device {
                id: a,
                name: "A".into(),
            },
            Settings::default(),
        );
        assert_eq!(d.connection.unwrap().0, a);
        d.select(b);
        assert!(d.connection.is_none());
        assert!(!d.saved.contains_key(&b));
        d.connected(
            Device {
                id: a,
                name: "A".into(),
            },
            Settings::default(),
        );
        assert!(d.connection.is_none());
    }
}
