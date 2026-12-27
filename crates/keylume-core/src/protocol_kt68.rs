//! Lighting protocol of the Machenike KT68 (05ac:024f, product "KT68 RGB").
//!
//! The write sequence comes from the official application; the read command was
//! confirmed only in the vendor firmware image. A read returns the settings last
//! written by software: changes made with Fn keys are not visible in it.

use std::time::Duration;

use crate::driver::KeyboardSession;
use crate::error::CoreError;
use crate::model::{ApplyResult, DeviceSnapshot, EffectInfo, Lighting, Rgb};
use crate::protocol_010c::FeatureIo;

pub const MODEL_ID: &str = "kt68";
/// The USB ids are shared with unrelated keyboards, the product name is not.
pub const PRODUCT: &str = "KT68 RGB";
/// Report ID 0 followed by 64 bytes.
pub const REPORT_LEN: usize = 65;
const PAYLOAD: usize = REPORT_LEN - 1;

const CMD: u8 = 0x04;
const BEGIN: u8 = 0x18;
const WRITE: u8 = 0x13;
const READ: u8 = 0x12;
const END: u8 = 0x02;
const SAVE: u8 = 0xF0;
const ACK: usize = 3;
const ACK_OK: u8 = 1;
const CHECKSUM: usize = 4;
const PACKETS: usize = 8;

const COLOR: usize = 1;
const MULTICOLOR: usize = 8;
const BRIGHTNESS: usize = 9;
const SPEED: usize = 10;
const DIRECTION: usize = 11;
const MARKER: usize = 14;
const MAX_EFFECT: u8 = 19;
const CUSTOM_EFFECT: u8 = 0x80;
const MAX_LEVEL: u8 = 15;
const MAX_DIRECTION: u8 = 3;

const PAUSE: Duration = Duration::from_millis(5);
const ATTEMPTS: u32 = 2;
const SNAPSHOT_MAGIC: &[u8; 8] = b"KLKT6801";

const BRIGHTNESS_LEVELS: [u8; 5] = [0, 4, 8, 12, 15];
const SPEED_LEVELS: [u8; 4] = [3, 6, 10, 15];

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

pub const EFFECTS: &[EffectInfo] = &[
    effect(1, "Постоянный свет", "Static", false, true, "fixed"),
    effect(
        2,
        "Загорание при нажатии",
        "SingleOn",
        true,
        true,
        "reaction",
    ),
    effect(3, "Гаснет при нажатии", "SingleOff", true, true, "shadow"),
    effect(4, "Мерцание", "Glittering", true, true, "stars"),
    effect(5, "Падающие капли", "Falling", true, true, "drops"),
    effect(6, "Разноцветный", "Colourful", true, false, "rainbow"),
    effect(7, "Дыхание", "Breath", true, true, "breathe"),
    effect(8, "Спектр", "Spectrum", true, false, "perfect"),
    effect(9, "От центра", "Outward", true, true, "ripples"),
    effect(10, "Прокрутка", "Scrolling", true, true, "waterfall"),
    effect(11, "Перекат", "Rolling", true, true, "scan"),
    effect(12, "Вращение", "Rotating", true, true, "windmill"),
    effect(13, "Взрыв", "Explode", true, true, "blossom"),
    effect(14, "Запуск", "Launch", true, true, "collision"),
    effect(15, "Волны от нажатия", "Ripples", true, true, "ripples"),
    effect(16, "Поток", "Flowing", true, true, "stream"),
    effect(17, "Пульсация", "Pulsating", true, true, "flash"),
    effect(18, "Наклон", "Tilt", true, true, "sine"),
    effect(19, "Челнок", "Shuttle", true, true, "snake"),
];

/// Directions the vendor application offers for an effect; empty when hidden.
fn directions(effect: u8) -> &'static [u8] {
    match effect {
        10 => &[2, 3],
        11 | 16 | 18 => &[0, 1],
        _ => &[],
    }
}

fn command(code: u8) -> Vec<u8> {
    let mut report = vec![0u8; REPORT_LEN];
    report[1] = CMD;
    report[2] = code;
    if matches!(code, READ | WRITE) {
        report[1 + PACKETS] = 1;
    }
    report
}

/// Only the lighting commands and a valid settings block may be sent.
pub fn assert_safe_write(report: &[u8]) -> Result<(), CoreError> {
    let is_command = [BEGIN, WRITE, READ, END, SAVE]
        .iter()
        .any(|&code| report == command(code));
    let is_settings =
        report.len() == REPORT_LEN && report[0] == 0 && validate_settings(&report[1..]).is_ok();
    if is_command || is_settings {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "пакет не входит в список разрешённых команд подсветки".into(),
        ))
    }
}

pub fn validate_settings(data: &[u8]) -> Result<(), CoreError> {
    let known = data.len() == PAYLOAD
        && data[MARKER..MARKER + 2] == [0xAA, 0x55]
        && (data[0] <= MAX_EFFECT || data[0] == CUSTOM_EFFECT)
        && data[MULTICOLOR] <= 1
        && data[BRIGHTNESS] <= MAX_LEVEL
        && data[SPEED] <= MAX_LEVEL
        && data[DIRECTION] <= MAX_DIRECTION;
    if known {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "неизвестный формат настроек подсветки; запись запрещена".into(),
        ))
    }
}

/// Erased flash: no software has stored lighting settings yet.
fn is_unset(data: &[u8]) -> bool {
    data.iter().all(|&b| b == 0xFF)
}

fn nearest(levels: &[u8], value: u8) -> u8 {
    (0..levels.len())
        .min_by_key(|&i| levels[i].abs_diff(value))
        .unwrap_or(0) as u8
}

fn parse(data: &[u8]) -> DeviceSnapshot {
    let unset = is_unset(data);
    if unset || data[0] == 0 {
        return DeviceSnapshot {
            // Unknown settings are shown as a plain light rather than as "off".
            mode: u8::from(unset),
            brightness: None,
            speed: None,
            game: false,
            color: None,
        };
    }
    DeviceSnapshot {
        mode: data[0],
        brightness: Some(nearest(&BRIGHTNESS_LEVELS, data[BRIGHTNESS])),
        speed: Some(nearest(&SPEED_LEVELS, data[SPEED]) + 1),
        game: false,
        color: (data[MULTICOLOR] == 0)
            .then(|| Rgb::new(data[COLOR], data[COLOR + 1], data[COLOR + 2])),
    }
}

/// Settings used when the keyboard has never stored any.
fn fresh_settings() -> Vec<u8> {
    let mut data = vec![0u8; PAYLOAD];
    data[BRIGHTNESS] = MAX_LEVEL;
    data[SPEED] = SPEED_LEVELS[2];
    data[MARKER..MARKER + 2].copy_from_slice(&[0xAA, 0x55]);
    data
}

fn build(current: &[u8], lighting: &Lighting) -> Result<Vec<u8>, CoreError> {
    let mut next = if is_unset(current) {
        fresh_settings()
    } else {
        current.to_vec()
    };
    next[0] = lighting.mode;
    if lighting.mode == 0 {
        return Ok(next);
    }
    let effect = EFFECTS
        .iter()
        .find(|e| e.id == lighting.mode)
        .ok_or_else(|| {
            CoreError::Unsupported(format!(
                "эффект {} не поддерживается этой клавиатурой",
                lighting.mode
            ))
        })?;
    next[BRIGHTNESS] = BRIGHTNESS_LEVELS[usize::from(lighting.brightness.min(4))];
    if effect.speed {
        next[SPEED] = SPEED_LEVELS[usize::from(lighting.speed.clamp(1, 4) - 1)];
    }
    next[MULTICOLOR] = u8::from(!effect.color);
    if effect.color {
        let Rgb { r, g, b } = lighting.color;
        next[COLOR..COLOR + 3].copy_from_slice(&[r, g, b]);
    }
    let allowed = directions(effect.id);
    if !allowed.is_empty() && !allowed.contains(&next[DIRECTION]) {
        next[DIRECTION] = allowed[0];
    }
    Ok(next)
}

pub struct SessionKt68<T: FeatureIo> {
    key: String,
    io: T,
}

impl<T: FeatureIo> SessionKt68<T> {
    pub fn connect(key: String, io: T) -> Result<Self, CoreError> {
        let mut session = Self { key, io };
        session.read_settings()?;
        Ok(session)
    }

    fn send(&mut self, report: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(report)?;
        self.io.wait(PAUSE);
        self.io.send(report)?;
        self.io.wait(PAUSE);
        Ok(())
    }

    fn receive(&mut self) -> Result<Vec<u8>, CoreError> {
        let mut buffer = vec![0u8; REPORT_LEN];
        let n = self.io.receive(&mut buffer)?;
        if n != REPORT_LEN {
            return Err(CoreError::Protocol(format!(
                "неожиданный ответ клавиатуры ({n} байт)"
            )));
        }
        Ok(buffer[1..].to_vec())
    }

    /// Sends a command and waits for its acknowledgement, repeating it once.
    /// `WRITE` is never repeated: the next packet after it is taken as settings.
    fn run(&mut self, code: u8) -> Result<Vec<u8>, CoreError> {
        let attempts = if code == WRITE { 1 } else { ATTEMPTS };
        for _ in 0..attempts {
            self.send(&command(code))?;
            let reply = self.receive()?;
            if reply[0] == CMD && reply[ACK] == ACK_OK {
                return Ok(reply);
            }
        }
        Err(CoreError::Protocol(format!(
            "клавиатура не подтвердила команду {code:02x}"
        )))
    }

    /// Finishes a transfer and compares the byte sum reported by the firmware.
    fn finish(&mut self, data: &[u8]) -> Result<(), CoreError> {
        let reply = self.run(END)?;
        let expected: u32 = data.iter().map(|&b| u32::from(b)).sum();
        if reply[CHECKSUM..CHECKSUM + 4] == expected.to_le_bytes() {
            Ok(())
        } else {
            Err(CoreError::Protocol(
                "контрольная сумма настроек подсветки не совпала".into(),
            ))
        }
    }

    fn read_settings(&mut self) -> Result<Vec<u8>, CoreError> {
        self.run(BEGIN)?;
        self.run(READ)?;
        self.io.wait(PAUSE);
        let data = self.receive()?;
        self.finish(&data)?;
        if !is_unset(&data) {
            validate_settings(&data)?;
        }
        Ok(data)
    }

    fn write_settings(&mut self, data: &[u8]) -> Result<ApplyResult, CoreError> {
        validate_settings(data)?;
        self.run(BEGIN)?;
        self.run(WRITE)?;
        self.send(&[&[0], data].concat())?;
        self.finish(data)?;
        self.run(SAVE)?;
        let after = self.read_settings()?;
        Ok(ApplyResult {
            state: parse(&after),
            verified: after == data,
        })
    }
}

impl<T: FeatureIo> KeyboardSession for SessionKt68<T> {
    fn key(&self) -> &str {
        &self.key
    }

    fn identified_model(&self) -> Option<&'static str> {
        Some(MODEL_ID)
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        let data = self.read_settings()?;
        let state = parse(&data);
        Ok(([SNAPSHOT_MAGIC.as_slice(), &data].concat(), state))
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        let current = self.read_settings()?;
        let next = build(&current, lighting)?;
        // Written even when unchanged: Fn keys may have altered the light without
        // changing the stored settings that this protocol can read.
        self.write_settings(&next)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        let data = original
            .strip_prefix(SNAPSHOT_MAGIC.as_slice())
            .ok_or_else(|| {
                CoreError::Protocol(
                    "сохранённое состояние относится к другой клавиатуре; восстановление запрещено"
                        .into(),
                )
            })?;
        if is_unset(data) {
            return Err(CoreError::Unsupported(
                "исходные настройки подсветки на клавиатуре не были сохранены".into(),
            ));
        }
        self.write_settings(data)
    }
}

#[cfg(test)]
#[path = "protocol_kt68_tests.rs"]
mod tests;
