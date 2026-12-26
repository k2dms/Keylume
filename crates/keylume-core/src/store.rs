//! Local profile storage. The keyboard has no on-board profile slots that this protocol
//! exposes, so Keylume keeps three named slots in a small JSON file.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::model::Lighting;

pub const SLOT_COUNT: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profiles {
    pub slots: [Option<Lighting>; SLOT_COUNT],
}

impl Default for Profiles {
    fn default() -> Self {
        Self {
            slots: [None, None, None],
        }
    }
}

impl Profiles {
    /// Missing or unreadable files fall back to empty slots; saving will recreate the file.
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| CoreError::Store(e.to_string()))?;
            }
        }
        let json = serde_json::to_vec_pretty(self).map_err(|e| CoreError::Store(e.to_string()))?;
        fs::write(path, json).map_err(|e| CoreError::Store(e.to_string()))
    }

    /// Stores (`Some`) or clears (`None`) slot `slot`, numbered 1..=3.
    pub fn set(&mut self, slot: usize, lighting: Option<Lighting>) -> Result<(), CoreError> {
        let index = slot
            .checked_sub(1)
            .filter(|i| *i < SLOT_COUNT)
            .ok_or_else(|| CoreError::Store(format!("слот {slot} вне диапазона 1..={SLOT_COUNT}")))?;
        self.slots[index] = lighting.map(|mut l| {
            l.sanitize();
            l
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rgb;

    fn sample() -> Lighting {
        Lighting {
            mode: 4,
            brightness: 2,
            speed: 2,
            color: Rgb::new(0, 128, 255),
        }
    }

    #[test]
    fn round_trips_through_json() {
        let path = std::env::temp_dir().join(format!("keylume-store-test-{}.json", std::process::id()));
        let mut profiles = Profiles::default();
        profiles.set(2, Some(sample())).unwrap();
        profiles.save(&path).unwrap();
        assert_eq!(Profiles::load(&path), profiles);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn rejects_slots_outside_one_to_three() {
        let mut profiles = Profiles::default();
        assert!(profiles.set(0, Some(sample())).is_err());
        assert!(profiles.set(4, Some(sample())).is_err());
        assert!(profiles.set(3, None).is_ok());
    }

    #[test]
    fn missing_file_is_empty() {
        assert_eq!(Profiles::load(Path::new("definitely/not/here.json")), Profiles::default());
    }
}
