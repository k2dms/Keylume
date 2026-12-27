//! Lighting protocol of the Machenike K600-B82W (3151:4015).
//!
//! The USB ids are shared by many brands, so the model is taken from the device
//! number the keyboard reports. Feature reports: report ID 0 and 64 bytes.

use std::time::Duration;

use crate::driver::KeyboardSession;
use crate::error::CoreError;
use crate::model::{ApplyResult, DeviceSnapshot, EffectInfo, Lighting, Rgb};
use crate::protocol_010c::FeatureIo;

pub const MODEL_ID: &str = "k600-b82w";
/// Report ID 0 followed by 64 bytes.
pub const REPORT_LEN: usize = 65;
/// Device numbers of the K600-B82 in the official application.
const DEVICE_NUMBERS: [u32; 2] = [1685, 1721];

const GET_DEVICE: u8 = 0x8F;
const SET_LIGHTING: u8 = 0x07;
const GET_LIGHTING: u8 = 0x87;

/// Requests carry their checksum in byte 7, lighting settings in byte 8.
const REQUEST_CHECKSUM: usize = 7;
const SETTINGS_CHECKSUM: usize = 8;

/// Settings: mode, speed, brightness, option and colour kind, RGB.
const SETTINGS_LEN: usize = 7;
const SPEED: usize = 1;
const BRIGHTNESS: usize = 2;
const OPTION: usize = 3;
const COLOR: usize = 4;

const MAX_LEVEL: u8 = 4;
const MAX_MODE: u8 = 24;
const USER_COLOR_MODE: u8 = 66;
const CUSTOM_COLOR: u8 = 7;
const MULTICOLOR: u8 = 8;
/// Colours the firmware refers to by number instead of RGB.
const PRESETS: [Rgb; 7] = [
    Rgb::new(0xFF, 0, 0),
    Rgb::new(0xFF, 0x80, 0),
    Rgb::new(0xFF, 0xFF, 0),
    Rgb::new(0, 0xFF, 0),
    Rgb::new(0, 0xFF, 0xFF),
    Rgb::new(0, 0, 0xFF),
    Rgb::new(0xFF, 0, 0xFF),
];
const WHITE: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);
/// The vendor application sends this value for white.
const WIRE_WHITE: Rgb = Rgb::new(0xFA, 0xFF, 0xFA);

const REPLY_PAUSE: Duration = Duration::from_millis(20);
const SAVE_PAUSE: Duration = Duration::from_millis(500);
const ATTEMPTS: u32 = 3;
const SNAPSHOT_MAGIC: &[u8; 8] = b"KLYC3101";

const fn effect(
    id: u8,
    name: &'static str,
    original: &'static str,
    speed: bool,
    color: bool,
    animation: &'static str,
) -> EffectInfo {
    EffectInfo {
        id,
        name,
        original,
        speed,
        brightness: true,
        color,
        animation,
    }
}

/// Picture, music and screen colour modes need the running vendor application.
pub const EFFECTS: &[EffectInfo] = &[
    effect(1, "Постоянный свет", "AlwaysOn", false, true, "fixed"),
    effect(2, "Дыхание", "Breath", true, true, "breathe"),
    effect(3, "Неон", "Neon", true, false, "rainbow"),
    effect(4, "Волна", "Wave", true, true, "sine"),
    effect(5, "Круги на воде", "Ripple", true, true, "ripples"),
    effect(6, "Капли дождя", "Raindrop", true, true, "drops"),
    effect(7, "Змейка", "Snake", true, true, "snake"),
    effect(8, "Реакция", "PressAction", true, true, "reaction"),
    effect(9, "Схождение", "Converage", true, true, "collision"),
    effect(10, "Синусоида", "SineWave", true, true, "sine"),
    effect(11, "Калейдоскоп", "Kaleidoscope", true, true, "storm"),
    effect(12, "Линейная волна", "LineWave", true, true, "scan"),
    effect(14, "Лазер", "Laser", true, true, "flash"),
    effect(15, "Круговая волна", "CircleWave", true, true, "storm"),
    effect(16, "Сияние", "Dazzing", true, true, "stars"),
    effect(17, "Дождь", "RainDown", true, true, "perfect"),
    effect(18, "Метеоры", "Meteor", true, true, "stream"),
    effect(
        19,
        "Гаснет при нажатии",
        "PressActionOff",
        true,
        true,
        "shadow",
    ),
];

/// Number of motion variants the vendor application offers for an effect.
fn option_count(effect: u8) -> u8 {
    match effect {
        4 => 4,
        7 | 11 | 12 | 15 => 2,
        _ => 1,
    }
}

fn frame(body: &[u8], checksum: usize) -> Vec<u8> {
    let mut report = vec![0u8; REPORT_LEN];
    report[1..=body.len()].copy_from_slice(body);
    let sum = report[1..=checksum]
        .iter()
        .fold(0u8, |sum, &b| sum.wrapping_add(b));
    report[1 + checksum] = !sum;
    report
}

fn request(command: u8) -> Vec<u8> {
    frame(&[command], REQUEST_CHECKSUM)
}

fn settings_frame(settings: &[u8]) -> Vec<u8> {
    frame(&[&[SET_LIGHTING], settings].concat(), SETTINGS_CHECKSUM)
}

/// Only the two requests and a valid lighting frame may be sent.
pub fn assert_safe_write(report: &[u8]) -> Result<(), CoreError> {
    let is_request = [GET_DEVICE, GET_LIGHTING]
        .iter()
        .any(|&command| report == request(command));
    let is_settings = || {
        let settings = &report[2..2 + SETTINGS_LEN];
        validate_settings(settings).is_ok() && report == settings_frame(settings)
    };
    if report.len() == REPORT_LEN && (is_request || is_settings()) {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "пакет не входит в список разрешённых команд подсветки".into(),
        ))
    }
}

fn validate_settings(data: &[u8]) -> Result<(), CoreError> {
    let known = data.len() == SETTINGS_LEN
        && (data[0] <= MAX_MODE || data[0] == USER_COLOR_MODE)
        && data[SPEED] <= MAX_LEVEL
        && data[BRIGHTNESS] <= MAX_LEVEL
        && data[OPTION] & 0x0F <= MULTICOLOR;
    if known {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "неизвестный формат настроек подсветки; запись запрещена".into(),
        ))
    }
}

fn effect_info(mode: u8) -> Option<&'static EffectInfo> {
    EFFECTS.iter().find(|e| e.id == mode)
}

fn color_of(data: &[u8]) -> Option<Rgb> {
    match data[OPTION] & 0x0F {
        CUSTOM_COLOR => {
            let color = Rgb::new(data[COLOR], data[COLOR + 1], data[COLOR + 2]);
            Some(if color == WIRE_WHITE { WHITE } else { color })
        }
        kind => PRESETS.get(usize::from(kind)).copied(),
    }
}

fn parse(data: &[u8]) -> DeviceSnapshot {
    if data[0] == 0 {
        return DeviceSnapshot {
            mode: 0,
            brightness: None,
            speed: None,
            game: false,
            color: None,
        };
    }
    DeviceSnapshot {
        mode: data[0],
        brightness: Some(data[BRIGHTNESS]),
        // Speed is stored inverted: 0 is the fastest.
        speed: Some((MAX_LEVEL - data[SPEED]).max(1)),
        game: false,
        color: effect_info(data[0])
            .filter(|e| e.color)
            .and_then(|_| color_of(data)),
    }
}

fn build(current: &[u8], lighting: &Lighting) -> Result<Vec<u8>, CoreError> {
    let mut next = current.to_vec();
    next[0] = lighting.mode;
    if lighting.mode == 0 {
        return Ok(next);
    }
    let effect = effect_info(lighting.mode).ok_or_else(|| {
        CoreError::Unsupported(format!(
            "эффект {} не поддерживается этой клавиатурой",
            lighting.mode
        ))
    })?;
    next[BRIGHTNESS] = lighting.brightness.min(MAX_LEVEL);
    if effect.speed {
        next[SPEED] = MAX_LEVEL - lighting.speed.clamp(1, MAX_LEVEL);
    }
    let option = current[OPTION] >> 4;
    let keeps_option = current[0] == effect.id && option < option_count(effect.id);
    let mut kind = current[OPTION] & 0x0F;
    if effect.color {
        kind = CUSTOM_COLOR;
        let color = if lighting.color == WHITE {
            WIRE_WHITE
        } else {
            lighting.color
        };
        next[COLOR..COLOR + 3].copy_from_slice(&[color.r, color.g, color.b]);
    }
    next[OPTION] = if keeps_option { option << 4 } else { 0 } | kind;
    Ok(next)
}

pub struct SessionYc3121<T: FeatureIo> {
    key: String,
    io: T,
}

impl<T: FeatureIo> SessionYc3121<T> {
    /// Identifies the keyboard before anything else is requested from it.
    pub fn connect(key: String, io: T) -> Result<Self, CoreError> {
        let mut session = Self { key, io };
        let reply = session.query(GET_DEVICE)?;
        let number = u32::from_le_bytes([reply[1], reply[2], reply[3], reply[4]]);
        if !DEVICE_NUMBERS.contains(&number) {
            return Err(CoreError::Unsupported(format!(
                "модель с номером {number} не поддерживается"
            )));
        }
        session.read_settings()?;
        Ok(session)
    }

    fn send(&mut self, report: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(report)?;
        self.io.send(report)
    }

    /// Returns the 64 bytes of the reply that echoes the command.
    fn query(&mut self, command: u8) -> Result<Vec<u8>, CoreError> {
        for _ in 0..ATTEMPTS {
            let request = request(command);
            self.send(&request)?;
            self.io.wait(REPLY_PAUSE);
            let mut buffer = vec![0u8; REPORT_LEN];
            let n = self.io.receive(&mut buffer)?;
            // An unanswered request may be read back unchanged.
            if n == REPORT_LEN && buffer[1] == command && buffer != request {
                return Ok(buffer[1..].to_vec());
            }
        }
        Err(CoreError::Protocol(format!(
            "клавиатура не ответила на команду {command:02x}"
        )))
    }

    fn read_settings(&mut self) -> Result<Vec<u8>, CoreError> {
        let settings = self.query(GET_LIGHTING)?[1..=SETTINGS_LEN].to_vec();
        validate_settings(&settings)?;
        Ok(settings)
    }

    fn write_settings(&mut self, settings: &[u8]) -> Result<ApplyResult, CoreError> {
        validate_settings(settings)?;
        self.send(&settings_frame(settings))?;
        self.io.wait(SAVE_PAUSE);
        let after = self.read_settings()?;
        Ok(ApplyResult {
            state: parse(&after),
            verified: after == settings,
        })
    }
}

impl<T: FeatureIo> KeyboardSession for SessionYc3121<T> {
    fn key(&self) -> &str {
        &self.key
    }

    fn identified_model(&self) -> Option<&'static str> {
        Some(MODEL_ID)
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        let settings = self.read_settings()?;
        let state = parse(&settings);
        Ok(([SNAPSHOT_MAGIC.as_slice(), &settings].concat(), state))
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        let current = self.read_settings()?;
        let next = build(&current, lighting)?;
        self.write_settings(&next)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        let settings = original
            .strip_prefix(SNAPSHOT_MAGIC.as_slice())
            .ok_or_else(|| {
                CoreError::Protocol(
                    "сохранённое состояние относится к другой клавиатуре; восстановление запрещено"
                        .into(),
                )
            })?;
        self.write_settings(settings)
    }
}

#[cfg(test)]
#[path = "protocol_yc3121_tests.rs"]
mod tests;
