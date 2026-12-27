//! Lighting protocol of the magnetic Machenike K500-M61 and K500-M81.
//!
//! Derived from the official applications and their `witmodSdk.dll`. The same
//! controller is used by keyboards of many brands, so a keyboard is accepted
//! only when it reports the HID name shipped with the Machenike packages.

use std::time::Duration;

use crate::catalog;
use crate::driver::KeyboardSession;
use crate::error::CoreError;
use crate::model::{
    ApplyResult, CatalogDevice, DeviceSnapshot, EffectInfo, Lighting, Rgb, SupportTier,
};

pub const PACKET_LEN: usize = 64;
const DATA: usize = 6;

const CMD_LIGHTING: u8 = 0x07;
const CMD_EFFECT_LIST: u8 = 0x0A;
const CMD_IDENTITY: u8 = 0x0D;
const WRITE: u8 = 0;
const READ: u8 = 1;

const LIGHTING_LEN: usize = 14;
const EFFECT: usize = 0;
const BRIGHTNESS: usize = 1;
const SPEED: usize = 2;
const COLOR: usize = 3;
const DIRECTION: usize = 9;
const COLOR_MODE: usize = 10;
const SINGLE_COLOR: u8 = 0;

const STATIC_LIGHT: u8 = 0;
const MAX_EFFECT: u8 = 16;
const MUSIC_EFFECT: u8 = 100;
const MAX_DIRECTION: u8 = 7;
const MAX_LEVELS: u8 = 20;

const REPLY_TIMEOUT: Duration = Duration::from_millis(1000);
const DRAIN_TIMEOUT: Duration = Duration::from_millis(60);
const MAX_SKIPPED: usize = 16;

const SNAPSHOT_MAGIC: &[u8; 8] = b"KLWITMD1";

/// HID name reported by the firmware and the matching catalog model.
const MODELS: &[(&str, &str)] = &[
    ("7153_AUSXYXNHJHERGB", "k500-m61"),
    ("7272USZAXNHJHERGB", "k500-m81"),
];

/// Models whose exact USB id is not known; they are recognised by HID name.
pub const MODEL_IDS: &[&str] = &["k500-m61", "k500-m81"];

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

/// Keylume ids are the hardware ids plus one, because zero means "off".
pub const EFFECTS: &[EffectInfo] = &[
    effect(1, "Постоянный свет", "Static", false, true, "fixed"),
    effect(2, "Дыхание", "Breath", true, true, "breathe"),
    effect(3, "Волна", "Wave", true, true, "sine"),
    effect(4, "Неон", "Neon", true, false, "perfect"),
    effect(5, "Радар", "Radar", true, true, "windmill"),
    effect(6, "Змейка", "Snake", true, true, "snake"),
    effect(7, "Реакция на нажатие", "Reactive", true, true, "reaction"),
    effect(8, "Северное сияние", "Aurora", true, false, "rainbow"),
    effect(9, "Волны от нажатия", "Ripple", true, true, "ripples"),
    effect(10, "Мерцание", "Twinkle", true, true, "stars"),
    effect(12, "Перекрестие", "Cross", true, true, "collision"),
    effect(15, "Волны", "Auto Ripple", true, true, "ripples"),
    effect(16, "Полосы", "Striation", true, true, "scan"),
    effect(17, "Фейерверк", "Fireworks", true, true, "blossom"),
];

/// Directions the vendor application offers for an effect; empty when hidden.
fn directions(hardware: u8) -> &'static [u8] {
    match hardware {
        2 => &[0, 1, 2, 3, 4, 5],
        4 | 5 | 15 => &[6, 7],
        7 => &[4, 5],
        _ => &[],
    }
}

/// Interrupt reports. Implemented by HID and by simulated keyboards in tests.
pub trait ReportIo {
    fn write(&mut self, packet: &[u8]) -> Result<(), CoreError>;
    /// Returns `None` when nothing arrived before the timeout.
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, CoreError>;
}

fn packet(report_id: u8, command: u8, action: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; PACKET_LEN];
    out[0] = report_id;
    out[1] = command;
    out[2] = action;
    out[5] = data.len() as u8;
    out[DATA..DATA + data.len()].copy_from_slice(data);
    out
}

/// Only identification, two reads and the lighting block may be sent.
pub fn assert_safe_write(data: &[u8]) -> Result<(), CoreError> {
    let denied =
        || CoreError::Protocol("пакет не входит в список разрешённых команд подсветки".into());
    if data.len() != PACKET_LEN || !matches!(data[0], 1 | 6) || data[3] != 0 || data[4] != 0 {
        return Err(denied());
    }
    let length = usize::from(data[5]);
    match (data[1], data[2], length) {
        (CMD_IDENTITY, 0, 0) | (CMD_EFFECT_LIST, 0, 0) | (CMD_LIGHTING, READ, 0)
            if data[DATA..].iter().all(|&b| b == 0) =>
        {
            Ok(())
        }
        (CMD_LIGHTING, WRITE, LIGHTING_LEN)
            if data[DATA + LIGHTING_LEN..].iter().all(|&b| b == 0) =>
        {
            validate_lighting(&data[DATA..DATA + LIGHTING_LEN]).map_err(|_| denied())
        }
        _ => Err(denied()),
    }
}

pub fn validate_lighting(block: &[u8]) -> Result<(), CoreError> {
    let known = block.len() == LIGHTING_LEN
        && (block[EFFECT] <= MAX_EFFECT || block[EFFECT] == MUSIC_EFFECT)
        && block[BRIGHTNESS] < MAX_LEVELS
        && block[SPEED] < MAX_LEVELS
        && block[DIRECTION] <= MAX_DIRECTION
        && block[COLOR_MODE] <= 1;
    if known {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "неизвестный формат настроек подсветки; запись запрещена".into(),
        ))
    }
}

pub fn model_for_reply(reply: &[u8]) -> Option<&'static CatalogDevice> {
    let text = reply.get(DATA..)?;
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    let text = std::str::from_utf8(&text[..end]).ok()?;
    let id = text
        .split(|c: char| matches!(c, ',' | ':' | ';') || c.is_whitespace())
        .find_map(|word| MODELS.iter().find(|(name, _)| *name == word))
        .map(|(_, id)| *id)?;
    catalog::device_by_id(id).filter(|d| d.support != SupportTier::Cataloged)
}

/// Effects and level counts reported by the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Features {
    effects: Vec<u8>,
    brightness_levels: u8,
    speed_levels: u8,
}

fn parse_features(reply: &[u8]) -> Result<Features, CoreError> {
    let unknown = || CoreError::Protocol("клавиатура вернула неизвестный список эффектов".into());
    let is_marker = |b: &u8| matches!(b, 0x5A | 0xA5);
    let data = reply.get(DATA..).ok_or_else(unknown)?;
    let end = data.iter().position(is_marker).ok_or_else(unknown)?;
    let tail = &data[end..];
    let start = tail
        .iter()
        .position(|b| !is_marker(b))
        .ok_or_else(unknown)?;
    let (brightness_levels, speed_levels) = match tail[start..] {
        [b, s, ..] if (2..=MAX_LEVELS).contains(&b) && (2..=MAX_LEVELS).contains(&s) => (b, s),
        _ => return Err(unknown()),
    };
    let effects = data[..end].to_vec();
    if !effects.contains(&STATIC_LIGHT) {
        return Err(unknown());
    }
    Ok(Features {
        effects,
        brightness_levels,
        speed_levels,
    })
}

/// Spreads `step` (0..=steps) over `0..levels`.
fn to_hardware(step: u8, steps: u8, levels: u8) -> u8 {
    let (step, steps, top) = (u16::from(step), u16::from(steps), u16::from(levels - 1));
    ((step * top * 2 + steps) / (steps * 2)) as u8
}

fn from_hardware(value: u8, steps: u8, levels: u8) -> u8 {
    (0..=steps)
        .min_by_key(|&step| to_hardware(step, steps, levels).abs_diff(value))
        .unwrap_or(0)
}

fn parse(block: &[u8], features: &Features) -> DeviceSnapshot {
    let rgb = Rgb::new(block[COLOR], block[COLOR + 1], block[COLOR + 2]);
    let single = block[EFFECT] == STATIC_LIGHT || block[COLOR_MODE] == SINGLE_COLOR;
    if block[EFFECT] == STATIC_LIGHT && rgb == Rgb::new(0, 0, 0) {
        return DeviceSnapshot {
            mode: 0,
            brightness: None,
            speed: None,
            game: false,
            color: None,
        };
    }
    let mode = block[EFFECT] + 1;
    let has_color = EFFECTS.iter().any(|e| e.id == mode && e.color);
    DeviceSnapshot {
        mode,
        brightness: Some(from_hardware(
            block[BRIGHTNESS],
            4,
            features.brightness_levels,
        )),
        speed: Some(from_hardware(block[SPEED], 3, features.speed_levels) + 1),
        game: false,
        color: (single && has_color).then_some(rgb),
    }
}

fn build(current: &[u8], lighting: &Lighting, features: &Features) -> Result<Vec<u8>, CoreError> {
    let mut next = current.to_vec();
    if lighting.mode == 0 {
        // The firmware has no "off" effect: a black static light is dark.
        next[EFFECT] = STATIC_LIGHT;
        next[COLOR..COLOR + 3].fill(0);
        next[COLOR_MODE] = SINGLE_COLOR;
        return Ok(next);
    }
    let effect = EFFECTS
        .iter()
        .find(|e| e.id == lighting.mode && features.effects.contains(&(e.id - 1)))
        .ok_or_else(|| {
            CoreError::Unsupported("этот эффект не поддерживается подключённой клавиатурой".into())
        })?;
    let hardware = effect.id - 1;
    next[EFFECT] = hardware;
    next[BRIGHTNESS] = to_hardware(lighting.brightness.min(4), 4, features.brightness_levels);
    if effect.speed {
        next[SPEED] = to_hardware(lighting.speed.clamp(1, 4) - 1, 3, features.speed_levels);
    }
    if effect.color {
        let Rgb { r, g, b } = lighting.color;
        next[COLOR..COLOR + 3].copy_from_slice(&[r, g, b]);
        next[COLOR_MODE] = SINGLE_COLOR;
    }
    let allowed = directions(hardware);
    if !allowed.is_empty() && !allowed.contains(&next[DIRECTION]) {
        next[DIRECTION] = allowed[0];
    }
    Ok(next)
}

pub struct SessionWitmod<T: ReportIo> {
    key: String,
    io: T,
    report_id: u8,
    model: &'static CatalogDevice,
    features: Features,
}

fn query<T: ReportIo>(
    io: &mut T,
    report_id: u8,
    command: u8,
    action: u8,
) -> Result<Vec<u8>, CoreError> {
    let request = packet(report_id, command, action, &[]);
    assert_safe_write(&request)?;
    drain(io)?;
    io.write(&request)?;
    wait_reply(io, command)?.ok_or_else(|| CoreError::StateRead("нет ответа на запрос".into()))
}

fn wait_reply<T: ReportIo>(io: &mut T, command: u8) -> Result<Option<Vec<u8>>, CoreError> {
    for _ in 0..MAX_SKIPPED {
        match io.read(REPLY_TIMEOUT)? {
            Some(reply) if reply.len() == PACKET_LEN && reply[1] == command => {
                return Ok(Some(reply))
            }
            Some(_) => continue,
            None => break,
        }
    }
    Ok(None)
}

/// Discards replies left over from earlier commands.
fn drain<T: ReportIo>(io: &mut T) -> Result<(), CoreError> {
    for _ in 0..MAX_SKIPPED {
        if io.read(DRAIN_TIMEOUT)?.is_none() {
            break;
        }
    }
    Ok(())
}

fn identify<T: ReportIo>(io: &mut T, report_id: u8) -> Result<&'static CatalogDevice, CoreError> {
    let reply = query(io, report_id, CMD_IDENTITY, 0)?;
    model_for_reply(&reply).ok_or_else(|| {
        CoreError::Unsupported(
            "магнитная клавиатура не распознана; запись подсветки закрыта".into(),
        )
    })
}

impl<T: ReportIo> SessionWitmod<T> {
    pub fn connect(key: String, mut io: T, report_id: u8) -> Result<Self, CoreError> {
        let model = identify(&mut io, report_id)?;
        let features = parse_features(&query(&mut io, report_id, CMD_EFFECT_LIST, 0)?)?;
        Ok(Self {
            key,
            io,
            report_id,
            model,
            features,
        })
    }

    fn confirm_identity(&mut self) -> Result<(), CoreError> {
        if identify(&mut self.io, self.report_id)?.id == self.model.id {
            Ok(())
        } else {
            Err(CoreError::Unsupported(
                "подключена другая клавиатура; запись запрещена".into(),
            ))
        }
    }

    fn read_block(&mut self) -> Result<Vec<u8>, CoreError> {
        let reply = query(&mut self.io, self.report_id, CMD_LIGHTING, READ)?;
        let block = reply[DATA..DATA + LIGHTING_LEN].to_vec();
        validate_lighting(&block)?;
        Ok(block)
    }

    fn write_block(&mut self, block: &[u8]) -> Result<ApplyResult, CoreError> {
        validate_lighting(block)?;
        let request = packet(self.report_id, CMD_LIGHTING, WRITE, block);
        assert_safe_write(&request)?;
        self.io.write(&request)?;
        // The acknowledgement has the opcode of a read reply: take it before reading back.
        wait_reply(&mut self.io, CMD_LIGHTING)?;
        let after = self.read_block()?;
        Ok(ApplyResult {
            state: parse(&after, &self.features),
            verified: after == block,
        })
    }
}

impl<T: ReportIo> KeyboardSession for SessionWitmod<T> {
    fn key(&self) -> &str {
        &self.key
    }

    fn identified_model(&self) -> Option<&'static str> {
        Some(self.model.id)
    }

    fn supported_effects(&self) -> Option<Vec<u8>> {
        Some(
            EFFECTS
                .iter()
                .map(|e| e.id)
                .filter(|id| self.features.effects.contains(&(id - 1)))
                .collect(),
        )
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        let block = self.read_block()?;
        let state = parse(&block, &self.features);
        let raw = [SNAPSHOT_MAGIC.as_slice(), &block, self.model.id.as_bytes()].concat();
        Ok((raw, state))
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        self.confirm_identity()?;
        let current = self.read_block()?;
        let next = build(&current, lighting, &self.features)?;
        self.write_block(&next)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        let body = SNAPSHOT_MAGIC.len();
        if original.len() < body + LIGHTING_LEN
            || !original.starts_with(SNAPSHOT_MAGIC)
            || &original[body + LIGHTING_LEN..] != self.model.id.as_bytes()
        {
            return Err(CoreError::Protocol(
                "сохранённое состояние относится к другой клавиатуре; восстановление запрещено"
                    .into(),
            ));
        }
        self.confirm_identity()?;
        self.write_block(&original[body..body + LIGHTING_LEN])
    }
}

#[cfg(test)]
#[path = "protocol_witmod_tests.rs"]
mod tests;
