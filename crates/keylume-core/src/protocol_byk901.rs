//! Sinowealth 258a:013b and 258a:002a wired lighting protocol (white backlight).
//!
//! Derived from the official Machenike drivers for K500B-B87, KZ75, KZ104,
//! K500-B84 and K500F-B81 Wired White. The whole lighting state is one feature
//! report. The keyboards return no usable model identifier, so the user selects
//! the model, and 258a:002a models number their effects differently.

use std::time::Duration;

use crate::driver::{validate_layout_choice, KeyboardSession};
use crate::error::CoreError;
use crate::model::{ApplyResult, DeviceSnapshot, EffectInfo, Lighting};
use crate::protocol_010c::FeatureIo;

pub const REPORT_ID: u8 = 0x0A;
/// Report ID followed by 41 data bytes.
pub const REPORT_LEN: usize = 42;

const EFFECT: usize = 1;
const SPEED: usize = 3;
const BRIGHTNESS: usize = 4;
const MAX_LEVEL: u8 = 5;
const MAX_EFFECT: u8 = 30;

const SETTLE: Duration = Duration::from_millis(20);
const RETRY: Duration = Duration::from_millis(200);
const ATTEMPTS: u32 = 3;

const SNAPSHOT_MAGIC: &[u8; 8] = b"KLBYK901";
const SNAPSHOT_LEN: usize = SNAPSHOT_MAGIC.len() + 1 + REPORT_LEN;

/// Hardware levels used for Keylume's five brightness steps.
const BRIGHTNESS_LEVELS: [u8; 5] = [0, 1, 3, 4, 5];
/// Hardware levels used for Keylume's four speed steps. The hardware counts down.
const SPEED_LEVELS: [u8; 4] = [5, 4, 2, 1];

const fn effect(
    id: u8,
    name: &'static str,
    original: &'static str,
    speed: bool,
    brightness: bool,
    animation: &'static str,
) -> EffectInfo {
    EffectInfo {
        id,
        name,
        original,
        speed,
        brightness,
        color: false,
        animation,
    }
}

/// Effects shared by every known 258a:013b model.
pub const EFFECTS_013B: &[EffectInfo] = &[
    effect(1, "Постоянный свет", "Steady", false, true, "fixed"),
    effect(2, "Дыхание", "Respire", true, true, "breathe"),
    effect(3, "Реакция на нажатие", "Reaction", true, true, "reaction"),
    effect(4, "Неоновый поток", "Neon stream", true, true, "stream"),
    effect(
        5,
        "Бегущая полоса",
        "Horizontal running horse",
        true,
        false,
        "scan",
    ),
    effect(6, "Синусоида", "Sine wave", true, false, "sine"),
    effect(7, "Ретро-змейка", "Retro snake", true, false, "snake"),
    effect(
        8,
        "Горный водопад",
        "Mountain waterfall",
        true,
        false,
        "waterfall",
    ),
    effect(
        9,
        "Круги на воде",
        "Dripping ripples",
        true,
        true,
        "ripples",
    ),
    effect(10, "Завеса дождя", "Raindrops curtain", true, true, "drops"),
    effect(
        11,
        "Ветряная мельница",
        "Rotating windmill",
        true,
        true,
        "windmill",
    ),
];

pub const EFFECTS_K500_B84: &[EffectInfo] = &[
    effect(7, "Постоянный свет", "Steady", false, true, "fixed"),
    effect(9, "Дыхание", "Breathing", true, true, "breathe"),
    effect(8, "Уходящая тень", "Shadow disappear", true, true, "shadow"),
    effect(5, "Неоновый поток", "Neon stream", true, false, "stream"),
    effect(2, "Ретро-змейка", "Retro snake", true, false, "snake"),
    effect(
        3,
        "Диагональная волна",
        "Diagonal transformation",
        true,
        false,
        "sine",
    ),
    effect(
        6,
        "Сияющие волны",
        "Ripples shining",
        true,
        false,
        "ripples",
    ),
    effect(
        16,
        "Бегущая змейка",
        "Serpentine horse race",
        true,
        true,
        "scan",
    ),
];

pub const EFFECTS_K500F_B81_WHITE: &[EffectInfo] = &[
    effect(1, "Постоянный свет", "Steady", false, true, "fixed"),
    effect(2, "Дыхание", "Breathing", true, true, "breathe"),
    effect(
        3,
        "Гаснет при нажатии",
        "Press and destroy",
        true,
        true,
        "reaction",
    ),
    effect(4, "Неоновый поток", "Neon stream", true, false, "stream"),
    effect(5, "Лента", "Streamer", true, false, "scan"),
    effect(
        6,
        "Текучий свет",
        "Flowing light and color",
        true,
        false,
        "waterfall",
    ),
    effect(7, "Яркая точка", "Brilliant point", true, false, "stars"),
    effect(8, "Вспышка", "Flash away", true, true, "flash"),
    effect(9, "Уходящая тень", "Shadow disappear", true, true, "shadow"),
    effect(
        10,
        "Сияющие волны",
        "Ripples shining",
        true,
        true,
        "ripples",
    ),
    effect(11, "Цветение", "Rich and honored", true, true, "blossom"),
    effect(12, "Бегущая строка", "Marquee", true, true, "scan"),
    effect(
        13,
        "Вращающийся шторм",
        "Rotating storm",
        true,
        true,
        "storm",
    ),
    effect(
        14,
        "Бегущая змейка",
        "Serpentine horse race",
        true,
        true,
        "scan",
    ),
    effect(15, "Мерцание звёзд", "Stars twinkle", true, true, "stars"),
    effect(16, "Ретро-змейка", "Retro snake", true, true, "snake"),
    effect(
        17,
        "Диагональная волна",
        "Diagonal transformation",
        true,
        true,
        "sine",
    ),
    effect(18, "Синусоида", "Sine wave", false, true, "sine"),
];

/// Effect tables that depend on the model selected by the user.
pub static LAYOUT_EFFECTS_002A: &[(&str, &[EffectInfo])] = &[
    ("k500-b84", EFFECTS_K500_B84),
    ("k500f-b81-white", EFFECTS_K500F_B81_WHITE),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Variant {
    Pid013b = 1,
    Pid002a = 2,
}

impl Variant {
    fn effects_for(self, layout_id: Option<&str>) -> Result<&'static [EffectInfo], CoreError> {
        match self {
            Variant::Pid013b => Ok(EFFECTS_013B),
            Variant::Pid002a => LAYOUT_EFFECTS_002A
                .iter()
                .find(|(id, _)| Some(*id) == layout_id)
                .map(|(_, effects)| *effects)
                .ok_or_else(|| {
                    CoreError::Unsupported(
                        "сначала выберите модель клавиатуры: номера эффектов у моделей разные"
                            .into(),
                    )
                }),
        }
    }

    /// Only 258a:013b has a dedicated "off" effect. The others are switched off
    /// with a steady light at zero brightness.
    fn is_off(self, report: &[u8]) -> bool {
        match self {
            Variant::Pid013b => report[EFFECT] == 0,
            Variant::Pid002a => {
                report[BRIGHTNESS] == 0
                    && LAYOUT_EFFECTS_002A
                        .iter()
                        .any(|(_, effects)| effects[0].id == report[EFFECT])
            }
        }
    }
}

/// Accepts only the lighting report with values used by the vendor software.
pub fn assert_safe_write(report: &[u8]) -> Result<(), CoreError> {
    validate_report(report)
        .map_err(|_| CoreError::Protocol("отчёт не входит в список разрешённых записей".into()))
}

pub fn validate_report(report: &[u8]) -> Result<(), CoreError> {
    if report.len() != REPORT_LEN
        || report[0] != REPORT_ID
        || report[EFFECT] > MAX_EFFECT
        || report[SPEED] > MAX_LEVEL
        || report[BRIGHTNESS] > MAX_LEVEL
        // A device that is not ready, or not this keyboard, answers with an empty report.
        || report[1..].iter().all(|&b| b == 0)
    {
        return Err(CoreError::Protocol(
            "неизвестный формат настроек подсветки; запись запрещена".into(),
        ));
    }
    Ok(())
}

/// Index of the closest hardware level. The lower step wins a tie.
fn nearest(levels: &[u8], value: u8) -> u8 {
    (0..levels.len())
        .min_by_key(|&i| levels[i].abs_diff(value))
        .unwrap_or(0) as u8
}

fn parse(variant: Variant, report: &[u8]) -> DeviceSnapshot {
    if variant.is_off(report) {
        return DeviceSnapshot {
            mode: 0,
            brightness: None,
            speed: None,
            game: false,
            color: None,
        };
    }
    DeviceSnapshot {
        mode: report[EFFECT],
        brightness: Some(nearest(&BRIGHTNESS_LEVELS, report[BRIGHTNESS])),
        speed: Some(nearest(&SPEED_LEVELS, report[SPEED]) + 1),
        game: false,
        color: None,
    }
}

fn build(
    variant: Variant,
    current: &[u8],
    lighting: &Lighting,
    effects: &[EffectInfo],
) -> Result<Vec<u8>, CoreError> {
    let mut next = current.to_vec();
    if lighting.mode == 0 {
        match variant {
            Variant::Pid013b => next[EFFECT] = 0,
            Variant::Pid002a => {
                next[EFFECT] = effects[0].id;
                next[BRIGHTNESS] = 0;
            }
        }
        return Ok(next);
    }
    let chosen = effects
        .iter()
        .find(|e| e.id == lighting.mode)
        .ok_or_else(|| {
            CoreError::Unsupported(format!(
                "эффект {} не поддерживается этой клавиатурой",
                lighting.mode
            ))
        })?;
    next[EFFECT] = chosen.id;
    if chosen.speed {
        next[SPEED] = SPEED_LEVELS[usize::from(lighting.speed.clamp(1, 4) - 1)];
    }
    next[BRIGHTNESS] = if chosen.brightness {
        BRIGHTNESS_LEVELS[usize::from(lighting.brightness.min(4))]
    } else {
        MAX_LEVEL
    };
    Ok(next)
}

pub struct SessionByk901<T: FeatureIo> {
    key: String,
    io: T,
    variant: Variant,
}

impl<T: FeatureIo> SessionByk901<T> {
    /// Opens a session only if the collection answers with the lighting report.
    pub fn connect(key: String, io: T, variant: Variant) -> Result<Self, CoreError> {
        let mut session = Self { key, io, variant };
        session.read_report()?;
        Ok(session)
    }

    fn read_report(&mut self) -> Result<Vec<u8>, CoreError> {
        let mut last = CoreError::NotFound;
        for attempt in 0..ATTEMPTS {
            if attempt > 0 {
                self.io.wait(RETRY);
            }
            let mut buffer = vec![0u8; REPORT_LEN];
            buffer[0] = REPORT_ID;
            let result = self.io.receive(&mut buffer);
            self.io.wait(SETTLE);
            match result {
                Ok(REPORT_LEN) => match validate_report(&buffer) {
                    Ok(()) => return Ok(buffer),
                    Err(error) => last = error,
                },
                Ok(n) => {
                    last = CoreError::Protocol(format!("неожиданный ответ клавиатуры ({n} байт)"))
                }
                Err(error) => last = CoreError::StateRead(error.to_string()),
            }
        }
        Err(last)
    }

    fn write_report(&mut self, report: &[u8]) -> Result<ApplyResult, CoreError> {
        assert_safe_write(report)?;
        self.io.send(report)?;
        self.io.wait(SETTLE);
        let after = self.read_report()?;
        Ok(ApplyResult {
            state: parse(self.variant, &after),
            verified: after == report,
        })
    }
}

impl<T: FeatureIo> KeyboardSession for SessionByk901<T> {
    fn key(&self) -> &str {
        &self.key
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        let report = self.read_report()?;
        let state = parse(self.variant, &report);
        let raw = [SNAPSHOT_MAGIC.as_slice(), &[self.variant as u8], &report].concat();
        Ok((raw, state))
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        self.apply_with_layout(lighting, None)
    }

    fn apply_with_layout(
        &mut self,
        lighting: &Lighting,
        layout_id: Option<&str>,
    ) -> Result<ApplyResult, CoreError> {
        if let Some(layout_id) = layout_id {
            validate_layout_choice(&self.key, layout_id)?;
        }
        let effects = self.variant.effects_for(layout_id)?;
        let current = self.read_report()?;
        let next = build(self.variant, &current, lighting, effects)?;
        self.write_report(&next)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        let magic = SNAPSHOT_MAGIC.len();
        if original.len() != SNAPSHOT_LEN
            || !original.starts_with(SNAPSHOT_MAGIC)
            || original[magic] != self.variant as u8
        {
            return Err(CoreError::Protocol(
                "сохранённое состояние относится к другой клавиатуре; восстановление запрещено"
                    .into(),
            ));
        }
        // Only lighting returns: the polling rate may have been changed since.
        let saved = &original[magic + 1..];
        validate_report(saved)?;
        let mut next = self.read_report()?;
        for index in [EFFECT, SPEED, BRIGHTNESS] {
            next[index] = saved[index];
        }
        self.write_report(&next)
    }
}

#[cfg(test)]
#[path = "protocol_byk901_tests.rs"]
mod tests;
