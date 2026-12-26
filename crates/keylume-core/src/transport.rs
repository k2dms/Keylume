//! HID transport for Sinowealth 258a:0049 keyboards and catalog-only families.
//!
//! Writable boards expose vendor-page (`0xFF00`) collections. Keylume probes those
//! collections, then confirms the report 5/6 handshake and a `06 83 b6` state frame
//! before any lighting write. Other known VID/PID pairs are listed as recognized
//! but unsupported and are never opened for writes.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::thread::sleep;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use crate::catalog::{
    self, default_layout_id, family_name, is_writable_family, layout_choices_for, protocol_family,
    usb_support, SCAN_IDS,
};
use crate::error::CoreError;
use crate::model::{ApplyResult, DetectedDevice, DeviceSnapshot, Lighting, Rgb, SupportTier};
use crate::protocol::*;

const VENDOR_PAGE: u16 = 0xFF00;
const SEND_ATTEMPTS: u32 = 4;
const RETRY_DELAY: Duration = Duration::from_millis(40);
const DATA_PROBE_ROUNDS: u32 = 6;
const DATA_PROBE_DELAY: Duration = Duration::from_millis(250);

fn hid_error(error: hidapi::HidError) -> CoreError {
    CoreError::Hid(error.to_string())
}

fn open_path(api: &HidApi, path: &str) -> Result<HidDevice, CoreError> {
    let path = CString::new(path).map_err(|e| CoreError::Hid(e.to_string()))?;
    api.open_path(path.as_c_str()).map_err(hid_error)
}

fn send_frame(device: &HidDevice, frame: &[u8]) -> Result<(), CoreError> {
    assert_safe_write(frame)?;
    let mut last = String::new();
    for attempt in 0..SEND_ATTEMPTS {
        match device.send_feature_report(frame) {
            Ok(_) => return Ok(()),
            Err(error) => {
                last = error.to_string();
                if attempt + 1 < SEND_ATTEMPTS {
                    sleep(RETRY_DELAY);
                }
            }
        }
    }
    Err(CoreError::Hid(last))
}

fn get_frame(device: &HidDevice, buffer: &mut [u8]) -> Result<usize, CoreError> {
    let mut last = String::new();
    for attempt in 0..SEND_ATTEMPTS {
        match device.get_feature_report(buffer) {
            Ok(n) => return Ok(n),
            Err(error) => {
                last = error.to_string();
                if attempt + 1 < SEND_ATTEMPTS {
                    sleep(RETRY_DELAY);
                }
            }
        }
    }
    Err(CoreError::Hid(last))
}

/// A HID path looks like
/// `\\?\hid#vid_258a&pid_0049&mi_01&col05#8&d166938&0&0005#{guid}`.
/// Everything before the trailing `&000N` (the collection index) identifies the device.
pub fn instance_key(vid: u16, pid: u16, path: &str) -> String {
    let mut parts = path.split('#');
    let _ = parts.next();
    let _ = parts.next();
    let instance = parts.next().unwrap_or(path);
    let instance = instance.rsplit_once('&').map(|(head, _)| head).unwrap_or(instance);
    format!("{vid:04x}:{pid:04x}/{instance}")
}

pub fn refuse_unwritable(vid: u16, pid: u16) -> Result<(), CoreError> {
    if is_writable_family(vid, pid) {
        Ok(())
    } else {
        Err(CoreError::Unsupported(format!(
            "клавиатура {vid:04x}:{pid:04x} распознана, но запись для этого семейства закрыта"
        )))
    }
}

fn parse_key(key: &str) -> Option<(u16, u16)> {
    let (ids, _) = key.split_once('/')?;
    let (vid, pid) = ids.split_once(':')?;
    Some((u16::from_str_radix(vid, 16).ok()?, u16::from_str_radix(pid, 16).ok()?))
}

#[derive(Clone)]
struct HidIface {
    key: String,
    path: String,
    product: String,
    vid: u16,
    pid: u16,
    vendor_page: bool,
}

fn scan_interfaces(api: &HidApi) -> Vec<HidIface> {
    api.device_list()
        .filter(|info| SCAN_IDS.iter().any(|&(vid, pid)| info.vendor_id() == vid && info.product_id() == pid))
        .map(|info| {
            let path = info.path().to_string_lossy().into_owned();
            let vid = info.vendor_id();
            let pid = info.product_id();
            HidIface {
                key: instance_key(vid, pid, &path),
                path,
                product: info.product_string().unwrap_or("Gaming Keyboard").to_string(),
                vid,
                pid,
                vendor_page: info.usage_page() == VENDOR_PAGE,
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
struct Channels {
    cmd: String,
    data: String,
}

fn locate_channels(api: &HidApi, key: &str) -> Option<Channels> {
    let devices: Vec<HidIface> = scan_interfaces(api)
        .into_iter()
        .filter(|d| d.key == key && d.vendor_page)
        .collect();
    if devices.is_empty() {
        return None;
    }

    let mut cmd: Option<String> = None;
    for device in &devices {
        let Ok(handle) = open_path(api, &device.path) else {
            continue;
        };
        let mut answered = false;
        for _ in 0..2 {
            let mut buffer = [0u8; 8];
            buffer[0] = 0x05;
            if let Ok(n) = handle.get_feature_report(&mut buffer) {
                if n >= 2 && buffer[0] == 0x05 {
                    answered = true;
                    break;
                }
            }
            sleep(Duration::from_millis(30));
        }
        if answered {
            cmd = Some(device.path.clone());
            break;
        }
    }
    let cmd = cmd?;

    let others: Vec<&HidIface> = devices.iter().filter(|d| d.path != cmd).collect();
    for round in 0..DATA_PROBE_ROUNDS {
        for device in &others {
            let Ok(handle) = open_path(api, &device.path) else {
                continue;
            };
            let mut buffer = vec![0u8; FRAME_LEN];
            buffer[0] = 0x06;
            if let Ok(n) = handle.get_feature_report(&mut buffer) {
                if n >= 2 && buffer[0] == 0x06 {
                    return Some(Channels {
                        cmd,
                        data: device.path.clone(),
                    });
                }
            }
        }
        if round + 1 < DATA_PROBE_ROUNDS {
            sleep(DATA_PROBE_DELAY);
        }
    }
    None
}

fn detected(
    key: String,
    vid: u16,
    pid: u16,
    product: String,
    support: SupportTier,
    writable: bool,
    layout_id: String,
) -> DetectedDevice {
    let family = family_name(vid, pid);
    let choices = layout_choices_for(vid, pid);
    let needs_layout_choice = writable && choices.len() > 1;
    DetectedDevice {
        key,
        vid,
        pid,
        product,
        family: if vid == catalog::VID_SINOWEALTH {
            format!("Sinowealth {family}")
        } else {
            family.clone()
        },
        display_name: if writable {
            format!("Клавиатура {family}")
        } else {
            format!("Клавиатура {family} (только список)")
        },
        layout_id,
        verified_profile: if writable {
            "258a:0049".to_string()
        } else {
            family.clone()
        },
        support,
        layout_choices: choices,
        needs_layout_choice,
        protocol_family: protocol_family(vid, pid).to_string(),
        writable,
        catalog_id: {
            let matches = catalog::match_usb(vid, pid);
            if matches.len() == 1 {
                Some(matches[0].id.to_string())
            } else {
                None
            }
        },
        model: None,
    }
}

fn handshake_0049(api: &HidApi, key: &str) -> bool {
    let Ok(mut keyboard) = Keyboard::open_with_api(api, key) else {
        return false;
    };
    keyboard.read().is_ok()
}

/// Lists connected keyboards. Writable 258a:0049 boards come first.
///
/// A composite keyboard exposes several HID interfaces with different instance IDs.
/// Writable detection therefore groups only vendor-page collections; leftover
/// boot/keyboard interfaces of the same board are not reported as a second device.
pub fn scan() -> Result<Vec<DetectedDevice>, CoreError> {
    let api = HidApi::new().map_err(hid_error)?;
    let interfaces = scan_interfaces(&api);

    let mut order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, HidIface> = BTreeMap::new();
    for device in interfaces.iter().filter(|d| is_writable_family(d.vid, d.pid) && d.vendor_page) {
        if !groups.contains_key(&device.key) {
            order.push(device.key.clone());
            groups.insert(device.key.clone(), device.clone());
        }
    }

    let mut writable = Vec::new();
    let mut catalog_only = Vec::new();
    for key in order {
        let info = groups.get(&key).expect("grouped");
        let handshake_ok = locate_channels(&api, &key).is_some() && handshake_0049(&api, &key);
        let device = detected(
            key,
            info.vid,
            info.pid,
            info.product.clone(),
            if handshake_ok {
                usb_support(info.vid, info.pid)
            } else {
                SupportTier::Cataloged
            },
            handshake_ok,
            if handshake_ok {
                default_layout_id(info.vid, info.pid)
            } else {
                String::new()
            },
        );
        if handshake_ok {
            writable.push(device);
        } else {
            catalog_only.push(device);
        }
    }

    if writable.is_empty() && catalog_only.is_empty() {
        if let Some(info) = interfaces.iter().find(|d| is_writable_family(d.vid, d.pid)) {
            catalog_only.push(detected(
                format!("{:04x}:{:04x}/seen", info.vid, info.pid),
                info.vid,
                info.pid,
                info.product.clone(),
                SupportTier::Cataloged,
                false,
                String::new(),
            ));
        }
    }

    let mut seen_catalog = BTreeMap::new();
    for device in interfaces.iter().filter(|d| !is_writable_family(d.vid, d.pid)) {
        let family_key = format!("{:04x}:{:04x}", device.vid, device.pid);
        if seen_catalog.insert(family_key.clone(), ()).is_none() {
            catalog_only.push(detected(
                format!("{family_key}/{}", device.key.split_once('/').map(|(_, rest)| rest).unwrap_or("seen")),
                device.vid,
                device.pid,
                device.product.clone(),
                SupportTier::Cataloged,
                false,
                default_layout_id(device.vid, device.pid),
            ));
        }
    }

    writable.append(&mut catalog_only);
    Ok(writable)
}

/// An open keyboard session: password already accepted, both collections ready.
pub struct Keyboard {
    key: String,
    cmd: HidDevice,
    data: HidDevice,
}

impl Keyboard {
    /// Opens the keyboard identified by [`DetectedDevice::key`] and unlocks it.
    pub fn open(key: &str) -> Result<Self, CoreError> {
        let (vid, pid) = parse_key(key).ok_or(CoreError::NotFound)?;
        refuse_unwritable(vid, pid)?;
        let api = HidApi::new().map_err(hid_error)?;
        Self::open_with_api(&api, key)
    }

    fn open_with_api(api: &HidApi, key: &str) -> Result<Self, CoreError> {
        let (vid, pid) = parse_key(key).ok_or(CoreError::NotFound)?;
        refuse_unwritable(vid, pid)?;
        let channels = locate_channels(api, key).ok_or(CoreError::NotFound)?;
        let cmd = open_path(api, &channels.cmd)?;
        let data = open_path(api, &channels.data)?;
        let mut keyboard = Self {
            key: key.to_string(),
            cmd,
            data,
        };
        keyboard.unlock()?;
        Ok(keyboard)
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    fn unlock(&mut self) -> Result<(), CoreError> {
        send_frame(&self.cmd, &PASSWORD_FRAME)?;
        sleep(Duration::from_millis(30));
        let mut buffer = [0u8; 8];
        buffer[0] = 0x05;
        let n = get_frame(&self.cmd, &mut buffer)?;
        if n < 2 || buffer[0] != 0x05 {
            return Err(CoreError::Protocol("клавиатура не подтвердила пароль".into()));
        }
        Ok(())
    }

    fn read_state_raw(&mut self) -> Result<Vec<u8>, CoreError> {
        send_frame(&self.cmd, &HANDSHAKE_FRAME)?;
        sleep(Duration::from_millis(40));
        let mut buffer = vec![0u8; FRAME_LEN];
        buffer[0] = 0x06;
        let n = get_frame(&self.data, &mut buffer).map_err(|e| CoreError::StateRead(e.to_string()))?;
        if n < MIN_STATE_LEN || buffer[0] != 0x06 || buffer[1] != 0x83 || buffer[2] != 0xB6 {
            return Err(CoreError::Protocol(format!(
                "ответ {n} байт не является кадром b6; запись шаблона K500-B94 запрещена"
            )));
        }
        buffer[n..].fill(0);
        Ok(buffer)
    }

    pub fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        let raw = self.read_state_raw()?;
        let snapshot = parse_state(&raw)?;
        Ok((raw, snapshot))
    }

    pub fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        let mut lighting = lighting.clone();
        lighting.sanitize();
        let state = self.read_state_raw()?;
        self.write_lighting(&state, &lighting)
    }

    fn write_lighting(&mut self, state: &[u8], lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        if !is_state_frame(state) {
            return Err(CoreError::Protocol(
                "клавиатура ответила не в формате b6/b8/d4; запись шаблона K500-B94 запрещена".into(),
            ));
        }
        let profile = build_profile(lighting.color);
        let commit = build_commit(state, lighting)?;
        let settings = build_settings();
        if !is_family_frame(&profile) || !is_family_frame(&settings) || !is_family_frame(&commit) {
            return Err(CoreError::Protocol(
                "подготовленный блок не относится к семейству b6/b8/d4".into(),
            ));
        }

        send_frame(&self.data, &profile)?;
        sleep(Duration::from_millis(60));

        send_frame(&self.cmd, &SETTINGS_CMD_FRAME)?;
        sleep(Duration::from_millis(40));
        let mut settings_read = vec![0u8; FRAME_LEN];
        settings_read[0] = 0x06;
        let _ = self.data.get_feature_report(&mut settings_read);
        sleep(Duration::from_millis(20));
        send_frame(&self.data, &settings)?;
        sleep(Duration::from_millis(60));

        send_frame(&self.data, &commit)?;
        sleep(Duration::from_millis(150));

        let after = self.read_state_raw()?;
        let snapshot = parse_state(&after)?;
        Ok(ApplyResult {
            verified: matches_lighting(&after, lighting),
            state: snapshot,
        })
    }

    pub fn restore(&mut self, original_state: &[u8]) -> Result<ApplyResult, CoreError> {
        if !is_state_frame(original_state) {
            return Err(CoreError::Protocol(
                "сохранённое состояние не является кадром b6; восстановление запрещено".into(),
            ));
        }
        let commit = build_restore_commit(original_state)?;
        let expected = parse_state(original_state)?;

        send_frame(&self.data, &build_profile(Rgb::RED))?;
        sleep(Duration::from_millis(60));
        send_frame(&self.data, &commit)?;
        sleep(Duration::from_millis(150));

        let after = self.read_state_raw()?;
        let snapshot = parse_state(&after)?;
        Ok(ApplyResult {
            verified: snapshot.mode == expected.mode && snapshot.game == expected.game,
            state: snapshot,
        })
    }
}

/// First writable keyboard from a scan, used by the CLI when `--key` is omitted.
pub fn first_writable_key() -> Result<String, CoreError> {
    let devices = scan()?;
    devices
        .into_iter()
        .find(|device| device.writable)
        .map(|device| device.key)
        .ok_or(CoreError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_key_groups_collections_of_one_keyboard() {
        let a = r"\\?\hid#vid_258a&pid_0049&mi_01&col04#8&d166938&0&0004#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let b = r"\\?\hid#vid_258a&pid_0049&mi_01&col05#8&d166938&0&0005#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(instance_key(0x258A, 0x0049, a), "258a:0049/8&d166938&0");
        assert_eq!(instance_key(0x258A, 0x0049, a), instance_key(0x258A, 0x0049, b));
    }

    #[test]
    fn parse_key_reads_vid_pid() {
        assert_eq!(parse_key("258a:0049/8&d166938&0"), Some((0x258A, 0x0049)));
        assert_eq!(parse_key("258a:010c/abc"), Some((0x258A, 0x010C)));
        assert!(parse_key("broken").is_none());
    }

    #[test]
    fn catalog_only_open_is_refused_without_hardware() {
        let err = refuse_unwritable(0x258A, 0x010C).unwrap_err();
        assert!(err.to_string().contains("закрыта"));
        assert!(refuse_unwritable(0x05AC, 0x024F).is_err());
        assert!(refuse_unwritable(0x3151, 0x4015).is_err());
        assert!(refuse_unwritable(0x2E3C, 0xC365).is_err());
        assert!(refuse_unwritable(0x258A, 0x0049).is_ok());
    }
}
