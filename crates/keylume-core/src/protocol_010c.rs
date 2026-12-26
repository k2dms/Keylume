//! Sinowealth 258a:010c wired lighting protocol (vendor firmware family 24).
//!
//! Derived from the official Machenike drivers for K500 Pro-B94 and KG98.
//! Several other keyboards share these USB ids, so only the known device
//! identifiers below may receive lighting writes.

use std::time::Duration;

use crate::catalog;
use crate::driver::KeyboardSession;
use crate::error::CoreError;
use crate::model::{
    ApplyResult, CatalogDevice, DeviceSnapshot, EffectInfo, Lighting, Rgb, SupportTier,
};

pub const FRAME_LEN: usize = 520;
pub const CONFIG_LEN: usize = 128;
pub const COLORS_LEN: usize = 512;
const HEADER_LEN: usize = 8;
const REPORT_ID: u8 = 0x06;
const CMD_CONFIG: u8 = 0x04;
const CMD_COLORS: u8 = 0x0A;
const CMD_IDENTITY: u8 = 0x82;
const SNAPSHOT_MAGIC: &[u8; 8] = b"KL010C01";
const SNAPSHOT_LEN: usize = 8 + 6 + CONFIG_LEN + COLORS_LEN;

pub const ID_K500_PRO: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x00, 0xF8];
pub const ID_KG98: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x02, 0x1C];
pub const ID_K500_PRO_B94W: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x01, 0x72];
pub const ID_K600T: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x00, 0xDC];
pub const ID_KG75: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x01, 0x9C];

/// KG75 supports hardware brightness 0..=9; Keylume exposes five levels.
const KG75_BRIGHTNESS: [u8; 5] = [0, 2, 5, 7, 9];

/// Supported models offer hardware effects 1..=18, with the same ids and
/// options as the first 18 effects of the K500-B94.
pub const EFFECTS: &[EffectInfo] = catalog::EFFECTS.split_at(18).0;

pub fn model_for_identity(identity: &[u8]) -> Option<&'static CatalogDevice> {
    let id = [
        (ID_K500_PRO, "k500-pro"),
        (ID_KG98, "kg98"),
        (ID_K500_PRO_B94W, "k500-pro-b94w"),
        (ID_K600T, "k600t"),
        (ID_KG75, "kg75"),
    ]
    .iter()
    .find(|(id, _)| identity == id)
    .map(|(_, model)| *model)?;
    catalog::device_by_id(id).filter(|d| {
        d.vid == Some(catalog::VID_SINOWEALTH)
            && d.pid == Some(catalog::PID_010C)
            && matches!(d.support, SupportTier::Experimental | SupportTier::Verified)
    })
}

fn frame(command: u8, sub: u8, size: usize, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; FRAME_LEN];
    out[0] = REPORT_ID;
    out[1] = command;
    out[2] = sub;
    out[4] = 1;
    out[6..8].copy_from_slice(&(size as u16).to_le_bytes());
    out[HEADER_LEN..HEADER_LEN + data.len()].copy_from_slice(data);
    out
}

/// Only identification reads and the two lighting blocks are allowed.
pub fn assert_safe_write(data: &[u8]) -> Result<(), CoreError> {
    let denied = || {
        CoreError::Protocol("кадр 258a:010c не входит в список разрешённых команд подсветки".into())
    };
    if data.len() != FRAME_LEN
        || data[0] != REPORT_ID
        || data[3] != 0
        || data[4] != 1
        || data[5] != 0
    {
        return Err(denied());
    }
    let size = u16::from_le_bytes([data[6], data[7]]) as usize;
    match (data[1], data[2], size) {
        (CMD_IDENTITY, 1, 6) | (0x84, 0, CONFIG_LEN) | (0x8A, 0, COLORS_LEN) => {
            if data[HEADER_LEN..].iter().any(|&b| b != 0) {
                return Err(denied());
            }
        }
        (CMD_CONFIG, 0, CONFIG_LEN) => {
            validate_config(&data[HEADER_LEN..HEADER_LEN + CONFIG_LEN])?;
            if data[HEADER_LEN + CONFIG_LEN..].iter().any(|&b| b != 0) {
                return Err(denied());
            }
        }
        (CMD_COLORS, 0, COLORS_LEN) => {
            validate_colors(&data[HEADER_LEN..HEADER_LEN + COLORS_LEN])?;
        }
        _ => return Err(denied()),
    }
    Ok(())
}

fn has_marker(data: &[u8], len: usize) -> bool {
    data.len() == len && data[len - 2..] == [0x5A, 0xA5]
}

pub fn validate_config(config: &[u8]) -> Result<(), CoreError> {
    if !has_marker(config, CONFIG_LEN) {
        return Err(CoreError::Protocol(
            "неизвестный формат настроек подсветки 258a:010c; запись запрещена".into(),
        ));
    }
    let mode = config[10];
    if config[9] > 1 || (config[9] == 0 && !matches!(mode, 0..=18 | 21)) {
        return Err(CoreError::Protocol(format!(
            "неизвестный режим подсветки 258a:010c: {mode}"
        )));
    }
    Ok(())
}

pub fn validate_colors(colors: &[u8]) -> Result<(), CoreError> {
    if has_marker(colors, COLORS_LEN) {
        Ok(())
    } else {
        Err(CoreError::Protocol(
            "неизвестный формат таблицы цветов 258a:010c; запись запрещена".into(),
        ))
    }
}

fn color_offset(mode: u8, slot: u8) -> usize {
    mode as usize * 21 + slot as usize * 3
}

fn parse_model_state(
    identity: &[u8; 6],
    config: &[u8],
    colors: &[u8],
) -> Result<DeviceSnapshot, CoreError> {
    let mut state = parse_state(config, colors)?;
    if *identity == ID_KG75 {
        state.brightness = state.brightness.map(|hardware| {
            (0..KG75_BRIGHTNESS.len())
                .min_by_key(|&i| KG75_BRIGHTNESS[i].abs_diff(hardware))
                .unwrap_or(0) as u8
        });
    }
    Ok(state)
}

pub fn parse_state(config: &[u8], colors: &[u8]) -> Result<DeviceSnapshot, CoreError> {
    validate_config(config)?;
    validate_colors(colors)?;
    let game = config[9] == 1 || config[10] == 21;
    if game {
        return Ok(DeviceSnapshot {
            mode: 21,
            brightness: None,
            speed: None,
            game: true,
            color: None,
        });
    }
    let mode = config[10];
    if mode == 0 {
        return Ok(DeviceSnapshot {
            mode: 0,
            brightness: None,
            speed: None,
            game: false,
            color: None,
        });
    }
    let offset = 0x38 + 2 * mode as usize;
    let packed = config[offset + 1];
    let slot = packed & 0x0F;
    let effect = EFFECTS.iter().find(|e| e.id == mode);
    let color = if slot < 7 && effect.map(|e| e.color).unwrap_or(false) {
        let c = color_offset(mode, slot);
        Some(Rgb::new(colors[c], colors[c + 1], colors[c + 2]))
    } else {
        None
    };
    Ok(DeviceSnapshot {
        mode,
        brightness: Some(config[offset]),
        speed: Some(packed >> 4),
        game: false,
        color,
    })
}

/// Feature-report channel. Implemented by HID and by simulated keyboards in tests.
pub trait FeatureIo {
    fn send(&mut self, frame: &[u8]) -> Result<(), CoreError>;
    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError>;
    fn wait(&mut self, duration: Duration);
}

pub struct Session010c<T: FeatureIo> {
    key: String,
    io: T,
    identity: [u8; 6],
    model: &'static CatalogDevice,
}

fn query<T: FeatureIo>(
    io: &mut T,
    command: u8,
    sub: u8,
    size: usize,
) -> Result<Vec<u8>, CoreError> {
    let request = frame(command, sub, size, &[]);
    let mut last = String::new();
    for _ in 0..3 {
        io.wait(Duration::from_millis(20));
        assert_safe_write(&request)?;
        io.send(&request)?;
        io.wait(Duration::from_millis(20));
        let mut buffer = vec![0u8; FRAME_LEN];
        buffer[0] = REPORT_ID;
        let n = io
            .receive(&mut buffer)
            .map_err(|e| CoreError::StateRead(e.to_string()))?;
        if n == FRAME_LEN && buffer[0] == REPORT_ID && buffer[1] == command && buffer[2] == sub {
            return Ok(buffer[HEADER_LEN..HEADER_LEN + size].to_vec());
        }
        last = format!("неожиданный ответ 258a:010c на команду {command:02x} ({n} байт)");
    }
    Err(CoreError::Protocol(last))
}

impl<T: FeatureIo> Session010c<T> {
    pub fn connect(key: String, mut io: T) -> Result<Self, CoreError> {
        let data = query(&mut io, CMD_IDENTITY, 1, 6)?;
        let mut identity = [0u8; 6];
        identity.copy_from_slice(&data);
        let model = model_for_identity(&identity).ok_or_else(|| {
            CoreError::Unsupported(
                "эта модель 258a:010c не распознана; запись подсветки закрыта".into(),
            )
        })?;
        Ok(Self {
            key,
            io,
            identity,
            model,
        })
    }

    fn send(&mut self, data: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(data)?;
        self.io.send(data)
    }

    fn query(&mut self, command: u8, sub: u8, size: usize) -> Result<Vec<u8>, CoreError> {
        query(&mut self.io, command, sub, size)
    }

    fn read_identity(&mut self) -> Result<[u8; 6], CoreError> {
        let data = self.query(CMD_IDENTITY, 1, 6)?;
        let mut identity = [0u8; 6];
        identity.copy_from_slice(&data);
        Ok(identity)
    }

    fn confirm_identity(&mut self) -> Result<(), CoreError> {
        let current = self.read_identity()?;
        if current != self.identity || model_for_identity(&current).is_none() {
            return Err(CoreError::Unsupported(
                "идентификатор клавиатуры изменился; запись запрещена".into(),
            ));
        }
        Ok(())
    }

    fn read_blocks(&mut self) -> Result<(Vec<u8>, Vec<u8>), CoreError> {
        let config = self.query(CMD_CONFIG | 0x80, 0, CONFIG_LEN)?;
        validate_config(&config)?;
        let colors = self.query(CMD_COLORS | 0x80, 0, COLORS_LEN)?;
        validate_colors(&colors)?;
        Ok((config, colors))
    }

    fn write_block(&mut self, command: u8, data: &[u8]) -> Result<(), CoreError> {
        let packet = frame(command, 0, data.len(), data);
        self.io.wait(Duration::from_millis(20));
        self.send(&packet)?;
        self.io.wait(Duration::from_millis(150));
        Ok(())
    }

    fn commit(
        &mut self,
        current: (Vec<u8>, Vec<u8>),
        config: Vec<u8>,
        colors: Vec<u8>,
    ) -> Result<ApplyResult, CoreError> {
        // Validate both blocks before sending either of them.
        validate_config(&config)?;
        validate_colors(&colors)?;
        if current.0 != config {
            self.write_block(CMD_CONFIG, &config)?;
        }
        if current.1 != colors {
            self.write_block(CMD_COLORS, &colors)?;
        }
        let (after_config, after_colors) = self.read_blocks()?;
        Ok(ApplyResult {
            state: parse_model_state(&self.identity, &after_config, &after_colors)?,
            verified: after_config == config && after_colors == colors,
        })
    }
}

impl<T: FeatureIo> KeyboardSession for Session010c<T> {
    fn key(&self) -> &str {
        &self.key
    }

    fn identified_model(&self) -> Option<&'static str> {
        Some(self.model.id)
    }

    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError> {
        self.confirm_identity()?;
        let (config, colors) = self.read_blocks()?;
        let state = parse_model_state(&self.identity, &config, &colors)?;
        let mut raw = Vec::with_capacity(SNAPSHOT_LEN);
        raw.extend_from_slice(SNAPSHOT_MAGIC);
        raw.extend_from_slice(&self.identity);
        raw.extend_from_slice(&config);
        raw.extend_from_slice(&colors);
        Ok((raw, state))
    }

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError> {
        let effect = if lighting.mode == 0 {
            None
        } else {
            Some(
                EFFECTS
                    .iter()
                    .find(|e| e.id == lighting.mode)
                    .ok_or_else(|| {
                        CoreError::Unsupported(format!(
                            "эффект {} не поддерживается этой клавиатурой",
                            lighting.mode
                        ))
                    })?,
            )
        };
        self.confirm_identity()?;
        let (config, colors) = self.read_blocks()?;
        let mut next_config = config.clone();
        let mut next_colors = colors.clone();
        next_config[9] = 0;
        next_config[10] = lighting.mode;

        if let Some(effect) = effect {
            let offset = 0x38 + 2 * lighting.mode as usize;
            let current_slot = config[offset + 1] & 0x0F;
            let mut slot = current_slot;
            let kg75 = self.identity == ID_KG75;
            if effect.color && kg75 {
                // The KG75 driver always uses the first colour slot for a single colour.
                let c = color_offset(lighting.mode, 0);
                next_colors[c..c + 3].copy_from_slice(&[
                    lighting.color.r,
                    lighting.color.g,
                    lighting.color.b,
                ]);
                slot = 0;
            } else if effect.color {
                let wanted = [lighting.color.r, lighting.color.g, lighting.color.b];
                let matches = |s: u8| {
                    let c = color_offset(lighting.mode, s);
                    colors[c..c + 3] == wanted
                };
                slot = if current_slot < 7 && matches(current_slot) {
                    current_slot
                } else if let Some(found) = (0..7).find(|&s| matches(s)) {
                    found
                } else {
                    let target = if current_slot < 7 { current_slot } else { 0 };
                    let c = color_offset(lighting.mode, target);
                    next_colors[c..c + 3].copy_from_slice(&wanted);
                    target
                };
            }
            next_config[offset] = if kg75 {
                KG75_BRIGHTNESS[usize::from(lighting.brightness.min(4))]
            } else {
                lighting.brightness.min(4)
            };
            next_config[offset + 1] = (lighting.speed.clamp(1, 4) << 4) | slot;
        }

        self.commit((config, colors), next_config, next_colors)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError> {
        if original.len() != SNAPSHOT_LEN || &original[..8] != SNAPSHOT_MAGIC {
            return Err(CoreError::Protocol(
                "сохранённое состояние не относится к 258a:010c; восстановление запрещено".into(),
            ));
        }
        self.confirm_identity()?;
        if original[8..14] != self.identity {
            return Err(CoreError::Protocol(
                "сохранённое состояние относится к другой модели; восстановление запрещено".into(),
            ));
        }
        let config = original[14..14 + CONFIG_LEN].to_vec();
        let colors = original[14 + CONFIG_LEN..].to_vec();
        validate_config(&config)?;
        validate_colors(&colors)?;
        let current = self.read_blocks()?;
        self.commit(current, config, colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Fake {
        identity: [u8; 6],
        config: Vec<u8>,
        colors: Vec<u8>,
        response: Vec<u8>,
        sent: Vec<Vec<u8>>,
        response_len: usize,
        ignore_writes: bool,
    }

    #[derive(Clone)]
    struct FakeIo(Rc<RefCell<Fake>>);

    impl FakeIo {
        fn new(identity: [u8; 6]) -> Self {
            let mut config = vec![0u8; CONFIG_LEN];
            config[3] = 2;
            config[10] = 11;
            config[0x18] = 4;
            for mode in 1..=18usize {
                config[0x38 + 2 * mode] = 4;
                config[0x39 + 2 * mode] = 0x27;
            }
            config[126..].copy_from_slice(&[0x5A, 0xA5]);
            let mut colors = vec![0u8; COLORS_LEN];
            for mode in 1..=18u8 {
                for slot in 0..7u8 {
                    let c = color_offset(mode, slot);
                    colors[c..c + 3].copy_from_slice(&[slot * 30, 10, 20]);
                }
            }
            colors[510..].copy_from_slice(&[0x5A, 0xA5]);
            Self(Rc::new(RefCell::new(Fake {
                identity,
                config,
                colors,
                response: Vec::new(),
                sent: Vec::new(),
                response_len: FRAME_LEN,
                ignore_writes: false,
            })))
        }

        fn writes(&self) -> Vec<Vec<u8>> {
            self.0
                .borrow()
                .sent
                .iter()
                .filter(|f| f[1] & 0x80 == 0)
                .cloned()
                .collect()
        }
    }

    impl FeatureIo for FakeIo {
        fn send(&mut self, frame: &[u8]) -> Result<(), CoreError> {
            assert_eq!(frame.len(), 520);
            let mut f = self.0.borrow_mut();
            f.sent.push(frame.to_vec());
            let data = match frame[1] {
                0x82 => f.identity.to_vec(),
                0x84 => f.config.clone(),
                0x8A => f.colors.clone(),
                0x04 => {
                    if !f.ignore_writes {
                        f.config = frame[8..8 + CONFIG_LEN].to_vec();
                    }
                    return Ok(());
                }
                0x0A => {
                    if !f.ignore_writes {
                        f.colors = frame[8..8 + COLORS_LEN].to_vec();
                    }
                    return Ok(());
                }
                other => panic!("unexpected command {other:02x}"),
            };
            let mut response = vec![0u8; FRAME_LEN];
            response[..8].copy_from_slice(&frame[..8]);
            response[8..8 + data.len()].copy_from_slice(&data);
            f.response = response;
            Ok(())
        }

        fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError> {
            let f = self.0.borrow();
            buffer.copy_from_slice(&f.response);
            Ok(f.response_len)
        }

        fn wait(&mut self, _: Duration) {}
    }

    fn lighting(mode: u8) -> Lighting {
        Lighting {
            mode,
            brightness: 2,
            speed: 3,
            color: Rgb::new(0x12, 0x34, 0x56),
        }
    }

    #[test]
    fn identifies_both_supported_models() {
        for (id, model) in [(ID_K500_PRO, "k500-pro"), (ID_KG98, "kg98")] {
            let io = FakeIo::new(id);
            let mut session = Session010c::connect("258a:010c/a".into(), io.clone()).unwrap();
            assert_eq!(session.identified_model(), Some(model));
            let (_, state) = session.read().unwrap();
            assert_eq!(state.mode, 11);
            assert_eq!(state.brightness, Some(4));
            assert_eq!(state.speed, Some(2));
            assert_eq!(state.color, None); // multicolour slot
            let f = io.0.borrow();
            assert_eq!(
                &f.sent[0][..8],
                &[0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00]
            );
            assert_eq!(
                &f.sent[2][..8],
                &[0x06, 0x84, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00]
            );
            assert_eq!(
                &f.sent[3][..8],
                &[0x06, 0x8A, 0x00, 0x00, 0x01, 0x00, 0x00, 0x02]
            );
            drop(f);
            assert!(io.writes().is_empty());
        }
    }

    #[test]
    fn unknown_identities_are_refused_without_writes() {
        for id in [
            [0; 6],
            [0x03, 0, 0, 0, 0x01, 0xCA],
            [0x03, 0, 0, 0, 0, 0xCD],
            [0x03, 0, 0, 0, 0x02, 0x1D],
            [0x03, 0, 0, 0, 0, 0x76], // K500F-B81 Wired RGB
            [0x03, 0, 0, 0, 0, 0x9C], // K500F-B94W
        ] {
            let io = FakeIo::new(id);
            assert!(matches!(
                Session010c::connect("258a:010c/a".into(), io.clone()),
                Err(CoreError::Unsupported(_))
            ));
            assert!(io.writes().is_empty());
            assert_eq!(io.0.borrow().sent.len(), 1);
        }
    }

    #[test]
    fn applies_lighting_and_preserves_other_settings() {
        for id in [ID_K500_PRO, ID_KG98] {
            let io = FakeIo::new(id);
            io.0.borrow_mut().config[9] = 1;
            io.0.borrow_mut().config[10] = 21;
            let before_config = io.0.borrow().config.clone();
            let before_colors = io.0.borrow().colors.clone();
            let mut session = Session010c::connect("k".into(), io.clone()).unwrap();
            let result = session.apply(&lighting(4)).unwrap();
            assert!(result.verified);
            assert_eq!(
                result.state,
                DeviceSnapshot {
                    mode: 4,
                    brightness: Some(2),
                    speed: Some(3),
                    game: false,
                    color: Some(Rgb::new(0x12, 0x34, 0x56)),
                }
            );
            let writes = io.writes();
            assert_eq!(writes.len(), 2);
            assert_eq!(&writes[0][..8], &[0x06, 0x04, 0, 0, 1, 0, 0x80, 0]);
            assert_eq!(&writes[1][..8], &[0x06, 0x0A, 0, 0, 1, 0, 0, 2]);
            let f = io.0.borrow();
            for i in 0..CONFIG_LEN {
                if ![9, 10, 0x40, 0x41].contains(&i) {
                    assert_eq!(f.config[i], before_config[i], "config byte {i}");
                }
            }
            assert_eq!(&f.config[0x40..0x42], &[2, 0x30]);
            for i in 0..COLORS_LEN {
                if !(84..87).contains(&i) {
                    assert_eq!(f.colors[i], before_colors[i], "colour byte {i}");
                }
            }
        }
    }

    #[test]
    fn reuses_palette_colours_and_leaves_multicolour_effects_alone() {
        let io = FakeIo::new(ID_KG98);
        let mut session = Session010c::connect("k".into(), io.clone()).unwrap();
        let mut l = lighting(1);
        l.color = Rgb::new(60, 10, 20);
        assert!(session.apply(&l).unwrap().verified);
        assert_eq!(io.0.borrow().config[0x3B], 0x32);
        assert_eq!(io.writes().len(), 1);

        assert!(session.apply(&lighting(3)).unwrap().verified);
        assert_eq!(io.0.borrow().config[0x38 + 6 + 1], 0x37);
        assert!(io.writes().iter().all(|w| w[1] == CMD_CONFIG));

        let colors = io.0.borrow().colors.clone();
        let result = session.apply(&lighting(0)).unwrap();
        assert!(result.verified);
        assert_eq!(result.state.mode, 0);
        assert_eq!(io.0.borrow().colors, colors);
    }

    #[test]
    fn restores_original_settings_and_colours() {
        let io = FakeIo::new(ID_K500_PRO);
        io.0.borrow_mut().config[9] = 1;
        io.0.borrow_mut().config[10] = 21;
        let mut session = Session010c::connect("k".into(), io.clone()).unwrap();
        let (original, state) = session.read().unwrap();
        assert!(state.game);
        session.apply(&lighting(2)).unwrap();
        let restored = session.restore(&original).unwrap();
        assert!(restored.verified);
        assert_eq!(session.read().unwrap().0, original);

        let other = FakeIo::new(ID_KG98);
        let mut other_session = Session010c::connect("k".into(), other.clone()).unwrap();
        assert!(other_session.restore(&original).is_err());
        assert!(other_session.restore(&[0x06, 0x83, 0xB6]).is_err());
        assert!(other.writes().is_empty());
    }

    #[test]
    fn rejects_unsupported_effects_and_invalid_state_before_writing() {
        let io = FakeIo::new(ID_K500_PRO);
        let mut session = Session010c::connect("k".into(), io.clone()).unwrap();
        for mode in [19, 20, 21, 255] {
            assert!(session.apply(&lighting(mode)).is_err());
        }
        io.0.borrow_mut().config[126] = 0;
        assert!(session.apply(&lighting(1)).is_err());
        io.0.borrow_mut().config[126] = 0x5A;
        io.0.borrow_mut().colors[511] = 0;
        assert!(session.apply(&lighting(1)).is_err());
        io.0.borrow_mut().colors[511] = 0xA5;
        io.0.borrow_mut().config[10] = 19;
        assert!(session.apply(&lighting(1)).is_err());
        io.0.borrow_mut().config[10] = 1;
        io.0.borrow_mut().response_len = 100;
        assert!(session.apply(&lighting(1)).is_err());
        io.0.borrow_mut().response_len = FRAME_LEN;
        io.0.borrow_mut().identity = ID_KG98;
        assert!(session.apply(&lighting(1)).is_err());
        assert!(io.writes().is_empty());
    }

    #[test]
    fn additional_010c_models_apply_and_restore_lighting() {
        for (id, model, keys) in [
            (ID_K500_PRO_B94W, "k500-pro-b94w", 95),
            (ID_K600T, "k600t", 82),
            (ID_KG75, "kg75", 80),
        ] {
            let io = FakeIo::new(id);
            let mut session = Session010c::connect("258a:010c/a".into(), io.clone()).unwrap();
            assert_eq!(session.identified_model(), Some(model));
            assert_eq!(catalog::layout(model).unwrap().keys.len(), keys);
            let (original, _) = session.read().unwrap();

            assert!(session
                .apply_with_layout(&lighting(1), Some("k500-pro"))
                .is_err());
            assert!(session.apply(&lighting(19)).is_err());
            assert!(io.writes().is_empty());

            for brightness in 0..=4u8 {
                let mut l = lighting(1);
                l.brightness = brightness;
                l.color = Rgb::new(60, 10, 20);
                let result = session.apply_with_layout(&l, Some(model)).unwrap();
                assert!(result.verified, "{model}");
                assert_eq!(result.state.brightness, Some(brightness), "{model}");
                assert_eq!(result.state.color, Some(l.color), "{model}");
                let f = io.0.borrow();
                if model == "kg75" {
                    assert_eq!(f.config[0x3A], [0, 2, 5, 7, 9][usize::from(brightness)]);
                    assert_eq!(f.config[0x3B], 0x30);
                    assert_eq!(&f.colors[21..24], &[60, 10, 20]);
                } else {
                    assert_eq!(f.config[0x3A], brightness);
                    assert_eq!(f.config[0x3B], 0x32);
                }
                assert_eq!(f.config[3], 2);
                assert_eq!(&f.config[126..], &[0x5A, 0xA5]);
            }

            assert!(session.apply(&lighting(0)).unwrap().verified);
            assert!(session.restore(&original).unwrap().verified);
            assert_eq!(session.read().unwrap().0, original);
        }
    }

    #[test]
    fn additional_010c_models_reject_invalid_colour_tables() {
        for id in [ID_K500_PRO_B94W, ID_K600T, ID_KG75] {
            let io = FakeIo::new(id);
            io.0.borrow_mut().colors[510] = 0;
            let mut session = Session010c::connect("k".into(), io.clone()).unwrap();
            assert!(session.apply(&lighting(1)).is_err());
            assert!(io.writes().is_empty());
        }
    }

    #[test]
    fn reports_readback_mismatch() {
        let io = FakeIo::new(ID_KG98);
        io.0.borrow_mut().ignore_writes = true;
        let mut session = Session010c::connect("k".into(), io).unwrap();
        assert!(!session.apply(&lighting(1)).unwrap().verified);
    }

    #[test]
    fn allowlist_blocks_other_commands() {
        assert!(assert_safe_write(&[0x05, 0x75, 0, 0, 0, 0]).is_err());
        for command in [0x03, 0x05, 0x06, 0x08, 0x0B, 0x11, 0x75, 0x83] {
            assert!(assert_safe_write(&frame(command, 0, 128, &[])).is_err());
        }
        assert!(assert_safe_write(&frame(0x82, 1, 6, &[])).is_ok());
        assert!(assert_safe_write(&frame(0x04, 0, 128, &[])).is_err());
        assert_eq!(EFFECTS.len(), 18);
        assert!(EFFECTS.iter().all(|e| (1..=18).contains(&e.id)));
        assert!(EFFECTS[17].color);
        assert!(!EFFECTS[2].color);
        assert!(!EFFECTS[5].color);
    }
}
