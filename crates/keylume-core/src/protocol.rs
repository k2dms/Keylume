//! Sinowealth 258a:0049 lighting protocol as captured from the Machenike K500-B94 driver.
//!
//! Every write is a 1032-byte HID feature report (report ID `0x06`). Short commands go to
//! the command collection as 6-byte report-5 frames. The frame layouts below were verified
//! on a real K500-B94 by replaying the vendor driver's traffic; see `docs/PROTOCOL.md`.

use crate::error::CoreError;
use crate::model::{DeviceSnapshot, Lighting, Rgb};

pub const VENDOR_ID: u16 = 0x258A;
pub const PRODUCT_ID: u16 = 0x0049;

/// Size of a report-6 data frame, including the report ID.
pub const FRAME_LEN: usize = 1032;
/// A state read may come back short (262 bytes on the tested keyboard); only the first
/// 106 bytes carry data, the rest is padding.
pub const MIN_STATE_LEN: usize = 106;

/// Report-5 commands (report ID first).
pub const PASSWORD_FRAME: [u8; 6] = [0x05, 0x81, 0x00, 0x00, 0x00, 0x00];
pub const HANDSHAKE_FRAME: [u8; 6] = [0x05, 0x83, 0xB6, 0x00, 0x00, 0x00];
pub const SETTINGS_CMD_FRAME: [u8; 6] = [0x05, 0x84, 0xD4, 0x00, 0x00, 0x00];
/// ISP / bootloader command. Keylume never sends this.
pub const ISP_COMMAND: u8 = 0x75;

/// Six-byte identifiers (`PSD` in the vendor `Cfg.ini`) returned by the unlock command.
const IDENTIFIERS: &[([u8; 6], &str)] = &[
    ([0x02, 0x00, 0x00, 0x00, 0x00, 0x28], "k500-b94"),
    ([0x02, 0x00, 0x00, 0x00, 0x00, 0x13], "k500-b68"),
    ([0x02, 0x00, 0x00, 0x00, 0x01, 0xDF], "k600e-b87w"),
    ([0x02, 0x00, 0x00, 0x00, 0x03, 0x39], "kg87"),
    ([0x02, 0x00, 0x00, 0x00, 0x03, 0x3F], "kg87-wired"),
    ([0x02, 0x00, 0x00, 0x00, 0x01, 0xAB], "air50-b84w"),
    ([0x02, 0x00, 0x00, 0x00, 0x01, 0x19], "k500-b94w"),
    ([0x02, 0x00, 0x00, 0x00, 0x01, 0xF2], "k500a-b84w"),
    ([0x02, 0x00, 0x00, 0x00, 0x01, 0xD4], "k500e-b108"),
    ([0x02, 0x00, 0x00, 0x00, 0x00, 0x19], "k500-b61w"),
    ([0x02, 0x00, 0x00, 0x00, 0x02, 0x09], "k500-b61"),
    ([0x02, 0x00, 0x00, 0x00, 0x01, 0x7A], "kz75-rgb"),
    ([0x02, 0x00, 0x00, 0x00, 0x00, 0xE8], "k600g-b97w"),
];

/// Effects of a model whose official driver hides some of the common ones.
pub fn supported_effects(identified: Option<&str>) -> Option<Vec<u8>> {
    match identified? {
        // `LedMask=0xC0000` in the K600G-B97W `Cfg.ini` hides effects 19 and 20.
        "k600g-b97w" => Some((1..=18).collect()),
        // `LedMask=0x80000` in the K500-B61 `Cfg.ini` hides effect 20.
        "k500-b61" => Some((1..=19).collect()),
        _ => None,
    }
}

/// Decodes the unlock response: `05 01` followed by the six-byte model identifier.
pub fn identify_response(response: &[u8]) -> Option<&'static str> {
    if response.len() < 8 || response[0] != 0x05 || response[1] != 0x01 {
        return None;
    }
    IDENTIFIERS
        .iter()
        .find(|(id, _)| response[2..8] == id[..])
        .map(|(_, model)| *model)
}

/// Models whose lighting is written without the K500-B94 key mapping block.
pub fn is_identified_lighting_model(model: &str) -> bool {
    matches!(
        model,
        "k500-b68"
            | "k600e-b87w"
            | "kg87"
            | "kg87-wired"
            | "air50-b84w"
            | "k500-b94w"
            | "k500a-b84w"
            | "k500e-b108"
            | "k500-b61w"
            | "k500-b61"
            | "kz75-rgb"
            | "k600g-b97w"
    )
}

/// Whether applying lighting should leave the keyboard's `d4` key mapping untouched.
/// An identified K500-B94 keeps its original write sequence for every preview layout.
pub fn preserves_key_mapping(identified: Option<&str>, layout_id: Option<&str>) -> bool {
    match identified {
        Some("k500-b94") => false,
        Some(model) if is_identified_lighting_model(model) => true,
        // Preserve the previous write sequence for unidentified keyboards whose
        // user manually selects one of the older preview layouts.
        _ => layout_id.is_some_and(|id| {
            matches!(
                id,
                "k500-b68" | "k600e-b87w" | "kg87" | "kg87-wired" | "kz75-rgb"
            )
        }),
    }
}

/// Firmware effects are 1..=20; 0 turns the backlight off.
pub const EFFECT_COUNT: u8 = 20;
pub const MODE_OFF: u8 = 0;
/// Vendor Game mode. Kept in the parser so state reads are understood, not offered as an effect.
pub const MODE_GAME: u8 = 21;

/// Commit fields, offsets include the report ID.
pub const OFFSET_GAME_FLAG: usize = 20;
pub const OFFSET_MODE: usize = 21;
/// Base colour inside the profile frame: R, G, B.
pub const OFFSET_BASE_COLOR: usize = 29;
/// Seven RGB colours per effect in the profile frame.
pub const EFFECT_COLORS_LEN: usize = 21;
/// Twenty `(tag, packed)` pairs, one per firmware effect, start at this offset.
pub const PAIRS_START: usize = 38;
/// Pair tag for a colour-capable effect. The vendor driver writes `0x00` when the RGB
/// checkbox is off, so the firmware paints the chosen base colour on every key.
pub const PAIR_TAG_SOLID: u8 = 0x00;
/// Pair tag used by the vendor RGB checkbox and by rainbow effects that ignore a
/// custom colour. Writing this tag on Fixed on lights every key from the per-key
/// rainbow map instead of a steady colour.
pub const PAIR_TAG_RGB: u8 = 0x07;

/// Tag written into the active effect pair. Colour effects follow the vendor RGB-off
/// path; effects that do not take a custom colour keep the rainbow tag.
pub fn pair_tag(mode: u8) -> u8 {
    match crate::catalog::EFFECTS.iter().find(|effect| effect.id == mode) {
        Some(effect) if effect.color => PAIR_TAG_SOLID,
        _ => PAIR_TAG_RGB,
    }
}

const PROFILE_TEMPLATE: &[u8] = include_bytes!("../templates/profile.bin");
const SETTINGS_TEMPLATE: &[u8] = include_bytes!("../templates/settings.bin");

fn frame_from(template: &[u8]) -> Vec<u8> {
    let mut frame = vec![0u8; FRAME_LEN];
    let n = template.len().min(FRAME_LEN);
    frame[..n].copy_from_slice(&template[..n]);
    frame
}

/// Offset of the packed speed/brightness byte for an effect mode (1..=20).
///
/// Mode `m` owns the pair at `PAIRS_START + 2 * (m - 1)`: a tag byte followed by
/// `(speed << 4) | brightness`.
pub fn packed_offset(mode: u8) -> Option<usize> {
    if (1..=EFFECT_COUNT).contains(&mode) {
        Some(PAIRS_START + 2 * usize::from(mode - 1) + 1)
    } else {
        None
    }
}

/// Profile frame: the vendor's default effect payload with the base colour replaced.
pub fn build_profile(color: Rgb) -> Vec<u8> {
    let mut frame = frame_from(PROFILE_TEMPLATE);
    frame[OFFSET_BASE_COLOR] = color.r;
    frame[OFFSET_BASE_COLOR + 1] = color.g;
    frame[OFFSET_BASE_COLOR + 2] = color.b;
    frame
}

/// Blue output relative to red and green, estimated by eye on a K500-B94.
const BLUE_BALANCE: f64 = 0.35;

/// Converts a screen colour to LED channel values.
///
/// The LEDs respond linearly while screen colours are gamma-encoded, and their blue
/// is much stronger. Sent as is, any mixed colour looks washed out or bluish.
pub fn led_color(color: Rgb) -> Rgb {
    let linear = |value: u8| {
        let v = f64::from(value) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(color.r), linear(color.g), linear(color.b));
    let balanced = b * BLUE_BALANCE;
    let peak = r.max(g).max(balanced);
    if peak == 0.0 {
        return Rgb::new(0, 0, 0);
    }
    // Weakening blue must not dim colours that are mostly blue.
    let scale = r.max(g).max(b) / peak * 255.0;
    let channel = |value: f64| (value * scale).round().clamp(0.0, 255.0) as u8;
    Rgb::new(channel(r), channel(g), channel(balanced))
}

/// Profile frame with the colour stored for the effect that will be shown.
///
/// The `b8` block holds seven colours for each effect. Pair tag `0` selects the
/// first of them, so the colour must be placed in the row of the active effect.
pub fn build_effect_profile(mode: u8, color: Rgb) -> Vec<u8> {
    let color = led_color(color);
    let mut frame = build_profile(color);
    if (1..=EFFECT_COUNT).contains(&mode) {
        let offset = OFFSET_BASE_COLOR + EFFECT_COLORS_LEN * usize::from(mode - 1);
        frame[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
    }
    frame
}

/// Vendor settings block. The driver reads it back and writes the same block unchanged,
/// so Keylume replays the captured template.
pub fn build_settings() -> Vec<u8> {
    frame_from(SETTINGS_TEMPLATE)
}

/// True when a report-6 block belongs to the known b6/b8/d4 family.
pub fn is_family_frame(raw: &[u8]) -> bool {
    raw.len() >= 3 && raw[0] == 0x06 && matches!(raw[2], 0xB6 | 0xB8 | 0xD4)
}

/// True when a state read uses the K500-B94 `06 83 b6` header.
pub fn is_state_frame(raw: &[u8]) -> bool {
    raw.len() >= MIN_STATE_LEN && raw[0] == 0x06 && raw[1] == 0x83 && raw[2] == 0xB6
}

/// Refuses ISP/bootloader traffic and any command Keylume does not already know.
pub fn assert_safe_write(frame: &[u8]) -> Result<(), CoreError> {
    if frame.len() >= 2 && frame[0] == 0x05 && frame[1] == ISP_COMMAND {
        return Err(CoreError::Protocol(
            "команда загрузчика 05 75 запрещена".into(),
        ));
    }
    if frame.first() == Some(&0x05) {
        let known = frame == PASSWORD_FRAME || frame == HANDSHAKE_FRAME || frame == SETTINGS_CMD_FRAME;
        if !known {
            return Err(CoreError::Protocol("неизвестная команда report 5".into()));
        }
        return Ok(());
    }
    if frame.first() == Some(&0x06) {
        if frame.len() >= 3 && matches!(frame[2], 0xB6 | 0xB8 | 0xD4) {
            return Ok(());
        }
        return Err(CoreError::Protocol(
            "блок не относится к известному семейству b6/b8/d4".into(),
        ));
    }
    Err(CoreError::Protocol("неизвестный HID-отчёт".into()))
}

fn require_state_frame(state: &[u8]) -> Result<(), CoreError> {
    if state.len() < MIN_STATE_LEN || state[0] != 0x06 {
        return Err(CoreError::StateRead(format!(
            "некорректный блок состояния ({} байт)",
            state.len()
        )));
    }
    if !is_state_frame(state) {
        return Err(CoreError::Protocol(
            "клавиатура ответила не в формате b6/b8/d4; запись шаблона K500-B94 запрещена".into(),
        ));
    }
    Ok(())
}

/// Commit frame: the keyboard's own state read, with header bytes adjusted and the chosen
/// lighting written into the mode byte, the game flag and the active effect's pair.
pub fn build_commit(state: &[u8], lighting: &Lighting) -> Result<Vec<u8>, CoreError> {
    require_state_frame(state)?;
    let mut lighting = lighting.clone();
    lighting.sanitize();

    let mut commit = vec![0u8; FRAME_LEN];
    let n = state.len().min(FRAME_LEN);
    commit[..n].copy_from_slice(&state[..n]);

    // Commit header: `06 83 b6 00` becomes `06 03 b6 00`.
    commit[1] = 0x03;
    commit[4] = 0x00;

    commit[OFFSET_GAME_FLAG] = 0;
    commit[OFFSET_MODE] = lighting.mode;
    if let Some(offset) = packed_offset(lighting.mode) {
        commit[offset - 1] = pair_tag(lighting.mode);
        commit[offset] = lighting.packed_speed_brightness();
    }
    Ok(commit)
}

/// Commit frame that replays a previously captured state read (used to undo a change).
pub fn build_restore_commit(state: &[u8]) -> Result<Vec<u8>, CoreError> {
    require_state_frame(state)?;
    let mut commit = vec![0u8; FRAME_LEN];
    let n = state.len().min(FRAME_LEN);
    commit[..n].copy_from_slice(&state[..n]);
    commit[1] = 0x03;
    commit[4] = 0x00;
    Ok(commit)
}

/// Decodes a state read (`06 83 b6 ...`) into the fields Keylume shows.
pub fn parse_state(raw: &[u8]) -> Result<DeviceSnapshot, CoreError> {
    require_state_frame(raw)?;
    let mode = raw[OFFSET_MODE];
    if mode > MODE_GAME {
        return Err(CoreError::Protocol(format!(
            "неизвестный режим подсветки: {mode}"
        )));
    }
    let (speed, brightness) = match packed_offset(mode) {
        Some(offset) => {
            let packed = raw[offset];
            (Some(packed >> 4), Some(packed & 0x0f))
        }
        None => (None, None),
    };
    Ok(DeviceSnapshot {
        mode,
        brightness,
        speed,
        game: raw[OFFSET_GAME_FLAG] != 0,
        color: None,
    })
}

/// True when a read-back state matches what was just committed.
pub fn matches_lighting(raw: &[u8], lighting: &Lighting) -> bool {
    let Ok(snapshot) = parse_state(raw) else {
        return false;
    };
    if snapshot.mode != lighting.mode || snapshot.game {
        return false;
    }
    match packed_offset(lighting.mode) {
        Some(offset) => {
            raw.len() > offset
                && raw[offset - 1] == pair_tag(lighting.mode)
                && raw[offset] == lighting.packed_speed_brightness()
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_STATE: &[u8] = include_bytes!("../templates/state-sample.bin");

    fn blue_neon() -> Lighting {
        Lighting {
            mode: 11,
            brightness: 3,
            speed: 3,
            color: Rgb::new(0, 0, 255),
        }
    }

    #[test]
    fn templates_have_frame_size() {
        assert_eq!(frame_from(PROFILE_TEMPLATE).len(), FRAME_LEN);
        assert_eq!(frame_from(SETTINGS_TEMPLATE).len(), FRAME_LEN);
        assert_eq!(&build_profile(Rgb::RED)[..3], &[0x06, 0x08, 0xb8]);
        assert_eq!(&build_settings()[..7], &[0x06, 0x04, 0xd4, 0x00, 0x40, 0x00, 0x00]);
    }

    #[test]
    fn screen_colours_are_converted_for_the_leds() {
        for channel in 0..3 {
            let mut pure = [0u8; 3];
            pure[channel] = 255;
            let [r, g, b] = pure;
            assert_eq!(led_color(Rgb::new(r, g, b)), Rgb::new(r, g, b));
        }
        assert_eq!(led_color(Rgb::new(0, 0, 0)), Rgb::new(0, 0, 0));
        // On a K500-B94 the unconverted value looked white, and `00FF20` already turquoise.
        let green = led_color(Rgb::new(0x5B, 0xE3, 0x6B));
        assert!(green.g > 180 && green.r < 32 && green.b < 16, "{green:?}");
        // `FF4000` looked orange and `FF8000` yellow there: amber lies between them.
        let amber = led_color(Rgb::new(0xFF, 0xB0, 0x3A));
        assert!(amber.r == 255 && (0x40..0x80).contains(&amber.g) && amber.b < 8, "{amber:?}");
    }

    #[test]
    fn colour_is_stored_in_the_row_of_the_active_effect() {
        // Pure colours need no conversion.
        let color = Rgb::new(0, 0, 255);
        let template = frame_from(PROFILE_TEMPLATE);
        for (mode, offset) in [(1u8, 29usize), (2, 50), (11, 239), (20, 428)] {
            let frame = build_effect_profile(mode, color);
            assert_eq!(frame[offset..offset + 3], [0, 0, 255], "effect {mode}");
            for i in 0..FRAME_LEN {
                if !(29..32).contains(&i) && !(offset..offset + 3).contains(&i) {
                    assert_eq!(frame[i], template[i], "byte {i}");
                }
            }
        }
        assert_eq!(build_effect_profile(0, color), build_profile(color));
        assert_eq!(build_effect_profile(21, color), build_profile(color));
    }

    #[test]
    fn packed_offsets_follow_mode_order() {
        assert_eq!(packed_offset(1), Some(39));
        assert_eq!(packed_offset(11), Some(59));
        assert_eq!(packed_offset(20), Some(77));
        assert_eq!(packed_offset(0), None);
        assert_eq!(packed_offset(21), None);
    }

    #[test]
    fn parses_the_captured_state_read() {
        // The real keyboard answered this request with 262 bytes; the rest of the buffer
        // stays zero and must not affect parsing.
        let snapshot = parse_state(&SAMPLE_STATE[..262]).unwrap();
        assert_eq!(
            snapshot,
            DeviceSnapshot {
                mode: 1,
                brightness: Some(4),
                speed: Some(3),
                game: false,
                color: None,
            }
        );
    }

    #[test]
    fn rejects_short_or_foreign_state() {
        assert!(parse_state(&SAMPLE_STATE[..40]).is_err());
        let mut foreign = SAMPLE_STATE[..262].to_vec();
        foreign[0] = 0x07;
        assert!(parse_state(&foreign).is_err());
        let mut other_family = SAMPLE_STATE[..262].to_vec();
        other_family[2] = 0xB5;
        assert!(parse_state(&other_family).is_err());
        assert!(build_commit(&other_family, &blue_neon()).is_err());
        assert!(build_restore_commit(&other_family).is_err());
    }

    #[test]
    fn recognizes_b6_b8_d4_family_frames() {
        assert!(is_state_frame(&SAMPLE_STATE[..262]));
        assert!(is_family_frame(&[0x06, 0x08, 0xB8]));
        assert!(is_family_frame(&[0x06, 0x04, 0xD4]));
        assert!(!is_family_frame(&[0x06, 0x83, 0xB5]));
        assert!(assert_safe_write(&PASSWORD_FRAME).is_ok());
        assert!(assert_safe_write(&build_profile(Rgb::RED)).is_ok());
        assert!(assert_safe_write(&build_settings()).is_ok());
    }

    #[test]
    fn refuses_isp_and_unknown_writes() {
        assert!(assert_safe_write(&[0x05, 0x75, 0x00, 0x00, 0x00, 0x00]).is_err());
        assert!(assert_safe_write(&[0x05, 0x01, 0x00, 0x00, 0x00, 0x00]).is_err());
        assert!(assert_safe_write(&[0x06, 0x03, 0xB5, 0x00]).is_err());
    }

    #[test]
    fn commit_only_touches_header_mode_and_active_pair() {
        let lighting = blue_neon();
        let commit = build_commit(&SAMPLE_STATE[..262], &lighting).unwrap();
        assert_eq!(commit.len(), FRAME_LEN);
        assert_eq!(&commit[..5], &[0x06, 0x03, 0xb6, 0x00, 0x00]);
        assert_eq!(commit[OFFSET_GAME_FLAG], 0);
        assert_eq!(commit[OFFSET_MODE], 11);
        assert_eq!(&commit[58..60], &[0x00, 0x33]);
        // Zero padding beyond the short read is allowed; everything inside the read must
        // match the state except the fields listed above.
        for i in 0..262usize {
            if matches!(i, 1 | 4 | OFFSET_MODE | 58 | 59) {
                continue;
            }
            assert_eq!(commit[i], SAMPLE_STATE[i], "byte {i} changed unexpectedly");
        }
    }

    #[test]
    fn fixed_on_sets_its_pair_tag_and_packed_byte() {
        let lighting = Lighting {
            mode: 1,
            brightness: 2,
            speed: 3,
            color: Rgb::new(0, 0, 255),
        };
        let commit = build_commit(&SAMPLE_STATE[..262], &lighting).unwrap();
        assert_eq!(commit[OFFSET_MODE], 1);
        assert_eq!(&commit[38..40], &[0x00, 0x32]);
        assert!(matches_lighting(&commit_with_read_header(&commit), &lighting));
    }

    #[test]
    fn rainbow_keeps_the_rgb_pair_tag() {
        let lighting = Lighting {
            mode: 3,
            brightness: 3,
            speed: 3,
            color: Rgb::RED,
        };
        let commit = build_commit(&SAMPLE_STATE[..262], &lighting).unwrap();
        assert_eq!(commit[OFFSET_MODE], 3);
        assert_eq!(&commit[42..44], &[0x07, 0x33]);
        assert_eq!(pair_tag(3), PAIR_TAG_RGB);
        assert_eq!(pair_tag(1), PAIR_TAG_SOLID);
        assert!(matches_lighting(&commit_with_read_header(&commit), &lighting));
    }

    #[test]
    fn off_clears_mode_and_game_flag() {
        let mut state = SAMPLE_STATE[..262].to_vec();
        state[OFFSET_GAME_FLAG] = 1;
        state[OFFSET_MODE] = MODE_GAME;
        let lighting = Lighting {
            mode: 0,
            brightness: 3,
            speed: 3,
            color: Rgb::RED,
        };
        let commit = build_commit(&state, &lighting).unwrap();
        assert_eq!(commit[OFFSET_MODE], 0);
        assert_eq!(commit[OFFSET_GAME_FLAG], 0);
        assert_eq!(&commit[38..40], &[0x00, 0x34], "pairs must stay as read");
        assert!(matches_lighting(&commit_with_read_header(&commit), &lighting));
    }

    #[test]
    fn sanitizes_values_before_writing() {
        let lighting = Lighting {
            mode: 11,
            brightness: 9,
            speed: 0,
            color: Rgb::RED,
        };
        let commit = build_commit(&SAMPLE_STATE[..262], &lighting).unwrap();
        assert_eq!(commit[59], 0x14);
    }

    #[test]
    fn profile_carries_base_colour() {
        let profile = build_profile(Rgb::new(0x12, 0x34, 0x56));
        assert_eq!(&profile[OFFSET_BASE_COLOR..OFFSET_BASE_COLOR + 3], &[0x12, 0x34, 0x56]);
        assert_eq!(profile[0], 0x06);
    }

    #[test]
    fn restore_commit_is_the_state_with_a_commit_header() {
        let raw = &SAMPLE_STATE[..262];
        let commit = build_restore_commit(raw).unwrap();
        assert_eq!(&commit[..5], &[0x06, 0x03, 0xb6, 0x00, 0x00]);
        for i in 0..262usize {
            if matches!(i, 1 | 4) {
                continue;
            }
            assert_eq!(commit[i], raw[i], "byte {i} changed unexpectedly");
        }
    }

    fn commit_with_read_header(commit: &[u8]) -> Vec<u8> {
        let mut read = commit.to_vec();
        read[1] = 0x83;
        read
    }
}
