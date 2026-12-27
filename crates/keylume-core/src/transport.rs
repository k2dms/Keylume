//! HID transport and registry of keyboard protocol drivers.
//!
//! Each registered driver selects its own HID collections and opens a
//! [`KeyboardSession`]. Other known VID/PID pairs are listed as recognized
//! but unsupported and are never opened.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::thread::sleep;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use crate::catalog::{
    self, default_layout_id, family_name, is_writable_family, layout_choices_for, protocol_family,
    SCAN_IDS,
};
use crate::driver::{KeyboardSession, LayoutPolicy, ProtocolSpec, SPEC_0049, SPEC_010C};
use crate::error::CoreError;
use crate::model::{ApplyResult, DetectedDevice, DeviceSnapshot, Lighting, Rgb, SupportTier};
use crate::protocol::*;
use crate::protocol_010c::{FeatureIo, Session010c};
use crate::transport_wired::{
    Driver002a, Driver013b, DriverEvision, DriverKt68, DriverWitmod, DriverYc3121,
};

const VENDOR_PAGE: u16 = 0xFF00;
const SEND_ATTEMPTS: u32 = 4;
const RETRY_DELAY: Duration = Duration::from_millis(40);
const DATA_PROBE_ROUNDS: u32 = 6;
const DATA_PROBE_DELAY: Duration = Duration::from_millis(250);

pub(crate) fn hid_error(error: hidapi::HidError) -> CoreError {
    CoreError::Hid(error.to_string())
}

pub(crate) fn open_path(api: &HidApi, path: &str) -> Result<HidDevice, CoreError> {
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

fn unsupported(vid: u16, pid: u16) -> CoreError {
    CoreError::Unsupported(format!(
        "клавиатура {vid:04x}:{pid:04x} распознана, но запись для этого семейства закрыта"
    ))
}

/// Refuses USB ids that have no registered protocol driver.
pub fn refuse_unwritable(vid: u16, pid: u16) -> Result<(), CoreError> {
    if is_writable_family(vid, pid) {
        Ok(())
    } else {
        Err(unsupported(vid, pid))
    }
}

/// The original [`Keyboard`] implementation only speaks the 258a:0049 protocol.
fn refuse_non_0049(vid: u16, pid: u16) -> Result<(), CoreError> {
    if SPEC_0049.usb_ids.contains(&(vid, pid)) {
        Ok(())
    } else {
        Err(unsupported(vid, pid))
    }
}

fn parse_key(key: &str) -> Option<(u16, u16)> {
    let (ids, _) = key.split_once('/')?;
    let (vid, pid) = ids.split_once(':')?;
    Some((u16::from_str_radix(vid, 16).ok()?, u16::from_str_radix(pid, 16).ok()?))
}

/// One enumerated HID collection.
#[derive(Clone, Debug)]
pub struct HidInterface {
    pub key: String,
    pub path: String,
    pub product: String,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub interface_number: i32,
}

pub(crate) fn scan_interfaces(api: &HidApi) -> Vec<HidInterface> {
    api.device_list()
        .filter(|info| {
            let ids = (info.vendor_id(), info.product_id());
            SCAN_IDS.contains(&ids) || is_writable_family(ids.0, ids.1)
        })
        .map(|info| {
            let path = info.path().to_string_lossy().into_owned();
            let vid = info.vendor_id();
            let pid = info.product_id();
            HidInterface {
                key: instance_key(vid, pid, &path),
                path,
                product: info.product_string().unwrap_or("Gaming Keyboard").to_string(),
                vid,
                pid,
                usage_page: info.usage_page(),
                usage: info.usage(),
                interface_number: info.interface_number(),
            }
        })
        .collect()
}

/// A protocol driver. Register a new implementation in [`DRIVERS`] together with
/// its [`ProtocolSpec`] in [`crate::driver::PROTOCOLS`].
pub trait KeyboardDriver: Sync {
    fn spec(&self) -> &'static ProtocolSpec;

    /// Whether this collection may be used to control the keyboard.
    fn accepts_interface(&self, interface: &HidInterface) -> bool;

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError>;

    /// Opens a keyboard during scanning and checks that its state can be read.
    fn probe(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        let mut session = self.open(api, key)?;
        session.read()?;
        Ok(session)
    }
}

struct Driver0049;
struct Driver010c;

pub static DRIVERS: &[&dyn KeyboardDriver] = &[
    &Driver0049,
    &Driver010c,
    &Driver013b,
    &Driver002a,
    &DriverKt68,
    &DriverWitmod,
    &DriverEvision,
    &DriverYc3121,
];

fn select_driver(
    drivers: &[&dyn KeyboardDriver],
    vid: u16,
    pid: u16,
) -> Result<usize, CoreError> {
    let mut matches = drivers
        .iter()
        .enumerate()
        .filter(|(_, d)| d.spec().usb_ids.contains(&(vid, pid)))
        .map(|(i, _)| i);
    let first = matches.next().ok_or_else(|| unsupported(vid, pid))?;
    if matches.next().is_some() {
        return Err(unsupported(vid, pid));
    }
    Ok(first)
}

impl KeyboardDriver for Driver0049 {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_0049
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        interface.usage_page == VENDOR_PAGE
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        Ok(Box::new(Keyboard::open_with_api(api, key)?))
    }

    fn probe(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        // Preserve the original 0049 scan sequence.
        locate_channels(api, key).ok_or(CoreError::NotFound)?;
        let mut session = self.open(api, key)?;
        session.read()?;
        Ok(session)
    }
}

impl FeatureIo for HidDevice {
    fn send(&mut self, frame: &[u8]) -> Result<(), CoreError> {
        crate::protocol_010c::assert_safe_write(frame)?;
        let mut last = String::new();
        for attempt in 0..3 {
            match self.send_feature_report(frame) {
                Ok(_) => return Ok(()),
                Err(error) => {
                    last = error.to_string();
                    if attempt + 1 < 3 {
                        sleep(Duration::from_millis(70));
                    }
                }
            }
        }
        Err(CoreError::Hid(last))
    }

    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError> {
        self.get_feature_report(buffer).map_err(hid_error)
    }

    fn wait(&mut self, duration: Duration) {
        sleep(duration);
    }
}

impl KeyboardDriver for Driver010c {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_010C
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        interface.usage_page == VENDOR_PAGE && interface.usage == 1
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        let (vid, pid) = parse_key(key).ok_or(CoreError::NotFound)?;
        if !self.spec().usb_ids.contains(&(vid, pid)) {
            return Err(unsupported(vid, pid));
        }
        let mut last = CoreError::NotFound;
        for interface in scan_interfaces(api)
            .into_iter()
            .filter(|d| d.key == key && d.vid == vid && d.pid == pid && self.accepts_interface(d))
        {
            let result = open_path(api, &interface.path)
                .and_then(|handle| Session010c::connect(key.to_string(), handle));
            match result {
                Ok(session) => return Ok(Box::new(session)),
                Err(error) => last = error,
            }
        }
        Err(last)
    }
}

#[derive(Debug, Clone)]
struct Channels {
    cmd: String,
    data: String,
}

fn locate_channels(api: &HidApi, key: &str) -> Option<Channels> {
    let devices: Vec<HidInterface> = scan_interfaces(api)
        .into_iter()
        .filter(|d| d.key == key && d.usage_page == VENDOR_PAGE)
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

    // The data collection often ignores GET_FEATURE report 6 until the board has
    // been unlocked and asked for a state block. Probe that path before scanning.
    if let Ok(handle) = open_path(api, &cmd) {
        let _ = handle.send_feature_report(&PASSWORD_FRAME);
        sleep(Duration::from_millis(30));
        let mut ack = [0u8; 8];
        ack[0] = 0x05;
        let _ = handle.get_feature_report(&mut ack);
        let _ = handle.send_feature_report(&HANDSHAKE_FRAME);
        sleep(Duration::from_millis(40));
    }

    let others: Vec<&HidInterface> = devices.iter().filter(|d| d.path != cmd).collect();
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
        verified_profile: family.clone(),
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
        effect_ids: None,
    }
}

/// Lists connected keyboards. Writable boards come first.
///
/// A composite keyboard exposes several HID interfaces with different instance IDs.
/// Writable detection therefore groups only control collections; leftover
/// boot/keyboard interfaces of the same board are not reported as a second device.
pub fn scan() -> Result<Vec<DetectedDevice>, CoreError> {
    let api = HidApi::new().map_err(hid_error)?;
    let interfaces = scan_interfaces(&api);
    Ok(scan_with(&interfaces, DRIVERS, |driver, key| driver.probe(&api, key)))
}

fn scan_with(
    interfaces: &[HidInterface],
    drivers: &[&dyn KeyboardDriver],
    mut probe: impl FnMut(&dyn KeyboardDriver, &str) -> Result<Box<dyn KeyboardSession>, CoreError>,
) -> Vec<DetectedDevice> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, (HidInterface, usize)> = BTreeMap::new();
    for device in interfaces {
        let Ok(index) = select_driver(drivers, device.vid, device.pid) else {
            continue;
        };
        if drivers[index].accepts_interface(device) && !groups.contains_key(&device.key) {
            order.push(device.key.clone());
            groups.insert(device.key.clone(), (device.clone(), index));
        }
    }

    let mut writable = Vec::new();
    let mut catalog_only = Vec::new();
    for key in order {
        let (info, index) = groups.get(&key).expect("grouped");
        let driver = drivers[*index];
        let mut device = detected(
            key.clone(),
            info.vid,
            info.pid,
            info.product.clone(),
            SupportTier::Cataloged,
            false,
            String::new(),
        );
        if let Ok(session) = probe(driver, &key) {
            let mut enabled = true;
            match driver.spec().layouts {
                LayoutPolicy::Choice(_) => {
                    device.layout_id = default_layout_id(info.vid, info.pid);
                    device.layout_choices = layout_choices_for(info.vid, info.pid);
                    device.needs_layout_choice = device.layout_choices.len() > 1;
                    if driver.spec().family == SPEC_0049.family {
                        let model = session
                            .identified_model()
                            .filter(|id| is_identified_lighting_model(id))
                            .and_then(catalog::device_by_id)
                            .filter(|m| {
                                m.vid == Some(info.vid)
                                    && m.pid == Some(info.pid)
                                    && m.support != SupportTier::Cataloged
                            });
                        if let Some(model) = model {
                            if let Some(layout_id) = model.layout_id {
                                device.layout_id = layout_id.to_string();
                                device.layout_choices = vec![layout_id.to_string()];
                                device.needs_layout_choice = false;
                                device.catalog_id = Some(model.id.to_string());
                                device.model = Some(model.model.to_string());
                                device.display_name = format!("{} {}", model.brand, model.model);
                            }
                        }
                    }
                }
                LayoutPolicy::Identified => {
                    let model = session
                        .identified_model()
                        .and_then(catalog::device_by_id)
                        .filter(|m| {
                            driver.spec().serves(m)
                                && m.vid.is_none_or(|vid| vid == info.vid)
                                && m.pid.is_none_or(|pid| pid == info.pid)
                                && m.layout_id.and_then(catalog::layout).is_some()
                        });
                    if let Some(model) = model {
                        let layout_id = model.layout_id.unwrap_or_default().to_string();
                        device.layout_id = layout_id.clone();
                        device.layout_choices = vec![layout_id];
                        device.needs_layout_choice = false;
                        device.catalog_id = Some(model.id.to_string());
                        device.model = Some(model.model.to_string());
                        device.display_name = format!("{} {}", model.brand, model.model);
                    } else {
                        enabled = false;
                    }
                }
            }
            if enabled {
                device.writable = true;
                device.effect_ids = session.supported_effects();
                device.support = SupportTier::Experimental;
                if device.model.is_none() {
                    device.display_name = format!("Клавиатура {}", family_name(info.vid, info.pid));
                }
            }
        }
        if device.writable {
            writable.push(device);
        } else {
            catalog_only.push(device);
        }
    }

    // A registered USB family may be present without exposing a control collection.
    let mut fallback_seen = Vec::new();
    for info in interfaces {
        if select_driver(drivers, info.vid, info.pid).is_err() {
            continue;
        }
        let ids = (info.vid, info.pid);
        let grouped = groups.values().any(|(d, _)| (d.vid, d.pid) == ids);
        if !grouped && !fallback_seen.contains(&ids) {
            fallback_seen.push(ids);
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
    for device in interfaces
        .iter()
        .filter(|d| select_driver(drivers, d.vid, d.pid).is_err())
    {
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
    writable
}

/// Opens the keyboard identified by [`DetectedDevice::key`] with its registered driver.
pub fn open(key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
    let (vid, pid) = parse_key(key).ok_or(CoreError::NotFound)?;
    let index = select_driver(DRIVERS, vid, pid)?;
    let api = HidApi::new().map_err(hid_error)?;
    DRIVERS[index].open(&api, key)
}

/// An open keyboard session: password already accepted, both collections ready.
pub struct Keyboard {
    key: String,
    cmd: HidDevice,
    data: HidDevice,
    identified: Option<&'static str>,
}

impl Keyboard {
    /// Opens the keyboard identified by [`DetectedDevice::key`] and unlocks it.
    pub fn open(key: &str) -> Result<Self, CoreError> {
        let (vid, pid) = parse_key(key).ok_or(CoreError::NotFound)?;
        refuse_non_0049(vid, pid)?;
        let api = HidApi::new().map_err(hid_error)?;
        Self::open_with_api(&api, key)
    }

    fn open_with_api(api: &HidApi, key: &str) -> Result<Self, CoreError> {
        let (vid, pid) = parse_key(key).ok_or(CoreError::NotFound)?;
        refuse_non_0049(vid, pid)?;
        let channels = locate_channels(api, key).ok_or(CoreError::NotFound)?;
        let cmd = open_path(api, &channels.cmd)?;
        let data = open_path(api, &channels.data)?;
        let mut keyboard = Self {
            key: key.to_string(),
            cmd,
            data,
            identified: None,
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
        self.identified = identify_response(&buffer[..n.min(buffer.len())]);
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
        self.apply_with_layout(lighting, None)
    }

    fn apply_with_layout(
        &mut self,
        lighting: &Lighting,
        layout_id: Option<&str>,
    ) -> Result<ApplyResult, CoreError> {
        ensure_supported(self.identified, lighting.mode)?;
        let preserve = preserves_key_mapping(self.identified, layout_id);
        let mut lighting = lighting.clone();
        lighting.sanitize();
        let state = self.read_state_raw()?;
        self.write_lighting(&state, &lighting, preserve)
    }

    fn write_lighting(
        &mut self,
        state: &[u8],
        lighting: &Lighting,
        preserve_key_mapping: bool,
    ) -> Result<ApplyResult, CoreError> {
        send_lighting(self, state, lighting, preserve_key_mapping)?;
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

impl KeyboardSession for Keyboard {
    fn key(&self) -> &str {
        Keyboard::key(self)
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        Keyboard::read(self)
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        Keyboard::apply(self, lighting)
    }

    fn apply_with_layout(
        &mut self,
        lighting: &Lighting,
        layout_id: Option<&str>,
    ) -> Result<ApplyResult, CoreError> {
        if let Some(layout_id) = layout_id {
            crate::driver::validate_layout_choice(&self.key, layout_id)?;
            crate::driver::validate_session_layout(self, layout_id)?;
        }
        Keyboard::apply_with_layout(self, lighting, layout_id)
    }

    fn identified_model(&self) -> Option<&'static str> {
        // K500-B94 retains its original manual layout selection.
        self.identified.filter(|id| is_identified_lighting_model(id))
    }

    fn supported_effects(&self) -> Option<Vec<u8>> {
        supported_effects(self.identified)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        Keyboard::restore(self, original)
    }
}

/// Refuses effects the identified model does not have.
fn ensure_supported(identified: Option<&str>, mode: u8) -> Result<(), CoreError> {
    match supported_effects(identified) {
        Some(effects) if mode != 0 && !effects.contains(&mode) => Err(CoreError::Unsupported(
            format!("эффект {mode} не поддерживается этой клавиатурой"),
        )),
        _ => Ok(()),
    }
}

trait LightingWriter {
    fn command(&mut self, frame: &[u8]) -> Result<(), CoreError>;
    fn data(&mut self, frame: &[u8]) -> Result<(), CoreError>;
    fn read_settings(&mut self);
    fn wait(&mut self, millis: u64);
}

impl LightingWriter for Keyboard {
    fn command(&mut self, frame: &[u8]) -> Result<(), CoreError> {
        send_frame(&self.cmd, frame)
    }
    fn data(&mut self, frame: &[u8]) -> Result<(), CoreError> {
        send_frame(&self.data, frame)
    }
    fn read_settings(&mut self) {
        let mut settings_read = vec![0u8; FRAME_LEN];
        settings_read[0] = 0x06;
        let _ = self.data.get_feature_report(&mut settings_read);
    }
    fn wait(&mut self, millis: u64) {
        sleep(Duration::from_millis(millis));
    }
}

fn send_lighting(
    io: &mut impl LightingWriter,
    state: &[u8],
    lighting: &Lighting,
    preserve_key_mapping: bool,
) -> Result<(), CoreError> {
    if !is_state_frame(state) {
        return Err(CoreError::Protocol(
            "клавиатура ответила не в формате b6/b8/d4; запись шаблона K500-B94 запрещена".into(),
        ));
    }
    let profile = build_effect_profile(lighting.mode, lighting.color);
    let commit = build_commit(state, lighting)?;
    let settings = build_settings();
    if !is_family_frame(&profile) || !is_family_frame(&settings) || !is_family_frame(&commit) {
        return Err(CoreError::Protocol(
            "подготовленный блок не относится к семейству b6/b8/d4".into(),
        ));
    }

    io.data(&profile)?;
    io.wait(60);

    if !preserve_key_mapping {
        io.command(&SETTINGS_CMD_FRAME)?;
        io.wait(40);
        io.read_settings();
        io.wait(20);
        io.data(&settings)?;
        io.wait(60);
    }

    io.data(&commit)?;
    io.wait(150);
    Ok(())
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
        let err = refuse_unwritable(0x0C45, 0x8009).unwrap_err();
        assert!(err.to_string().contains("закрыта"));
        assert!(refuse_non_0049(0x258A, 0x010C).is_err());
        assert!(refuse_unwritable(0x3554, 0xFA09).is_err());
        assert!(refuse_unwritable(0x2E3C, 0xC365).is_err());
        assert!(refuse_unwritable(0x258A, 0x0049).is_ok());
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;

    struct FakeSession {
        key: String,
        model: Option<&'static str>,
    }

    impl KeyboardSession for FakeSession {
        fn key(&self) -> &str {
            &self.key
        }
        fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
            Err(CoreError::NotFound)
        }
        fn apply(&mut self, _: &Lighting) -> Result<ApplyResult, CoreError> {
            Err(CoreError::NotFound)
        }
        fn restore(&mut self, _: &[u8]) -> Result<ApplyResult, CoreError> {
            Err(CoreError::NotFound)
        }
        fn identified_model(&self) -> Option<&'static str> {
            self.model
        }
    }

    fn iface(vid: u16, pid: u16, instance: &str, page: u16, usage: u16) -> HidInterface {
        HidInterface {
            key: format!("{vid:04x}:{pid:04x}/{instance}"),
            path: format!("{instance}-{page:04x}-{usage}"),
            product: "Gaming Keyboard".into(),
            vid,
            pid,
            usage_page: page,
            usage,
            interface_number: 1,
        }
    }

    fn session(key: &str, model: Option<&'static str>) -> Box<dyn KeyboardSession> {
        Box::new(FakeSession {
            key: key.into(),
            model,
        })
    }

    #[test]
    fn registries_agree_and_usb_ids_are_unique() {
        assert_eq!(DRIVERS.len(), crate::driver::PROTOCOLS.len());
        let mut ids = Vec::new();
        for driver in DRIVERS {
            assert!(crate::driver::PROTOCOLS
                .iter()
                .any(|spec| std::ptr::eq(*spec, driver.spec())));
            for &id in driver.spec().usb_ids {
                assert!(!ids.contains(&id));
                ids.push(id);
            }
        }
        assert_eq!(DRIVERS[select_driver(DRIVERS, 0x258A, 0x0049).unwrap()].spec().family, SPEC_0049.family);
        assert_eq!(DRIVERS[select_driver(DRIVERS, 0x258A, 0x010C).unwrap()].spec().family, SPEC_010C.family);
    }

    #[test]
    fn linux_udev_rule_covers_exactly_the_writable_keyboards() {
        let rules = include_str!("../../../packaging/linux/60-keylume.rules");
        let rules: Vec<&str> = rules.lines().filter(|l| l.starts_with("SUBSYSTEM")).collect();
        let ids: Vec<_> = DRIVERS.iter().flat_map(|d| d.spec().usb_ids).collect();
        assert_eq!(rules.len(), ids.len());
        for (vid, pid) in ids {
            let id = format!(r#"ATTRS{{idVendor}}=="{vid:04x}", ATTRS{{idProduct}}=="{pid:04x}""#);
            assert!(rules.iter().any(|rule| rule.contains(&id)), "{id}");
        }
    }

    #[test]
    fn selects_protocol_specific_collections() {
        assert!(Driver0049.accepts_interface(&iface(0x258A, 0x0049, "a", 0xFF00, 0)));
        assert!(Driver0049.accepts_interface(&iface(0x258A, 0x0049, "a", 0xFF00, 1)));
        assert!(!Driver0049.accepts_interface(&iface(0x258A, 0x0049, "a", 1, 6)));
        assert!(Driver010c.accepts_interface(&iface(0x258A, 0x010C, "a", 0xFF00, 1)));
        assert!(!Driver010c.accepts_interface(&iface(0x258A, 0x010C, "a", 0xFF00, 2)));
        assert!(!Driver010c.accepts_interface(&iface(0x258A, 0x010C, "a", 0xFF02, 1)));
    }

    #[test]
    fn scans_mixed_keyboards_with_their_own_drivers() {
        let interfaces = vec![
            iface(0x258A, 0x010C, "unknown", 0xFF00, 1),
            iface(0x258A, 0x0049, "old", 0xFF00, 1),
            iface(0x258A, 0x0049, "old", 0xFF00, 1),
            iface(0x258A, 0x0049, "old-boot", 1, 6),
            iface(0x258A, 0x010C, "pro", 0xFF00, 1),
            iface(0x258A, 0x010C, "pro", 0xFF00, 2),
            iface(0x258A, 0x010C, "kg98", 0xFF00, 1),
            iface(0x2E3C, 0xC365, "other", 0xFF00, 1),
            iface(0x2E3C, 0xC365, "other2", 0xFF00, 1),
        ];
        let mut probes = Vec::new();
        let found = scan_with(&interfaces, DRIVERS, |driver, key| {
            probes.push((driver.spec().family, key.to_string()));
            match key {
                "258a:0049/old" => Ok(session(key, None)),
                "258a:010c/pro" => Ok(session(key, Some("k500-pro"))),
                "258a:010c/kg98" => Ok(session(key, Some("kg98"))),
                _ => Err(CoreError::Unsupported("unknown".into())),
            }
        });
        assert_eq!(
            probes,
            vec![
                (SPEC_010C.family, "258a:010c/unknown".into()),
                (SPEC_0049.family, "258a:0049/old".into()),
                (SPEC_010C.family, "258a:010c/pro".into()),
                (SPEC_010C.family, "258a:010c/kg98".into()),
            ]
        );
        let keys: Vec<_> = found.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "258a:0049/old",
                "258a:010c/pro",
                "258a:010c/kg98",
                "258a:010c/unknown",
                "2e3c:c365/other",
            ]
        );

        let old = &found[0];
        assert!(old.writable && old.needs_layout_choice);
        assert_eq!(old.layout_id, "k500-b94");
        assert_eq!(old.layout_choices, catalog::LAYOUT_IDS_0049);
        assert_eq!(old.display_name, "Клавиатура 258a:0049");
        assert_eq!(old.verified_profile, "258a:0049");
        assert_eq!(old.support, SupportTier::Experimental);

        for (device, id) in [(&found[1], "k500-pro"), (&found[2], "kg98")] {
            assert!(device.writable);
            assert!(!device.needs_layout_choice);
            assert_eq!(device.support, SupportTier::Experimental);
            assert_eq!(device.catalog_id.as_deref(), Some(id));
            assert_eq!(device.layout_id, id);
            assert_eq!(device.layout_choices, vec![id.to_string()]);
            assert_eq!(device.protocol_family, SPEC_010C.family);
        }
        for device in &found[3..] {
            assert!(!device.writable);
            assert_eq!(device.support, SupportTier::Cataloged);
        }
    }

    #[test]
    fn scans_additional_010c_models_only_as_experimental() {
        for model in [
            "k500-pro-b94w",
            "k600t",
            "kg75",
            "k500f-b81-rgb",
            "k500f-b94w",
        ] {
            let interfaces = [iface(0x258A, 0x010C, "a", 0xFF00, 1)];
            let found = scan_with(&interfaces, DRIVERS, |_, key| Ok(session(key, Some(model))));
            assert_eq!(found.len(), 1);
            if matches!(model, "k500f-b81-rgb" | "k500f-b94w") {
                assert!(!found[0].writable, "{model}");
            } else {
                assert!(found[0].writable, "{model}");
                assert_eq!(found[0].support, SupportTier::Experimental);
                assert_eq!(found[0].layout_id, model);
            }
        }
    }

    #[test]
    fn identified_protocol_requires_a_supported_matching_model() {
        let interfaces = [iface(0x258A, 0x010C, "a", 0xFF00, 1)];
        for model in [None, Some("k98-pro"), Some("k500-b94"), Some("k500-m61")] {
            let found = scan_with(&interfaces, DRIVERS, |_, key| Ok(session(key, model)));
            assert_eq!(found.len(), 1);
            assert!(!found[0].writable, "{model:?}");
        }
    }

    #[test]
    fn scans_new_protocols_as_experimental() {
        let mut magnetic = iface(0x0416, 0x7372, "m", 0xFF1B, 1);
        magnetic.interface_number = 3;
        let mut kt68 = iface(0x05AC, 0x024F, "t", 1, 6);
        kt68.product = "KT68 RGB".into();
        let cases = [
            (iface(0x258A, 0x013B, "a", 0xFF00, 1), None, "k500b-b87", true),
            (iface(0x258A, 0x002A, "b", 0xFF00, 1), None, "k500-b84", true),
            (magnetic, Some("k500-m81"), "k500-m81", false),
            (kt68, Some("kt68"), "kt68", false),
            (
                iface(0x320F, 0x511B, "e", 0xFF1C, 0x92),
                Some("k500f-b81w"),
                "k500f-b81w",
                false,
            ),
            (
                iface(0x3151, 0x4015, "y", 0xFFFF, 2),
                Some("k600-b82w"),
                "k600-b82w",
                false,
            ),
        ];
        for (interface, model, layout, needs_choice) in cases {
            let found = scan_with(&[interface], DRIVERS, |_, key| Ok(session(key, model)));
            assert_eq!(found.len(), 1);
            assert!(found[0].writable, "{layout}");
            assert_eq!(found[0].support, SupportTier::Experimental);
            assert_eq!(found[0].layout_id, layout);
            assert_eq!(found[0].needs_layout_choice, needs_choice);
            assert_eq!(found[0].catalog_id.is_some(), !needs_choice);
        }
    }

    #[test]
    fn keyboards_sharing_the_kt68_usb_id_are_not_opened() {
        let interfaces = [iface(0x05AC, 0x024F, "k7", 1, 6)];
        let found = scan_with(&interfaces, DRIVERS, |_, _| panic!("must not probe"));
        assert_eq!(found.len(), 1);
        assert!(!found[0].writable);
    }

    #[test]
    fn lists_devices_without_control_collections() {
        let interfaces = [
            iface(0x258A, 0x0049, "a", 1, 6),
            iface(0x258A, 0x0049, "b", 1, 6),
            iface(0x258A, 0x010C, "c", 1, 6),
        ];
        let found = scan_with(&interfaces, DRIVERS, |_, _| panic!("must not probe"));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].key, "258a:0049/seen");
        assert_eq!(found[1].key, "258a:010c/seen");
        assert!(found.iter().all(|d| !d.writable));
    }

    static EXTRA_SPEC: ProtocolSpec = ProtocolSpec {
        family: "test-protocol",
        usb_ids: &[(0x1234, 0x5678)],
        effects: &[],
        layout_effects: &[],
        layouts: LayoutPolicy::Choice(&["kg87"]),
        models: &[],
        restores_color: false,
    };

    struct ExtraDriver;
    impl KeyboardDriver for ExtraDriver {
        fn spec(&self) -> &'static ProtocolSpec {
            &EXTRA_SPEC
        }
        fn accepts_interface(&self, interface: &HidInterface) -> bool {
            interface.usage_page == 0xFF10
        }
        fn open(&self, _: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
            Ok(session(key, None))
        }
    }

    #[test]
    fn additional_driver_can_be_registered_and_conflicts_fail_closed() {
        let interfaces = [iface(0x1234, 0x5678, "a", 0xFF10, 3)];
        let drivers: [&dyn KeyboardDriver; 3] = [&Driver0049, &Driver010c, &ExtraDriver];
        let found = scan_with(&interfaces, &drivers, |driver, key| {
            assert_eq!(driver.spec().family, "test-protocol");
            Ok(session(key, None))
        });
        assert_eq!(found.len(), 1);
        assert!(found[0].writable);

        let conflicting: [&dyn KeyboardDriver; 2] = [&ExtraDriver, &ExtraDriver];
        assert!(select_driver(&conflicting, 0x1234, 0x5678).is_err());
        let found = scan_with(&interfaces, &conflicting, |_, _| panic!("must not probe"));
        assert!(found.iter().all(|d| !d.writable));
    }

    #[test]
    fn unregistered_devices_are_refused_before_opening() {
        for key in [
            "0c45:8009/a",
            "0c45:5004/a",
            "2e3c:c365/a",
            "3554:fa09/a",
        ] {
            assert!(matches!(open(key), Err(CoreError::Unsupported(_))), "{key}");
        }
        assert!(matches!(Keyboard::open("258a:010c/a"), Err(CoreError::Unsupported(_))));
    }

    #[test]
    fn layout_selection_respects_identified_model() {
        use crate::driver::{validate_layout_choice, validate_session_layout};
        assert!(validate_layout_choice("258a:0049/a", "k500-b68").is_ok());
        assert!(validate_layout_choice("258a:0049/a", "k500f-b81w").is_err());
        assert!(validate_layout_choice("258a:0049/a", "k600-b82w").is_err());
        assert!(validate_layout_choice("320f:511b/a", "k500f-b81w").is_ok());
        assert!(validate_layout_choice("3151:4015/a", "k600-b82w").is_ok());
        assert!(validate_layout_choice("3151:4015/a", "k500f-b81w").is_err());
        assert!(validate_layout_choice("258a:010c/a", "kg98").is_ok());
        assert!(validate_layout_choice("258a:010c/a", "k500-b94").is_err());
        assert!(validate_layout_choice("258a:0049/a", "missing").is_err());
        let kg98 = session("258a:010c/a", Some("kg98"));
        assert!(validate_session_layout(kg98.as_ref(), "kg98").is_ok());
        assert!(validate_session_layout(kg98.as_ref(), "k500-pro").is_err());
    }
}

#[cfg(test)]
mod model_0049_tests {
    use super::*;

    const MODELS: &[([u8; 6], &str, usize)] = &[
        ([0x02, 0, 0, 0, 0, 0x13], "k500-b68", 69),
        ([0x02, 0, 0, 0, 1, 0xDF], "k600e-b87w", 88),
        ([0x02, 0, 0, 0, 3, 0x39], "kg87", 88),
        ([0x02, 0, 0, 0, 3, 0x3F], "kg87-wired", 89),
    ];
    const B94: [u8; 8] = [0x05, 0x01, 0x02, 0, 0, 0, 0, 0x28];
    const STATE: &[u8] = include_bytes!("../templates/state-sample.bin");

    fn response(id: [u8; 6]) -> [u8; 8] {
        let mut out = [0u8; 8];
        out[0] = 0x05;
        out[1] = 0x01;
        out[2..].copy_from_slice(&id);
        out
    }

    struct IdentifiedSession {
        key: String,
        response: [u8; 8],
    }

    impl KeyboardSession for IdentifiedSession {
        fn key(&self) -> &str {
            &self.key
        }
        fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
            Ok((STATE.to_vec(), parse_state(STATE)?))
        }
        fn apply(&mut self, _: &Lighting) -> Result<ApplyResult, CoreError> {
            Err(CoreError::NotFound)
        }
        fn restore(&mut self, _: &[u8]) -> Result<ApplyResult, CoreError> {
            Err(CoreError::NotFound)
        }
        fn identified_model(&self) -> Option<&'static str> {
            identify_response(&self.response).filter(|id| is_identified_lighting_model(id))
        }
    }

    #[derive(Default)]
    struct Recorder {
        events: Vec<(String, Vec<u8>)>,
    }

    impl LightingWriter for Recorder {
        fn command(&mut self, frame: &[u8]) -> Result<(), CoreError> {
            assert_safe_write(frame)?;
            self.events.push(("command".into(), frame.to_vec()));
            Ok(())
        }
        fn data(&mut self, frame: &[u8]) -> Result<(), CoreError> {
            assert_safe_write(frame)?;
            self.events.push(("data".into(), frame.to_vec()));
            Ok(())
        }
        fn read_settings(&mut self) {
            self.events.push(("read".into(), vec![]));
        }
        fn wait(&mut self, millis: u64) {
            self.events.push((format!("wait {millis}"), vec![]));
        }
    }

    fn scan_responses(responses: &[[u8; 8]]) -> Vec<DetectedDevice> {
        let interfaces: Vec<_> = (0..responses.len())
            .map(|i| HidInterface {
                key: format!("258a:0049/{i}"),
                path: format!("path-{i}"),
                product: "Gaming Keyboard".into(),
                vid: 0x258A,
                pid: 0x0049,
                usage_page: 0xFF00,
                usage: 1,
                interface_number: 1,
            })
            .collect();
        scan_with(&interfaces, DRIVERS, |_, key| {
            let i: usize = key.rsplit('/').next().unwrap().parse().unwrap();
            Ok(Box::new(IdentifiedSession {
                key: key.into(),
                response: responses[i],
            }))
        })
    }

    #[test]
    fn identifies_models_and_selects_their_layouts() {
        let responses: Vec<_> = MODELS.iter().map(|(id, _, _)| response(*id)).collect();
        let found = scan_responses(&responses);
        assert_eq!(found.len(), MODELS.len());
        for ((device, (id, model, keys)), response) in found.iter().zip(MODELS).zip(&responses) {
            assert_eq!(identify_response(response), Some(*model), "{id:?}");
            assert!(device.writable);
            assert_eq!(device.support, SupportTier::Experimental);
            assert_eq!(device.catalog_id.as_deref(), Some(*model));
            assert_eq!(device.layout_id, *model);
            assert_eq!(device.layout_choices, vec![model.to_string()]);
            assert!(!device.needs_layout_choice);
            assert!(!crate::driver::uses_saved_layout(device));
            assert_eq!(catalog::layout(&device.layout_id).unwrap().keys.len(), *keys);

            let session = IdentifiedSession {
                key: device.key.clone(),
                response: *response,
            };
            assert!(crate::driver::validate_session_layout(&session, model).is_ok());
            assert!(crate::driver::validate_session_layout(&session, "k500-b94").is_err());
        }
    }

    #[test]
    fn b94_and_unrecognized_responses_keep_manual_selection() {
        let unknown = response([2, 0, 0, 0, 9, 9]);
        let wrong_header = [0x05, 0x81, 0x02, 0, 0, 0, 0, 0x13];
        assert_eq!(identify_response(&B94), Some("k500-b94"));
        for n in 0..8 {
            assert_eq!(identify_response(&response(MODELS[0].0)[..n]), None);
        }
        assert_eq!(identify_response(&unknown), None);
        assert_eq!(identify_response(&wrong_header), None);
        for device in scan_responses(&[B94, unknown, wrong_header]) {
            assert!(device.writable && device.needs_layout_choice);
            assert_eq!(device.layout_id, "k500-b94");
            assert_eq!(device.layout_choices, catalog::LAYOUT_IDS_0049);
            assert_eq!(device.catalog_id, None);
            assert_eq!(device.display_name, "Клавиатура 258a:0049");
            assert!(crate::driver::uses_saved_layout(&device));
        }
    }

    #[test]
    fn new_models_preserve_key_mappings_and_b94_keeps_original_writes() {
        let lighting = Lighting::default();
        let profile = build_effect_profile(lighting.mode, lighting.color);
        let commit = build_commit(STATE, &lighting).unwrap();
        let legacy = vec![
            ("data".to_string(), profile.clone()),
            ("wait 60".into(), vec![]),
            ("command".into(), SETTINGS_CMD_FRAME.to_vec()),
            ("wait 40".into(), vec![]),
            ("read".into(), vec![]),
            ("wait 20".into(), vec![]),
            ("data".into(), build_settings()),
            ("wait 60".into(), vec![]),
            ("data".into(), commit.clone()),
            ("wait 150".into(), vec![]),
        ];
        let preserved = vec![
            ("data".to_string(), profile),
            ("wait 60".into(), vec![]),
            ("data".into(), commit),
            ("wait 150".into(), vec![]),
        ];

        for (_, model, _) in MODELS {
            for (identified, layout) in [(Some(*model), None), (Some(*model), Some(*model)), (None, Some(*model))] {
                let mut io = Recorder::default();
                send_lighting(&mut io, STATE, &lighting, preserves_key_mapping(identified, layout)).unwrap();
                assert_eq!(io.events, preserved, "{identified:?} {layout:?}");
            }
            let mut io = Recorder::default();
            send_lighting(
                &mut io,
                STATE,
                &lighting,
                preserves_key_mapping(Some("k500-b94"), Some(*model)),
            )
            .unwrap();
            assert_eq!(io.events, legacy);
        }
        for (identified, layout) in [
            (Some("k500-b94"), None),
            (Some("k500-b94"), Some("k500-b94")),
            (None, None),
            (None, Some("k500-b94")),
            (None, Some("k500-b94w")),
        ] {
            let mut io = Recorder::default();
            send_lighting(&mut io, STATE, &lighting, preserves_key_mapping(identified, layout)).unwrap();
            assert_eq!(io.events, legacy);
        }
    }

    #[test]
    fn invalid_state_prevents_all_lighting_writes() {
        for preserve in [false, true] {
            let mut io = Recorder::default();
            assert!(send_lighting(&mut io, &[0x06; 106], &Lighting::default(), preserve).is_err());
            assert!(io.events.is_empty());
        }
    }

    #[test]
    fn b61_layout_requires_an_identified_keyboard() {
        let b61 = catalog::device_by_id("k500-b61").unwrap();
        assert_eq!(b61.support, SupportTier::Experimental);
        assert!(!catalog::LAYOUT_IDS_0049.contains(&"k500-b61"));
        assert!(catalog::layout("k500-b61").is_some());
        let mut session = IdentifiedSession {
            key: "258a:0049/a".into(),
            response: [0; 8],
        };
        assert!(matches!(
            session.apply_with_layout(&Lighting::default(), Some("k500-b61")),
            Err(CoreError::Unsupported(_))
        ));
    }

    #[test]
    fn identifies_remaining_0049_models_and_preserves_their_keys() {
        let models: &[([u8; 6], &str, &str, usize)] = &[
            ([2, 0, 0, 0, 1, 0xAB], "air50-b84w", "air50-b84w", 84),
            ([2, 0, 0, 0, 1, 0x19], "k500-b94w", "k500-b94w", 94),
            ([2, 0, 0, 0, 1, 0xF2], "k500a-b84w", "k500-b84w", 84),
            ([2, 0, 0, 0, 1, 0xD4], "k500e-b108", "k500e-b108", 108),
            ([2, 0, 0, 0, 0, 0x19], "k500-b61w", "k500-b61w", 63),
            ([2, 0, 0, 0, 2, 0x09], "k500-b61", "k500-b61", 61),
            ([2, 0, 0, 0, 1, 0x7A], "kz75-rgb", "kz75-rgb", 82),
            ([2, 0, 0, 0, 0, 0xE8], "k600g-b97w", "k600g-b97w", 97),
        ];
        let responses: Vec<_> = models.iter().map(|m| response(m.0)).collect();
        let found = scan_responses(&responses);
        assert_eq!(found.len(), models.len());
        for (device, (id, model, layout, keys)) in found.iter().zip(models) {
            assert_eq!(identify_response(&response(*id)), Some(*model));
            assert!(device.writable, "{model}");
            assert_eq!(device.support, SupportTier::Experimental);
            assert_eq!(device.catalog_id.as_deref(), Some(*model));
            assert_eq!(device.layout_id, *layout);
            assert_eq!(device.layout_choices, vec![layout.to_string()]);
            assert!(!device.needs_layout_choice);
            assert!(!crate::driver::uses_saved_layout(device));
            assert_eq!(catalog::layout(layout).unwrap().keys.len(), *keys);

            let session = IdentifiedSession {
                key: device.key.clone(),
                response: response(*id),
            };
            assert!(crate::driver::validate_layout_choice(&device.key, layout).is_ok());
            assert!(crate::driver::validate_session_layout(&session, layout).is_ok());
            assert!(crate::driver::validate_session_layout(&session, "k500-b94").is_err());

            let mut io = Recorder::default();
            let lighting = Lighting::default();
            send_lighting(
                &mut io,
                STATE,
                &lighting,
                preserves_key_mapping(Some(model), Some(layout)),
            )
            .unwrap();
            let writes: Vec<_> = io
                .events
                .iter()
                .filter(|(kind, _)| kind == "data" || kind == "command")
                .map(|(_, data)| data.clone())
                .collect();
            assert_eq!(
                writes,
                vec![
                    build_effect_profile(lighting.mode, lighting.color),
                    build_commit(STATE, &lighting).unwrap()
                ],
                "{model}"
            );
            assert!(!preserves_key_mapping(Some("k500-b94"), Some(layout)));
        }
    }

    #[test]
    fn models_hide_unavailable_effects() {
        let k600g = identify_response(&response([2, 0, 0, 0, 0, 0xE8]));
        assert_eq!(supported_effects(k600g), Some((1..=18).collect()));
        assert!(ensure_supported(k600g, 19).is_err());
        assert!(ensure_supported(k600g, 18).is_ok() && ensure_supported(k600g, 0).is_ok());
        let b61 = identify_response(&response([2, 0, 0, 0, 2, 0x09]));
        assert_eq!(supported_effects(b61), Some((1..=19).collect()));
        assert!(ensure_supported(b61, 20).is_err() && ensure_supported(b61, 19).is_ok());
        assert!(ensure_supported(None, 20).is_ok());
        assert_eq!(supported_effects(Some("k500-b94")), None);
        assert_eq!(supported_effects(None), None);
    }

    #[test]
    fn cross_protocol_layouts_are_refused() {
        for layout in ["k500-pro-b94w", "k600t", "kg75"] {
            assert!(crate::driver::validate_layout_choice("258a:0049/a", layout).is_err());
            assert!(crate::driver::validate_layout_choice("258a:010c/a", layout).is_ok());
        }
        let unknown = IdentifiedSession {
            key: "258a:0049/a".into(),
            response: [0; 8],
        };
        assert!(crate::driver::validate_session_layout(&unknown, "kz75-rgb").is_err());
        assert!(crate::driver::validate_session_layout(&unknown, "k600g-b97w").is_err());
        assert!(!catalog::LAYOUT_IDS_0049.contains(&"kz75-rgb"));
    }

    #[test]
    fn wired_kg87_has_its_additional_key() {
        let tri = catalog::layout("kg87").unwrap();
        let wired = catalog::layout("kg87-wired").unwrap();
        assert_eq!(wired.device, "kg87-wired");
        let extra = wired.keys.iter().find(|k| k.id == "K89").unwrap();
        assert_eq!((extra.x, extra.y, extra.w, extra.h), (411, 155, 30, 29));
        assert!(!tri.keys.iter().any(|k| k.id == "K89"));
        let shift = wired.keys.iter().find(|k| k.id == "K75").unwrap();
        assert_eq!((shift.x, shift.w), (443, 54));
    }
}
