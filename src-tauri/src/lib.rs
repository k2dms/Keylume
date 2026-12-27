//! Tauri shell for Keylume: exposes the catalog, device state, lighting writes and profiles
//! to the web view. All HID work happens in `keylume-core`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use keylume_core::catalog::{self, CatalogSnapshot};
use keylume_core::driver;
use keylume_core::model::{ApplyResult, DetectedDevice, DeviceSnapshot, Lighting};
use keylume_core::store::Profiles;
use keylume_core::transport;
use tauri::{Manager, State};

type Shared = Arc<AppState>;

#[derive(Default)]
struct AppState {
    /// Held for a whole keyboard operation: some protocols need several packets in a row.
    device: Mutex<()>,
    store_path: PathBuf,
    /// Raw state of each keyboard read before Keylume's first write, for the restore action.
    original: Mutex<HashMap<String, Vec<u8>>>,
    /// Preview layout chosen by the UI for a connected board.
    layouts: Mutex<HashMap<String, String>>,
}

impl AppState {
    fn remember_original(&self, key: &str, raw: &[u8]) {
        let mut slot = self.original.lock().unwrap_or_else(|e| e.into_inner());
        slot.entry(key.to_string()).or_insert_with(|| raw.to_vec());
    }

    fn original_for(&self, key: &str) -> Option<Vec<u8>> {
        let slot = self.original.lock().unwrap_or_else(|e| e.into_inner());
        slot.get(key).cloned()
    }

    fn remember_layout(&self, key: &str, layout_id: &str) {
        let mut slot = self.layouts.lock().unwrap_or_else(|e| e.into_inner());
        slot.insert(key.to_string(), layout_id.to_string());
    }

    /// Drops what belongs to unplugged keyboards. The key is a USB port, so the model chosen for a
    /// keyboard that cannot name itself is asked again after every search, except on 258a:0049,
    /// where the choice does not change the effect numbers.
    fn forget_absent(&self, found: &[DetectedDevice]) {
        let connected = |key: &str| found.iter().find(|d| d.key == key);
        let mut original = self.original.lock().unwrap_or_else(|e| e.into_inner());
        original.retain(|key, _| connected(key).is_some());
        let mut layouts = self.layouts.lock().unwrap_or_else(|e| e.into_inner());
        layouts.retain(|key, _| {
            connected(key).is_some_and(|d| d.protocol_family == driver::SPEC_0049.family)
        });
    }

    fn layout_for(&self, key: &str) -> Option<String> {
        let slot = self.layouts.lock().unwrap_or_else(|e| e.into_inner());
        slot.get(key).cloned()
    }
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

/// Runs a keyboard operation on a worker thread, one at a time.
async fn with_device<T: Send + 'static>(
    state: &State<'_, Shared>,
    work: impl FnOnce(&AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let state = Shared::clone(state);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = state.device.lock().unwrap_or_else(|e| e.into_inner());
        work(&state)
    })
    .await
    .map_err(text)?
}

fn apply_saved_layout(state: &AppState, device: &mut DetectedDevice) {
    if !driver::uses_saved_layout(device) {
        return;
    }
    if let Some(chosen) = state.layout_for(&device.key) {
        if device.layout_choices.iter().any(|id| id == &chosen) || catalog::layout(&chosen).is_some() {
            device.layout_id = chosen;
            device.needs_layout_choice = false;
        }
    }
}

#[tauri::command]
fn get_catalog() -> CatalogSnapshot {
    catalog::snapshot()
}

/// Lists connected keyboards.
#[tauri::command]
async fn scan_devices(state: State<'_, Shared>) -> Result<Vec<DetectedDevice>, String> {
    with_device(&state, |state| {
        let mut found = transport::scan().map_err(text)?;
        state.forget_absent(&found);
        for device in &mut found {
            apply_saved_layout(state, device);
        }
        Ok(found)
    })
    .await
}

#[tauri::command]
async fn read_state(state: State<'_, Shared>, key: String) -> Result<DeviceSnapshot, String> {
    with_device(&state, move |state| {
        let mut keyboard = transport::open(&key).map_err(text)?;
        let (raw, snapshot) = keyboard.read().map_err(text)?;
        state.remember_original(&key, &raw);
        Ok(snapshot)
    })
    .await
}

#[tauri::command]
async fn apply_lighting(
    state: State<'_, Shared>,
    key: String,
    lighting: Lighting,
    layout_id: Option<String>,
) -> Result<ApplyResult, String> {
    with_device(&state, move |state| {
        apply_blocking(state, &key, &lighting, layout_id)
    })
    .await
}

fn apply_blocking(
    state: &AppState,
    key: &str,
    lighting: &Lighting,
    layout_id: Option<String>,
) -> Result<ApplyResult, String> {
    if let Some(layout_id) = layout_id.as_deref() {
        driver::validate_layout_choice(key, layout_id).map_err(text)?;
    }
    let mut keyboard = transport::open(key).map_err(text)?;
    let asks_layout = driver::key_uses_saved_layout(key) && keyboard.identified_model().is_none();
    let effective_layout = match layout_id {
        Some(layout_id) => {
            driver::validate_session_layout(keyboard.as_ref(), &layout_id).map_err(text)?;
            if asks_layout {
                state.remember_layout(key, &layout_id);
            }
            Some(layout_id)
        }
        None if asks_layout => state.layout_for(key).filter(|id| !id.is_empty()),
        None => None,
    };
    if let Some(layout_id) = effective_layout.as_deref() {
        driver::validate_layout_choice(key, layout_id).map_err(text)?;
    }
    // Without the original state the restore action would return Keylume's own settings.
    if state.original_for(key).is_none() {
        let (raw, _) = keyboard.read().map_err(text)?;
        state.remember_original(key, &raw);
    }
    keyboard
        .apply_with_layout(lighting, effective_layout.as_deref())
        .map_err(text)
}

#[tauri::command]
async fn restore_original(state: State<'_, Shared>, key: String) -> Result<ApplyResult, String> {
    with_device(&state, move |state| {
        let raw = state
            .original_for(&key)
            .ok_or_else(|| "исходное состояние ещё не прочитано".to_string())?;
        let mut keyboard = transport::open(&key).map_err(text)?;
        keyboard.restore(&raw).map_err(text)
    })
    .await
}

/// Stores the preview layout chosen for a connected keyboard. Does not write to HID.
#[tauri::command]
fn select_layout(
    state: State<'_, Shared>,
    key: String,
    layout_id: String,
) -> Result<String, String> {
    if layout_id.is_empty() {
        state.remember_layout(&key, "");
        return Ok(layout_id);
    }
    driver::validate_layout_choice(&key, &layout_id).map_err(text)?;
    state.remember_layout(&key, &layout_id);
    Ok(layout_id)
}

#[tauri::command]
fn load_profiles(state: State<'_, Shared>) -> Profiles {
    Profiles::load(&state.store_path)
}

#[tauri::command]
fn save_profile(
    state: State<'_, Shared>,
    slot: usize,
    lighting: Option<Lighting>,
) -> Result<Profiles, String> {
    let mut profiles = Profiles::load(&state.store_path);
    profiles.set(slot, lighting).map_err(text)?;
    profiles.save(&state.store_path).map_err(text)?;
    Ok(profiles)
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let store_path = app
                .path()
                .app_config_dir()
                .map(|dir| dir.join("profiles.json"))
                .unwrap_or_else(|_| PathBuf::from("keylume-profiles.json"));
            app.manage(Shared::new(AppState {
                store_path,
                ..AppState::default()
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_catalog,
            scan_devices,
            read_state,
            apply_lighting,
            restore_original,
            select_layout,
            load_profiles,
            save_profile
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить Keylume");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(key: &str, family: &str) -> DetectedDevice {
        serde_json::from_value(serde_json::json!({
            "key": key, "vid": 1, "pid": 1, "product": "", "family": "", "displayName": "",
            "layoutId": "", "verifiedProfile": "", "support": "experimental",
            "needsLayoutChoice": true, "layoutChoices": [], "protocolFamily": family,
            "writable": true
        }))
        .unwrap()
    }

    #[test]
    fn a_new_search_forgets_unplugged_and_ambiguous_keyboards() {
        let state = AppState::default();
        for key in ["common", "white", "gone"] {
            state.remember_original(key, &[1]);
            state.remember_layout(key, "layout");
        }
        state.forget_absent(&[
            device("common", driver::SPEC_0049.family),
            device("white", driver::SPEC_002A.family),
        ]);
        assert!(state.original_for("common").is_some() && state.original_for("white").is_some());
        assert!(state.original_for("gone").is_none());
        assert!(state.layout_for("common").is_some());
        assert!(state.layout_for("white").is_none() && state.layout_for("gone").is_none());
    }
}
