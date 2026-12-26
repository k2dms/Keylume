//! Tauri shell for Keylume: exposes the catalog, device state, lighting writes and profiles
//! to the web view. All HID work happens in `keylume-core`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use keylume_core::catalog::{self, CatalogSnapshot};
use keylume_core::driver;
use keylume_core::model::{ApplyResult, DetectedDevice, DeviceSnapshot, Lighting};
use keylume_core::store::Profiles;
use keylume_core::transport;
use tauri::{Manager, State};

struct AppState {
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

    fn layout_for(&self, key: &str) -> Option<String> {
        let slot = self.layouts.lock().unwrap_or_else(|e| e.into_inner());
        slot.get(key).cloned()
    }
}

fn text(error: impl ToString) -> String {
    error.to_string()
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

/// Lists connected keyboards. HID probing sleeps, so it runs on a worker thread.
#[tauri::command]
async fn scan_devices(state: State<'_, AppState>) -> Result<Vec<DetectedDevice>, String> {
    let mut found = tauri::async_runtime::spawn_blocking(|| transport::scan().map_err(text))
        .await
        .map_err(text)??;
    for device in &mut found {
        apply_saved_layout(&state, device);
    }
    Ok(found)
}

#[tauri::command]
async fn read_state(state: State<'_, AppState>, key: String) -> Result<DeviceSnapshot, String> {
    let mut keyboard = transport::open(&key).map_err(text)?;
    let (raw, snapshot) = keyboard.read().map_err(text)?;
    state.remember_original(&key, &raw);
    Ok(snapshot)
}

#[tauri::command]
async fn apply_lighting(
    state: State<'_, AppState>,
    key: String,
    lighting: Lighting,
    layout_id: Option<String>,
) -> Result<ApplyResult, String> {
    if let Some(layout_id) = layout_id.as_deref() {
        driver::validate_layout_choice(&key, layout_id).map_err(text)?;
    }
    let mut keyboard = transport::open(&key).map_err(text)?;
    let mut effective_layout = layout_id.clone();
    if let Some(layout_id) = layout_id.as_deref() {
        driver::validate_session_layout(keyboard.as_ref(), layout_id).map_err(text)?;
        if driver::key_uses_saved_layout(&key) && keyboard.identified_model().is_none() {
            state.remember_layout(&key, layout_id);
        }
    } else if driver::key_uses_saved_layout(&key) && keyboard.identified_model().is_none() {
        effective_layout = state.layout_for(&key).filter(|id| !id.is_empty());
    }
    if let Some(layout_id) = effective_layout.as_deref() {
        driver::validate_layout_choice(&key, layout_id).map_err(text)?;
    }
    if state.original_for(&key).is_none() {
        if let Ok((raw, _)) = keyboard.read() {
            state.remember_original(&key, &raw);
        }
    }
    keyboard
        .apply_with_layout(&lighting, effective_layout.as_deref())
        .map_err(text)
}

#[tauri::command]
async fn restore_original(state: State<'_, AppState>, key: String) -> Result<ApplyResult, String> {
    let raw = state
        .original_for(&key)
        .ok_or_else(|| "исходное состояние ещё не прочитано".to_string())?;
    let mut keyboard = transport::open(&key).map_err(text)?;
    keyboard.restore(&raw).map_err(text)
}

/// Stores the preview layout chosen for a connected keyboard. Does not write to HID.
#[tauri::command]
fn select_layout(
    state: State<'_, AppState>,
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
fn load_profiles(state: State<'_, AppState>) -> Profiles {
    Profiles::load(&state.store_path)
}

#[tauri::command]
fn save_profile(
    state: State<'_, AppState>,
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
            app.manage(AppState {
                store_path,
                original: Mutex::new(HashMap::new()),
                layouts: Mutex::new(HashMap::new()),
            });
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
