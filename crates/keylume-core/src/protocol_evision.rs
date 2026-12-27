//! Lighting protocol of the Machenike K500F-B81W (320f:511b).
//!
//! Interrupt reports of 64 bytes with report ID 4. The keyboard stores several
//! profiles of 64 bytes; only the eight lighting bytes of the active one are
//! read and written, everything else in the profile is left alone.

use std::time::Duration;

use crate::driver::KeyboardSession;
use crate::error::CoreError;
use crate::model::{ApplyResult, DeviceSnapshot, EffectInfo, Lighting, Rgb};
use crate::protocol_witmod::ReportIo;

pub const MODEL_ID: &str = "k500f-b81w";
pub const PACKET_LEN: usize = 64;

const REPORT_ID: u8 = 4;
const CHECKSUM: usize = 1;
const COMMAND: usize = 3;
const LENGTH: usize = 4;
const OFFSET: usize = 5;
const STATUS: usize = 7;
const DATA: usize = 8;

const BEGIN: u8 = 1;
const END: u8 = 2;
const READ: u8 = 5;
const WRITE: u8 = 6;
const ERRORS: [u8; 2] = [0xFE, 0xFF];

const PROFILE_SIZE: u16 = 64;
const MAX_PROFILE: u8 = 2;

/// Lighting block, relative to the second byte of a profile.
const LIGHTING_LEN: usize = 8;
const BRIGHTNESS: usize = 1;
const SPEED: usize = 2;
const MULTICOLOR: usize = 4;
const COLOR: usize = 5;

const HARDWARE_OFF: u8 = 20;
const HARDWARE_SCAN: u8 = 16;
const MAX_MODE: u8 = 30;
const MAX_LEVEL: u8 = 5;
/// Speed is stored inverted: 0 is the fastest.
const SPEED_LEVELS: [u8; 4] = [4, 3, 1, 0];

const TIMEOUT: Duration = Duration::from_millis(500);
/// Unrelated reports tolerated while waiting for a reply.
const MAX_SKIPPED: usize = 16;
const SNAPSHOT_MAGIC: &[u8; 8] = b"KLEVIS01";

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

/// The vendor's custom, audio and screen colour modes need the running
/// application and are not offered.
pub const EFFECTS: &[EffectInfo] = &[
    effect(1, "Постоянный свет", "Static", false, true, "fixed"),
    effect(2, "Дыхание", "Breath", true, true, "breathe"),
    effect(3, "Радуга", "Mix color", true, false, "rainbow"),
    effect(4, "Вспышка", "Traverse", true, true, "flash"),
    effect(5, "Капли дождя", "Rain", true, true, "drops"),
    effect(6, "Круги на воде", "Stone", true, true, "ripples"),
    effect(7, "Мерцание звёзд", "Stars", true, true, "stars"),
    effect(8, "Растворение", "Reaction", true, true, "shadow"),
    effect(9, "Поток", "Flow", true, true, "stream"),
    effect(10, "Волна", "Wave", true, true, "sine"),
    effect(11, "Взрыв", "Cartoon", true, true, "collision"),
    effect(12, "Синусоида", "Wave bar", true, true, "sine"),
    effect(13, "Вращающийся шторм", "Vortex", true, true, "storm"),
    effect(14, "Цветной водопад", "Roll", true, false, "waterfall"),
    effect(15, "Расцветание", "Firework", true, false, "blossom"),
    effect(16, "Сканирование", "Scan", false, true, "scan"),
    effect(18, "Гонка", "Speed", false, false, "snake"),
];

fn packet(command: u8, offset: u16, len: usize, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; PACKET_LEN];
    out[0] = REPORT_ID;
    out[COMMAND] = command;
    out[LENGTH] = len as u8;
    out[OFFSET..OFFSET + 2].copy_from_slice(&offset.to_le_bytes());
    out[DATA..DATA + data.len()].copy_from_slice(data);
    let sum: u16 = out[COMMAND..].iter().map(|&b| u16::from(b)).sum();
    out[CHECKSUM..CHECKSUM + 2].copy_from_slice(&sum.to_le_bytes());
    out
}

/// Replies also reach other programs, so a reply for a different address is
/// not ours. Firmware that leaves the address empty is accepted.
fn answers(report: &[u8], reply: &[u8]) -> bool {
    reply.len() == PACKET_LEN
        && reply[0] == REPORT_ID
        && reply[COMMAND] == report[COMMAND]
        && (reply[LENGTH..STATUS] == report[LENGTH..STATUS] || reply[LENGTH..STATUS] == [0; 3])
}

fn lighting_offset(profile: u8) -> u16 {
    u16::from(profile) * PROFILE_SIZE + 1
}

/// Only reads of the lighting block, its validated write and the transaction
/// markers may be sent.
pub fn assert_safe_write(report: &[u8]) -> Result<(), CoreError> {
    let is_marker = [BEGIN, END].iter().any(|&c| report == packet(c, 0, 0, &[]));
    let is_block = || {
        (0..=MAX_PROFILE).any(|profile| {
            let offset = lighting_offset(profile);
            let data = &report[DATA..DATA + LIGHTING_LEN];
            report == packet(READ, offset, LIGHTING_LEN, &[])
                || (report == packet(WRITE, offset, LIGHTING_LEN, data)
                    && validate_block(data).is_ok())
        })
    };
    let allowed = report.len() == PACKET_LEN
        && (is_marker || report == packet(READ, 0, 1, &[]) || is_block());
    if allowed {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "пакет не входит в список разрешённых команд подсветки".into(),
        ))
    }
}

fn validate_block(data: &[u8]) -> Result<(), CoreError> {
    let known = data.len() == LIGHTING_LEN
        && (1..=MAX_MODE).contains(&data[0])
        && data[BRIGHTNESS] <= MAX_LEVEL
        && data[SPEED] <= MAX_LEVEL
        && data[MULTICOLOR] <= 1;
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

fn parse(data: &[u8]) -> DeviceSnapshot {
    if data[0] == HARDWARE_OFF {
        return DeviceSnapshot {
            mode: 0,
            brightness: None,
            speed: None,
            game: false,
            color: None,
        };
    }
    let nearest = (0..SPEED_LEVELS.len())
        .min_by_key(|&i| SPEED_LEVELS[i].abs_diff(data[SPEED]))
        .unwrap_or(0);
    let colored = data[MULTICOLOR] == 0 && effect_info(data[0]).is_some_and(|e| e.color);
    DeviceSnapshot {
        mode: data[0],
        brightness: Some(data[BRIGHTNESS].saturating_sub(1)),
        speed: Some(nearest as u8 + 1),
        game: false,
        color: colored.then(|| Rgb::new(data[COLOR], data[COLOR + 1], data[COLOR + 2])),
    }
}

fn build(current: &[u8], lighting: &Lighting) -> Result<Vec<u8>, CoreError> {
    let mut next = current.to_vec();
    if lighting.mode == 0 {
        next[0] = HARDWARE_OFF;
        return Ok(next);
    }
    let effect = effect_info(lighting.mode).ok_or_else(|| {
        CoreError::Unsupported(format!(
            "эффект {} не поддерживается этой клавиатурой",
            lighting.mode
        ))
    })?;
    next[0] = effect.id;
    next[BRIGHTNESS] = lighting.brightness.min(MAX_LEVEL - 1) + 1;
    if effect.speed {
        next[SPEED] = SPEED_LEVELS[usize::from(lighting.speed.clamp(1, 4) - 1)];
    } else if effect.id == HARDWARE_SCAN {
        // The vendor application always sends this value with the scan effect.
        next[SPEED] = 1;
    }
    if effect.color {
        let Rgb { r, g, b } = lighting.color;
        next[MULTICOLOR] = 0;
        next[COLOR..COLOR + 3].copy_from_slice(&[r, g, b]);
    }
    Ok(next)
}

pub struct SessionEvision<T: ReportIo> {
    key: String,
    io: T,
}

impl<T: ReportIo> SessionEvision<T> {
    pub fn connect(key: String, io: T) -> Result<Self, CoreError> {
        let mut session = Self { key, io };
        session.read_block()?;
        Ok(session)
    }

    /// Sends a command and returns the data of the reply that echoes it.
    fn run(&mut self, report: &[u8]) -> Result<Vec<u8>, CoreError> {
        assert_safe_write(report)?;
        for _ in 0..MAX_SKIPPED {
            if self.io.read(Duration::ZERO)?.is_none() {
                break;
            }
        }
        self.io.write(report)?;
        for _ in 0..MAX_SKIPPED {
            let Some(reply) = self.io.read(TIMEOUT)? else {
                break;
            };
            if !answers(report, &reply) {
                continue;
            }
            if ERRORS.contains(&reply[STATUS]) {
                return Err(CoreError::Protocol(format!(
                    "клавиатура отклонила команду {:02x}",
                    report[COMMAND]
                )));
            }
            return Ok(reply[DATA..].to_vec());
        }
        Err(CoreError::Protocol(
            "клавиатура не ответила на команду подсветки".into(),
        ))
    }

    fn active_profile(&mut self) -> Result<u8, CoreError> {
        let profile = self.run(&packet(READ, 0, 1, &[]))?[0];
        if profile > MAX_PROFILE {
            return Err(CoreError::Protocol(format!(
                "неизвестный номер профиля {profile}; запись запрещена"
            )));
        }
        Ok(profile)
    }

    fn read_block(&mut self) -> Result<(u8, Vec<u8>), CoreError> {
        let profile = self.active_profile()?;
        let reply = self.run(&packet(READ, lighting_offset(profile), LIGHTING_LEN, &[]))?;
        let data = reply[..LIGHTING_LEN].to_vec();
        validate_block(&data)?;
        Ok((profile, data))
    }

    fn write_block(&mut self, profile: u8, data: &[u8]) -> Result<ApplyResult, CoreError> {
        validate_block(data)?;
        let write = packet(WRITE, lighting_offset(profile), LIGHTING_LEN, data);
        let written = self
            .run(&packet(BEGIN, 0, 0, &[]))
            .and_then(|_| self.run(&write));
        // The transaction is closed even when opening it or the write failed.
        let closed = self.run(&packet(END, 0, 0, &[]));
        written?;
        closed?;
        let (after_profile, after) = self.read_block()?;
        Ok(ApplyResult {
            state: parse(&after),
            verified: after_profile == profile && after == data,
        })
    }
}

impl<T: ReportIo> KeyboardSession for SessionEvision<T> {
    fn key(&self) -> &str {
        &self.key
    }

    fn identified_model(&self) -> Option<&'static str> {
        Some(MODEL_ID)
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        let (profile, data) = self.read_block()?;
        let state = parse(&data);
        Ok((
            [SNAPSHOT_MAGIC.as_slice(), &[profile], &data].concat(),
            state,
        ))
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        let (profile, current) = self.read_block()?;
        let next = build(&current, lighting)?;
        self.write_block(profile, &next)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        let foreign = || {
            CoreError::Protocol(
                "сохранённое состояние относится к другой клавиатуре; восстановление запрещено"
                    .into(),
            )
        };
        let saved = original
            .strip_prefix(SNAPSHOT_MAGIC.as_slice())
            .ok_or_else(foreign)?;
        let (&profile, data) = saved.split_first().ok_or_else(foreign)?;
        if self.active_profile()? != profile {
            return Err(CoreError::Unsupported(format!(
                "исходная подсветка сохранена для профиля {}; переключите клавиатуру на него и повторите",
                u16::from(profile) + 1
            )));
        }
        self.write_block(profile, data)
    }
}

#[cfg(test)]
#[path = "protocol_evision_tests.rs"]
mod tests;
